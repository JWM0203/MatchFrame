//! RF-DETR. COCO person candidates only; no inference of jersey or identity.
use anyhow::{ensure, Context, Result};
use crossbeam_channel as ch;
use image::RgbaImage;
use ort::{execution_providers::CPUExecutionProvider, session::SessionInputValue, value::Tensor};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};
pub const SMALL: &str = "6697dcbe7e430ff02919c51abc656dda061d8131dfdba0a0a7094dc5e44a593d";
pub const MEDIUM: &str = "52997807b22655012af118592eaf53ceb52e25d5bf2517c1e139b2652f202ef5";
#[cfg(windows)]
pub const RUNTIME: &str = "onnxruntime.dll";
#[cfg(target_os = "macos")]
pub const RUNTIME: &str = "libonnxruntime.dylib";
const WEIGHT: &str = "rf-detr-nano.uint8.onnx";
pub const DIGEST: &str = "2981aa0a57781c0f1a5be171c3fded504c38fe8611326bc5e3d0f8a2e9a57085";
pub fn resource(name: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().unwrap_or(Path::new("."));
    #[cfg(target_os = "macos")]
    if dir.ends_with("Contents/MacOS") {
        let resource = dir.join("../Resources").join(name);
        if resource.exists() {
            return resource;
        }
    }
    let p = dir.join(name);
    if name.starts_with("fixtures/") && !p.is_file() {
        let sample = crate::storage::root().join(name);
        if sample.is_file() {
            return sample;
        }
    }
    if !p.exists() && dir.parent().is_some_and(|d| d.ends_with("target")) {
        return dir.join("../..").join(name);
    }
    p
}
#[derive(Debug, Serialize, Deserialize, Clone, Copy)]
pub struct Candidate {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub score: f32,
}
impl Candidate {
    pub fn foot(&self) -> [f32; 2] {
        [self.x, (self.y + self.h * 0.5).min(1.)]
    }
    pub fn inside(&self, p: [f32; 2]) -> bool {
        (self.x - p[0]).abs() < self.w * 0.6 && (self.y - p[1]).abs() < self.h * 0.58
    }
    fn overlaps(&self, b: &Self) -> bool {
        let x = ((self.w + b.w) / 2. - (self.x - b.x).abs()).clamp(0., self.w.min(b.w));
        let y = ((self.h + b.h) / 2. - (self.y - b.y).abs()).clamp(0., self.h.min(b.h));
        let i = x * y;
        i > 0.36 * (self.w * self.h + b.w * b.h - i) || i > 0.7 * (self.w * self.h).min(b.w * b.h)
    }
}
pub trait Detector {
    fn detect(&self, img: &RgbaImage, detail: bool) -> Result<Vec<Candidate>>;
}
pub struct Rf(ort::session::Session, usize);
impl Rf {
    pub fn new(dir: &Path) -> Result<Self> {
        Self::load(dir, "nano")
    }
    pub fn load(dir: &Path, name: &str) -> Result<Self> {
        let (weight, hash, side) = match name {
            "medium" => ("rf-detr-medium.uint8.onnx", MEDIUM, 576),
            "small" => ("rf-detr-small.uint8.onnx", SMALL, 512),
            "nano" => (WEIGHT, DIGEST, 384),
            _ => anyhow::bail!("未知识别模型"),
        };
        let dll = dir.join(crate::vision::RUNTIME);
        let weights = dir.join(weight);
        ensure!(
            dll.is_file() && weights.is_file(),
            "未安装识别包，仍可手动圈选"
        );
        let bytes = std::fs::read(&weights)?;
        ensure!(
            format!("{:x}", Sha256::digest(&bytes)) == hash,
            "模型校验失败，请重新安装识别包"
        );
        ort::init_from(dll.to_string_lossy())
            .with_name("MatchFrame")
            .commit()?;
        // The default CPU EP in this ort version disables the session arena.
        // Free the transient tile buffers after each scan while keeping weights warm.
        let model = ort::session::Session::builder()?
            .with_execution_providers([CPUExecutionProvider::default().build()])?
            .with_intra_threads(std::thread::available_parallelism().map_or(4, |n| n.get().min(6)))?
            .with_inter_threads(1)?
            .commit_from_memory(&bytes)?;
        Ok(Self(model, side))
    }
    fn sample_rgb(img: &RgbaImage, side: usize, roi: [f32; 4], x: &mut [f32]) {
        let [rx, ry, rw, rh] = roi;
        let (w, h) = img.dimensions();
        let sample = |i: usize, a: f32, b: f32, n: u32| {
            let t = ((a + (i as f32 + 0.5) * b / side as f32) * n as f32 - 0.5)
                .clamp(0., (n - 1) as f32);
            (t as u32, (t as u32 + 1).min(n - 1), t.fract())
        };
        // Reuse horizontal sampling coordinates across all rows and channels.
        let horizontal: Vec<_> = (0..side).map(|j| sample(j, rx, rw, w)).collect();
        let (red, gb) = x.split_at_mut(side * side);
        let (green, blue) = gb.split_at_mut(side * side);
        let row_bytes = w as usize * 4;
        for i in 0..side {
            let (y0, y1, dy) = sample(i, ry, rh, h);
            let row = |y: u32| {
                let start = y as usize * row_bytes;
                &img.as_raw()[start..start + row_bytes]
            };
            let top = row(y0);
            let bottom = row(y1);
            for (j, &(x0, x1, dx)) in horizontal.iter().enumerate() {
                let a = &top[x0 as usize * 4..][..3];
                let b = &top[x1 as usize * 4..][..3];
                let c = &bottom[x0 as usize * 4..][..3];
                let d = &bottom[x1 as usize * 4..][..3];
                let channel = |k: usize| {
                    let lo = a[k] as f32 * (1. - dx) + b[k] as f32 * dx;
                    let hi = c[k] as f32 * (1. - dx) + d[k] as f32 * dx;
                    (lo * (1. - dy) + hi * dy).round() / 255.
                };
                let dst = i * side + j;
                red[dst] = channel(0);
                green[dst] = channel(1);
                blue[dst] = channel(2);
            }
        }
    }
    fn scan(
        &self,
        img: &RgbaImage,
        input: &mut Tensor<f32>,
        roi: [f32; 4],
        min: f32,
        res: &mut Vec<Candidate>,
    ) -> Result<()> {
        let side = self.1;
        let [rx, ry, rw, rh] = roi;
        let (_, x) = input.extract_raw_tensor_mut();
        Self::sample_rgb(img, side, roi, x);
        let out = self.0.run([SessionInputValue::from(input.view())])?;
        let boxes = out
            .get("pred_boxes")
            .context("模型缺少检测框")?
            .try_extract_tensor::<f32>()?;
        let logits = out
            .get("logits")
            .context("模型缺少类别")?
            .try_extract_tensor::<f32>()?;
        for i in 0..boxes.shape()[1] {
            let s = 1. / (1. + (-logits[[0, i, 1]]).exp());
            if s < min {
                continue;
            }
            let (cx, cy, bw, bh) = (
                boxes[[0, i, 0]],
                boxes[[0, i, 1]],
                boxes[[0, i, 2]],
                boxes[[0, i, 3]],
            );
            if (rx > 0. && cx - bw / 2. < 0.008)
                || (ry > 0. && cy - bh / 2. < 0.008)
                || (rx + rw < 0.999 && cx + bw / 2. > 0.992)
                || (ry + rh < 0.999 && cy + bh / 2. > 0.992)
            {
                continue;
            }
            if bh > 0.005 && bw > 0.001 {
                res.push(Candidate {
                    x: cx * rw + rx,
                    y: cy * rh + ry,
                    w: bw * rw,
                    h: bh * rh,
                    score: s,
                })
            }
        }
        Ok(())
    }
}
impl Detector for Rf {
    fn detect(&self, img: &RgbaImage, detail: bool) -> Result<Vec<Candidate>> {
        ensure!(img.width() > 0 && img.height() > 0, "空白画面无法识别");
        let side = self.1;
        // Reuse one input tensor for all four detail crops and the full view.
        let mut input = Tensor::from_array(([1, 3, side, side], vec![0f32; 3 * side * side]))?;
        let mut boxes = Vec::with_capacity(64);
        self.scan(img, &mut input, [0., 0., 1., 1.], 0.38, &mut boxes)?;
        if detail {
            for y in [0., 0.40] {
                for x in [0., 0.43] {
                    self.scan(img, &mut input, [x, y, 0.57, 0.60], 0.48, &mut boxes)?
                }
            }
        }
        boxes.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut keep = Vec::new();
        for b in boxes {
            if !keep.iter().any(|a| b.overlaps(a)) {
                keep.push(b)
            }
        }
        Ok(keep)
    }
}

struct CachedDetection {
    detail: bool,
    frame: Weak<RgbaImage>,
    boxes: Vec<Candidate>,
}

#[derive(Default)]
struct PausedFrameCache(Vec<CachedDetection>);

impl PausedFrameCache {
    // An allocation can only identify the same image while it is still live.
    // A weak reference prevents address reuse without retaining the RGBA payload.
    fn get(&self, img: &Arc<RgbaImage>, detail: bool) -> Option<Vec<Candidate>> {
        let key = Arc::downgrade(img);
        self.0
            .iter()
            .find(|entry| entry.detail == detail && entry.frame.ptr_eq(&key))
            .map(|entry| entry.boxes.clone())
    }
    fn put(&mut self, img: &Arc<RgbaImage>, detail: bool, boxes: &[Candidate]) {
        self.0.retain(|entry| entry.frame.strong_count() > 0);
        if self.0.len() >= 8 {
            self.0.remove(0);
        }
        self.0.push(CachedDetection {
            detail,
            frame: Arc::downgrade(img),
            boxes: boxes.to_vec(),
        });
    }
}

type Request = Option<(u64, Arc<RgbaImage>, bool)>;
pub struct Vision {
    pub send: ch::Sender<Request>,
    pub recv: ch::Receiver<(u64, Result<Vec<Candidate>>)>,
}
impl Vision {
    pub fn release(&self) {
        let _ = self.send.send(None);
    }
    pub fn spawn(ctx: egui::Context) -> Self {
        let (send, input) = ch::unbounded::<Request>();
        let (out, recv) = ch::unbounded();
        std::thread::spawn(move || {
            let mut detector: Option<(bool, Rf)> = None;
            let mut cache = PausedFrameCache::default();
            loop {
                let request = match input.recv_timeout(std::time::Duration::from_secs(20)) {
                    Ok(v) => v,
                    Err(ch::RecvTimeoutError::Timeout) => None,
                    Err(ch::RecvTimeoutError::Disconnected) => break,
                };
                // Coalesce redundant requests but honor intervening release signals.
                let mut pending = None;
                for next in std::iter::once(request).chain(input.try_iter()) {
                    if next.is_none() {
                        drop(detector.take());
                        // Keep only metadata for live frames while unloading model weights.
                        cache.0.retain(|v| v.frame.strong_count() > 0);
                    }
                    pending = next;
                }
                let Some((id, img, detail)) = pending else {
                    continue;
                };
                let result =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<_> {
                        if let Some(boxes) = cache.get(&img, detail) {
                            return Ok(boxes);
                        }
                        if detector.as_ref().is_none_or(|(mode, _)| *mode != detail) {
                            drop(detector.take());
                            let name = if detail { "medium" } else { "nano" };
                            let model = Rf::load(&resource("models"), name).with_context(|| {
                                if detail {
                                    "质量模型不可用，可切换快速"
                                } else {
                                    "快速模型不可用，可切换质量"
                                }
                            })?;
                            detector = Some((detail, model));
                        }
                        let boxes = detector.as_ref().unwrap().1.detect(&img, detail)?;
                        cache.put(&img, detail, &boxes);
                        Ok(boxes)
                    }))
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("识别运行库异常，仍可手工画图")));
                if out.send((id, result)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self { send, recv }
    }
}

/// User-switchable turf prior. The original boxes remain available.
pub fn on_grass(im: &RgbaImage, b: &Candidate) -> bool {
    let [x, y] = b.foot();
    let mut n = 0;
    let mut green = 0;
    for i in -5..=5 {
        for j in -2..=2 {
            let px = x + b.w.max(0.01) * i as f32 * 0.25;
            let py = y + b.h * j as f32 * 0.075;
            if !(0.0..1.0).contains(&px) || !(0.0..1.0).contains(&py) {
                continue;
            }
            let c = im.get_pixel(
                (px * im.width() as f32) as u32,
                (py * im.height() as f32) as u32,
            );
            let (r, g, b) = (c[0] as f32, c[1] as f32, c[2] as f32);
            n += 1;
            if g > r * 1.035 && g > b * 1.20 && g > 35. {
                green += 1
            }
        }
    }
    n > 0 && green * 4 >= n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_keeps_rgb_planes_and_overwrites_the_previous_crop() {
        let img = RgbaImage::from_fn(2, 2, |x, y| {
            image::Rgba([(x * 100) as u8, (y * 201) as u8, 10, 255])
        });
        let mut pixels = [0.; 12];
        Rf::sample_rgb(&img, 2, [0., 0., 1., 1.], &mut pixels);
        assert_eq!(
            pixels,
            [0., 100., 0., 100., 0., 0., 201., 201., 10., 10., 10., 10.].map(|v| v / 255.)
        );
        Rf::sample_rgb(&img, 2, [0.25, 0.25, 0.5, 0.5], &mut pixels);
        assert_eq!(
            pixels,
            [25., 75., 25., 75., 50., 50., 151., 151., 10., 10., 10., 10.].map(|v| v / 255.)
        );
        Rf::sample_rgb(&img, 1, [0., 0., 1., 1.], &mut pixels[..3]);
        assert_eq!(&pixels[..3], &[50. / 255., 101. / 255., 10. / 255.]);
    }

    #[test]
    fn cache_is_bound_to_decoded_frame_and_mode() {
        let mut cache = PausedFrameCache::default();
        let a = Arc::new(RgbaImage::new(2, 2));
        let b = Arc::new((*a).clone());
        cache.put(&a, false, &[]);
        assert!(cache.get(&a.clone(), false).is_some());
        assert!(cache.get(&a, true).is_none());
        assert!(cache.get(&b, false).is_none());
        assert_eq!(Arc::strong_count(&a), 1);
        drop(a);
        cache.put(&b, true, &[]);
        assert_eq!(cache.0.len(), 1);
    }

    #[test]
    fn cache_never_reuses_a_mutated_frame_and_is_bounded() {
        let mut cache = PausedFrameCache::default();
        let mut frame = Arc::new(RgbaImage::new(1, 1));
        cache.put(&frame, false, &[]);
        Arc::make_mut(&mut frame)[(0, 0)][0] = 42;
        assert!(cache.get(&frame, false).is_none());
        let frames: Vec<_> = (0..9).map(|_| Arc::new(RgbaImage::new(1, 1))).collect();
        for f in &frames {
            cache.put(f, false, &[]);
        }
        assert_eq!(cache.0.len(), 8);
        assert!(cache.get(&frames[0], false).is_none());
        assert!(cache.get(&frames[8], false).is_some());
    }
}
