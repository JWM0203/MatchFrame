//! Platform media I/O.
//! All editor times are integral 100 ns presentation ticks.
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
use anyhow::bail;
use anyhow::{anyhow, ensure, Context, Result};
use crossbeam_channel as ch;
#[cfg(target_os = "macos")]
pub use mac::Video;
#[cfg(target_os = "macos")]
use mac::{bytes, write_clip};
#[cfg(target_os = "macos")]
pub(crate) use mac::{samples, track_nv12};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Instant,
};
#[cfg(windows)]
use windows::{
    core::{GUID, HSTRING, PROPVARIANT},
    Win32::{Media::MediaFoundation::*, System::Com::*},
};
pub type Tick = i64;
pub const SEC: Tick = 10_000_000;
#[cfg(windows)]
const V: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
#[cfg(windows)]
const A: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
#[cfg(windows)]
const ALL: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
pub fn seconds(t: Tick) -> f64 {
    t as f64 / SEC as f64
}
pub fn stamp(t: Tick) -> String {
    let s = t.max(0) / SEC;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
pub fn precise(t: Tick) -> String {
    format!("{}.{:03}", stamp(t), (t.max(0) % SEC) / 10000)
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Info {
    pub w: u32,
    pub h: u32,
    pub dur: Tick,
    pub num: u32,
    pub den: u32,
    pub audio: bool,
    pub rot: u32,
}
impl Info {
    pub fn dt(&self) -> Tick {
        (SEC * self.den.max(1) as i64 / self.num.max(1) as i64).max(1)
    }
    pub fn size(&self) -> [u32; 2] {
        if !self.rot.is_multiple_of(180) {
            [self.h, self.w]
        } else {
            [self.w, self.h]
        }
    }
}
#[derive(Clone)]
pub struct Frame {
    pub t: Tick,
    pub len: Tick,
    pub img: Arc<image::RgbaImage>,
}
impl Frame {
    pub fn end(&self) -> Tick {
        self.t + self.len
    }
}
#[cfg(windows)]
struct Apartment;
#[cfg(windows)]
impl Apartment {
    fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(e.into());
            }
            Ok(Self)
        }
    }
}
#[cfg(windows)]
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}
#[cfg(windows)]
fn pair(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}
#[cfg(windows)]
fn split(v: u64) -> (u32, u32) {
    ((v >> 32) as u32, v as u32)
}
#[cfg(windows)]
struct Reader {
    src: IMFSourceReader,
    idx: u32,
    ty: IMFMediaType,
    _com: Apartment,
}
#[cfg(windows)]
fn wide(p: &Path) -> HSTRING {
    HSTRING::from(p.as_os_str())
}
#[cfg(windows)]
impl Reader {
    fn new(path: &Path, idx: u32, rgb: bool) -> Result<Self> {
        unsafe {
            let com = Apartment::new()?;
            ensure!(path.is_file(), "原片未找到");
            let mut attr = None;
            MFCreateAttributes(&mut attr, 3)?;
            let attr = attr.unwrap();
            if rgb {
                attr.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            }
            let src = MFCreateSourceReaderFromURL(&wide(path), &attr)
                .context("系统不支持此录像，请选择 H.264 MP4")?;
            src.SetStreamSelection(ALL, false)?;
            src.SetStreamSelection(idx, true)?;
            let ty = MFCreateMediaType()?;
            if idx == V {
                ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                ty.SetGUID(
                    &MF_MT_SUBTYPE,
                    if rgb {
                        &MFVideoFormat_RGB32
                    } else {
                        &MFVideoFormat_NV12
                    },
                )?;
            } else {
                ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                ty.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
                ty.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            }
            src.SetCurrentMediaType(idx, None, &ty)
                .context("视频或音频解码组件不可用")?;
            let ty = src.GetCurrentMediaType(idx)?;
            Ok(Self {
                src,
                idx,
                ty,
                _com: com,
            })
        }
    }
    fn seek(&self, t: Tick) -> Result<()> {
        unsafe {
            self.src
                .SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(t.max(0)))?
        };
        Ok(())
    }
    fn sample(&self) -> Result<Option<(Tick, IMFSample)>> {
        unsafe {
            loop {
                let (mut t, mut f, mut s) = (0, 0, None);
                self.src
                    .ReadSample(self.idx, 0, None, Some(&mut f), Some(&mut t), Some(&mut s))?;
                if let Some(s) = s {
                    return Ok(Some((t, s)));
                }
                if f & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return Ok(None);
                }
                ensure!(f & MF_SOURCE_READERF_ERROR.0 as u32 == 0, "解码中断");
            }
        }
    }
    fn sound_format(&self) -> Result<(u32, u32)> {
        unsafe {
            let n = self.ty.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?;
            let rate = self.ty.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?;
            ensure!(
                n > 0
                    && n <= 8
                    && rate > 0
                    && self.ty.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)? == 16,
                "不支持的音轨格式"
            );
            Ok((n, rate))
        }
    }
}
#[cfg(windows)]
fn bytes<T>(s: &IMFSample, f: impl FnOnce(&[u8]) -> T) -> Result<T> {
    unsafe {
        let b = s.ConvertToContiguousBuffer()?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0;
        b.Lock(&mut ptr, None, Some(&mut len))?;
        let value = if len == 0 {
            f(&[])
        } else {
            f(std::slice::from_raw_parts(ptr, len as usize))
        };
        b.Unlock()?;
        Ok(value)
    }
}
/// Decode linearly, mapping only sampled NV12 surfaces. Times always refer to
/// real presentation timestamps, including on variable frame rate video.
#[cfg(windows)]
pub(crate) fn samples(
    path: &Path,
    info: &Info,
    step: Tick,
    cancel: &AtomicBool,
    mut visit: impl FnMut(Tick, &[u8], usize) -> Result<()>,
) -> Result<()> {
    ensure!(info.rot == 0, "分析前请先将旋转录像转正");
    let reader = Reader::new(path, V, false)?;
    let (w, h) = unsafe { split(reader.ty.GetUINT64(&MF_MT_FRAME_SIZE)?) };
    let pitch = unsafe { reader.ty.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(w) } as usize;
    ensure!(
        (w, h) == (info.w, info.h)
            && w >= 2
            && h >= 2
            && w % 2 == 0
            && h % 2 == 0
            && (w as usize..=16384).contains(&pitch)
            && step > 0,
        "暂不支持此录像的尺寸或行宽"
    );
    let mut due = 0;
    let mut end = None;
    while let Some((pts, s)) = reader.sample()? {
        ensure!(!cancel.load(Ordering::Relaxed), "分析已取消");
        if pts >= info.dur {
            break;
        }
        end = Some(pts);
        if pts < due {
            continue;
        }
        bytes(&s, |buf| -> Result<()> {
            ensure!(buf.len() >= pitch * h as usize * 3 / 2, "不完整的视频帧");
            visit(pts, buf, pitch)
        })??;
        due = (pts / step + 1) * step;
    }
    ensure!(
        end.is_some_and(|t| t + 2 * SEC + info.dt() >= info.dur),
        "录像解码提前结束，未写入不完整的结果"
    );
    Ok(())
}

/// NV12 has a full luma plane followed by an interleaved half-height chroma
/// plane. Media Foundation can expose 1088 coded lines for 1080 visible lines.
pub(crate) fn nv12_luma_len(bytes: usize, pitch: usize, visible: usize) -> Option<usize> {
    let coded = bytes / (3 * pitch) * 2;
    (coded >= visible && coded <= visible + 127 && bytes == coded * pitch * 3 / 2)
        .then_some(coded * pitch)
}

/// Borrowed planes valid while MF has the source sample locked.
pub(crate) struct Nv12<'a> {
    pub w: u32,
    pub h: u32,
    y: &'a [u8],
    uv: &'a [u8],
    pitch: usize,
    hd: bool,
}
impl Nv12<'_> {
    #[inline]
    pub fn rgb(&self, x: usize, y: usize) -> [u8; 3] {
        let i = y / 2 * self.pitch + (x & !1);
        let l = (self.y[y * self.pitch + x] as i32 - 16) * 298 + 128;
        let u = self.uv[i] as i32 - 128;
        let v = self.uv[i + 1] as i32 - 128;
        let color = if self.hd {
            [l + 459 * v, l - 55 * u - 136 * v, l + 541 * u]
        } else {
            [l + 409 * v, l - 100 * u - 208 * v, l + 516 * u]
        };
        color.map(|c| (c >> 8).clamp(0, 255) as u8)
    }
}

/// Seek once, then process each presentation timestamp. Only the short
/// mapping step holds an MF buffer lock. Consumers may block between frames.
/// False indicates that no frame was emitted and RGB fallback is possible.
#[cfg(windows)]
pub(crate) fn track_nv12<T>(
    path: &Path,
    start: Tick,
    end: Tick,
    cancel: &AtomicBool,
    mut map: impl FnMut(Tick, Nv12<'_>) -> Result<T>,
    mut visit: impl FnMut(Tick, Tick, Tick, T) -> Result<bool>,
) -> Result<bool> {
    let Ok(r) = Reader::new(path, V, false) else {
        return Ok(false);
    };
    let (duration, rot) = unsafe {
        let duration = i64::try_from(
            &r.src
                .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)?,
        )?;
        let native = r.src.GetNativeMediaType(V, 0)?;
        (
            duration,
            native.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or_default(),
        )
    };
    let end = end.min(duration);
    ensure!(start >= 0 && start < end, "跟踪时段无效");
    let (w, h) = unsafe { split(r.ty.GetUINT64(&MF_MT_FRAME_SIZE)?) };
    let pitch = unsafe { r.ty.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(w) } as usize;
    let matrix = unsafe { r.ty.GetUINT32(&MF_MT_YUV_MATRIX).unwrap_or_default() };
    let range = unsafe {
        r.ty.GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE)
            .unwrap_or_default()
    };
    if rot != 0
        || !(2..=8192).contains(&w)
        || !(2..=8192).contains(&h)
        || !w.is_multiple_of(2)
        || !h.is_multiple_of(2)
        || !(w as usize..=16384).contains(&pitch)
        || !matches!(range, 0 | 2)
        || !matches!(matrix, 0..=2)
    {
        return Ok(false);
    }
    let hd = matrix == 1 || (matrix == 0 && h > 576);
    r.seek(start)?;
    let mut next = r.sample()?;
    if next.as_ref().is_none_or(|(t, _)| *t > start) {
        r.seek((start - 2 * SEC).max(0))?;
        next = r.sample()?;
    }
    let mut first = true;
    while let Some((pts, s)) = next {
        ensure!(!cancel.load(Ordering::Relaxed), "已取消跟踪");
        let t = pts.max(0);
        if t < start {
            next = r.sample()?;
            continue;
        }
        if first && t != start {
            return Ok(false);
        }
        next = r.sample()?;
        let until = next.as_ref().map_or(end, |p| p.0).min(end);
        ensure!(until > t, "视频帧时刻不连续");
        let item = bytes(&s, |buf| -> Result<Option<T>> {
            let Some(offset) = nv12_luma_len(buf.len(), pitch, h as usize) else {
                return Ok(None);
            };
            let (y, uv) = buf.split_at(offset);
            map(
                t,
                Nv12 {
                    w,
                    h,
                    y,
                    uv,
                    pitch,
                    hd,
                },
            )
            .map(Some)
        })??;
        drop(s);
        let Some(item) = item else {
            ensure!(first, "视频帧尺寸变化");
            return Ok(false);
        };
        first = false;
        if !visit(t, until, end, item)? || until >= end {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(windows)]
#[test]
#[ignore = "requires fixtures/match1.mp4 and fixtures/match2.mp4"]
fn tracking_nv12_matches_hd_rgb_and_timestamps() -> Result<()> {
    for n in [1, 2] {
        let path = PathBuf::from(format!("fixtures/match{n}.mp4"));

        let mut video = Video::new(&path)?;
        let info = video.info.clone();
        let start = 6 * SEC;
        let mut seen = 0;
        assert!(track_nv12(
            &path,
            start,
            start + 3 * info.dt(),
            &false.into(),
            |_, frame| {
                let mut pixels = Vec::new();
                for y in (0..info.h).step_by(17) {
                    for x in (0..info.w).step_by(17) {
                        pixels.push(frame.rgb(x as usize, y as usize));
                    }
                }
                Ok(pixels)
            },
            |t, until, _, pixels| {
                let rgb = video.at(t)?;
                assert_eq!((t, until), (start + seen * info.dt(), rgb.end()));
                let mut pixels = pixels.into_iter();
                for y in (0..info.h).step_by(17) {
                    for x in (0..info.w).step_by(17) {
                        assert_eq!(pixels.next().unwrap(), rgb.img.get_pixel(x, y).0[..3]);
                    }
                }
                seen += 1;
                Ok(true)
            }
        )?);
        assert_eq!(seen, 3);
    }
    Ok(())
}

#[cfg(windows)]
pub struct Video {
    r: Reader,
    pub info: Info,
    stride: i32,
    next: Option<(Tick, IMFSample)>,
    last: Option<Frame>,
}
#[cfg(windows)]
impl Video {
    pub fn new(path: &Path) -> Result<Self> {
        unsafe {
            let r = Reader::new(path, V, true)?;
            let dur = i64::try_from(&r.src.GetPresentationAttribute(
                MF_SOURCE_READER_MEDIASOURCE.0 as u32,
                &MF_PD_DURATION,
            )?)?;
            ensure!(dur > 0, "录像时长无效");
            let (w, h) = split(r.ty.GetUINT64(&MF_MT_FRAME_SIZE)?);
            ensure!(
                w >= 2 && h >= 2 && w <= 8192 && h <= 8192,
                "不支持的画面尺寸"
            );
            let native = r.src.GetNativeMediaType(V, 0)?;
            let (num, den) = split(native.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(pair(30, 1)));
            let rot = native.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or_default();
            let audio = r.src.GetNativeMediaType(A, 0).is_ok();
            let stride =
                r.ty.GetUINT32(&MF_MT_DEFAULT_STRIDE)
                    .map(|v| v as i32)
                    .unwrap_or(-(w as i32) * 4);
            let info = Info {
                w,
                h,
                dur,
                num: num.max(1),
                den: den.max(1),
                audio,
                rot,
            };
            Ok(Self {
                r,
                info,
                stride,
                next: None,
                last: None,
            })
        }
    }
    fn decode_rgb32(s: &IMFSample, stride_bytes: i32, rgba: &mut image::RgbaImage) -> Result<()> {
        let (w, h) = rgba.dimensions();
        let pitch = w as usize * 4;
        bytes(s, |buf| -> Result<()> {
            let stride = stride_bytes.unsigned_abs() as usize;
            ensure!(
                stride >= pitch && buf.len() >= stride * h as usize,
                "解码帧不完整"
            );
            for (y, output) in rgba.chunks_exact_mut(pitch).enumerate() {
                let off = (if stride_bytes < 0 {
                    h as usize - 1 - y
                } else {
                    y
                }) * stride;
                for (a, b) in output
                    .chunks_exact_mut(4)
                    .zip(buf[off..off + pitch].chunks_exact(4))
                {
                    a.copy_from_slice(&[b[2], b[1], b[0], 255])
                }
            }
            Ok(())
        })?
    }
    fn pixels(&self, s: &IMFSample) -> Result<Arc<image::RgbaImage>> {
        let (w, h) = (self.info.w, self.info.h);
        let mut rgba = image::RgbaImage::new(w, h);
        Self::decode_rgb32(s, self.stride, &mut rgba)?;
        Ok(Arc::new(match self.info.rot {
            90 => image::imageops::rotate90(&rgba),
            180 => image::imageops::rotate180(&rgba),
            270 => image::imageops::rotate270(&rgba),
            _ => rgba,
        }))
    }
    // Decode forward from a key frame. Use the following sample to determine the real end.
    pub fn at(&mut self, t: Tick) -> Result<Frame> {
        self.at_cancel(t, || false)
    }
    fn at_cancel(&mut self, t: Tick, stop: impl Fn() -> bool) -> Result<Frame> {
        let t = t.clamp(0, self.info.dur - 1);
        if let Some(v) = &self.last {
            if t >= v.t && t < v.end() {
                return Ok(v.clone());
            }
        }
        let cont = self
            .last
            .as_ref()
            .is_some_and(|v| t >= v.end() && t - v.end() < SEC / 2)
            && self.next.is_some();
        if !cont {
            self.r.seek(t)?;
            self.next = None;
        }
        let (mut pos, mut sample) = match self.next.take() {
            Some(v) => v,
            None => match self.r.sample()? {
                Some(v) => v,
                None => {
                    self.r.seek((t - 2 * SEC).max(0))?;
                    self.r.sample()?.context("录像中没有视频帧")?
                }
            },
        };
        if pos > t && t > 0 {
            self.r.seek((t - SEC * 2).max(0))?;
            (pos, sample) = self.r.sample()?.context("定位失败")?;
        }
        loop {
            if stop() {
                self.last = None;
                self.next = None;
                bail!("已取消")
            }
            self.next = self.r.sample()?;
            if let Some((nt, _)) = &self.next {
                if *nt <= t {
                    (pos, sample) = self.next.take().unwrap();
                    continue;
                }
            }
            let end = self.next.as_ref().map(|p| p.0).unwrap_or(self.info.dur);
            let frame = Frame {
                t: pos.max(0),
                len: (end - pos.max(0)).max(1),
                img: self.pixels(&sample)?,
            };
            self.last = Some(frame.clone());
            return Ok(frame);
        }
    }
}
pub struct Decoder {
    send: ch::Sender<(u64, Tick)>,
    pub recv: ch::Receiver<(u64, Result<Frame>)>,
    pub serial: u64,
    busy: bool,
}
impl Decoder {
    pub fn open(p: PathBuf, ctx: egui::Context) -> Self {
        let (tx, rx) = ch::unbounded::<(u64, Tick)>();
        let (out, recv) = ch::unbounded();
        std::thread::spawn(move || {
            let mut v = match Video::new(&p) {
                Ok(v) => v,
                Err(e) => {
                    let _ = out.send((0, Err(e)));
                    ctx.request_repaint();
                    return;
                }
            };
            while let Ok(mut req) = rx.recv() {
                while let Ok(new) = rx.try_recv() {
                    req = new
                }
                let result = v.at_cancel(req.1, || !rx.is_empty());
                if out.send((req.0, result)).is_err() {
                    break;
                }
                ctx.request_repaint()
            }
        });
        Self {
            send: tx,
            recv,
            serial: 0,
            busy: false,
        }
    }
    pub fn ask(&mut self, t: Tick, interrupt: bool) {
        if interrupt || !self.busy {
            self.serial += 1;
            self.busy = self.send.send((self.serial, t)).is_ok()
        }
    }
    pub fn discard(&mut self) {
        self.serial += 1;
        self.busy = false
    }
    pub fn poll(&mut self) -> Option<Result<Frame>> {
        while let Ok((id, r)) = self.recv.try_recv() {
            if id == self.serial || id == 0 {
                self.busy = false;
                return Some(r);
            }
        }
        None
    }
}

// The device callback samples a time-stamped PCM window, so a pause/seek never
// plays the tail of the previous segment. Keep all COM calls off this callback.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
#[derive(Clone, Copy)]
pub struct Run {
    pub start: Instant,
    pub at: Tick,
    pub rate: f64,
}
impl Run {
    pub fn now(&self) -> Tick {
        self.at + (self.start.elapsed().as_secs_f64() * self.rate * SEC as f64) as Tick
    }
}
type Packet = (Tick, Vec<i16>);
struct AudioWindow {
    packets: std::collections::VecDeque<Packet>,
    run: Option<Run>,
}
pub struct Sound {
    pub cmd: ch::Sender<Option<Run>>,
    pub errors: ch::Receiver<String>,
}
impl Sound {
    pub fn open(path: PathBuf) -> Self {
        let (cmd, rx) = ch::unbounded();
        let (tx, errors) = ch::unbounded();
        std::thread::spawn(move || {
            if let Err(e) = play_audio(&path, rx) {
                let _ = tx.send(format!("音轨不可用　{e}"));
            }
        });
        Self { cmd, errors }
    }
}
fn play_audio(path: &Path, rx: ch::Receiver<Option<Run>>) -> Result<()> {
    #[cfg(windows)]
    let r = Reader::new(path, A, false)?;
    #[cfg(windows)]
    let (chan, hz) = r.sound_format()?;
    #[cfg(target_os = "macos")]
    let (mut r, chan, hz) = (mac::Audio::new(path), 2u32, 48000u32);
    let dev = cpal::default_host()
        .default_output_device()
        .context("未找到音频设备")?;
    let cfg = dev.default_output_config()?;
    let outs = cfg.channels() as usize;
    let rate = cfg.sample_rate().0;
    let state = Arc::new(std::sync::Mutex::new(AudioWindow {
        packets: Default::default(),
        run: None,
    }));
    let data = state.clone();
    let fill = move |out: &mut [f32]| {
        out.fill(0.0);
        let Ok(mut q) = data.try_lock() else { return };
        let Some(c) = q.run else { return };
        let now = c.now();
        for (j, chunk) in out.chunks_exact_mut(outs).enumerate() {
            let t = now + ((j as f64) * SEC as f64 * c.rate / rate as f64) as i64;
            while let Some((ts, s)) = q.packets.front() {
                if *ts > t {
                    break;
                }
                let n = ((t - ts) * hz as i64 / SEC) as usize * chan as usize;
                if n + chan as usize > s.len() {
                    q.packets.pop_front();
                    continue;
                }
                for (k, a) in chunk.iter_mut().enumerate() {
                    *a = s[n + k % chan as usize] as f32 / 32768.0;
                }
                break;
            }
        }
    };
    let cfg: cpal::StreamConfig = cfg.into();
    let stream = dev.build_output_stream(&cfg, move |d: &mut [f32], _| fill(d), |_| {}, None)?;
    stream.play()?;
    let mut active = false;
    loop {
        let msg = if !active || state.lock().unwrap().packets.len() > 16 {
            match rx.recv_timeout(std::time::Duration::from_millis(if active {
                5
            } else {
                250
            })) {
                Ok(m) => Some(m),
                Err(ch::RecvTimeoutError::Disconnected) => break,
                Err(_) => continue,
            }
        } else {
            match rx.try_recv() {
                Ok(m) => Some(m),
                Err(ch::TryRecvError::Disconnected) => break,
                Err(_) => None,
            }
        };
        if let Some(run) = msg {
            {
                let mut q = state.lock().unwrap();
                q.packets.clear();
                q.run = run
            }
            active = run.is_some();
            #[cfg(target_os = "macos")]
            if run.is_none() {
                r = mac::Audio::new(path);
            }
            if let Some(c) = run {
                r.seek(c.at)?
            }
            continue;
        }
        if let Some((ts, s)) = r.sample()? {
            let pcm = bytes(&s, |b| {
                b.chunks_exact(2)
                    .map(|x| i16::from_le_bytes([x[0], x[1]]))
                    .collect()
            })?;
            state.lock().unwrap().packets.push_back((ts, pcm));
        } else {
            active = false
        }
    }
    Ok(())
}

#[cfg(windows)]
fn memory_sample(buf: &[u8], reverse_rows: Option<usize>) -> Result<IMFSample> {
    let len = u32::try_from(buf.len()).context("媒体样本太大")?;
    let pitch = reverse_rows.unwrap_or(buf.len());
    ensure!(
        pitch > 0 && buf.len().is_multiple_of(pitch),
        "媒体样本行宽无效"
    );
    unsafe {
        let b = MFCreateMemoryBuffer(len)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        // Copy into the encoder-owned buffer once. For bottom-up RGB this
        // reverses complete scanlines without an extra image-wide flip.
        for (i, row) in buf.rchunks_exact(pitch).enumerate() {
            std::ptr::copy_nonoverlapping(row.as_ptr(), p.add(i * pitch), pitch);
        }
        b.Unlock()?;
        b.SetCurrentLength(len)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        Ok(s)
    }
}
type Overlay<'a> = dyn Fn(Tick, &mut image::RgbaImage) -> Result<()> + 'a;

#[derive(Clone, Copy, Default)]
struct Render<'a> {
    overlay: Option<&'a Overlay<'a>>,
    holds: &'a [(Tick, Tick)],
}

// Split PCM packets at each original freeze point. Rebase source PTS by the
// exact cumulative delay and round silence only at the audio sample boundary.
#[cfg(windows)]
struct AudioTrack<'a> {
    writer: &'a IMFSinkWriter,
    stream: u32,
    width: usize,
    rate: Tick,
    start: Tick,
    end: Tick,
    delay: Tick,
    holds: &'a [(Tick, Tick)],
    abort: &'a AtomicBool,
}
#[cfg(windows)]
impl AudioTrack<'_> {
    fn write(&self, at: Tick, data: &[u8]) -> Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        ensure!(!self.abort.load(Ordering::Relaxed), "导出已取消");
        let piece = memory_sample(data, None)?;
        unsafe {
            piece.SetSampleTime(at.max(0))?;
            piece.SetSampleDuration((data.len() / self.width) as Tick * SEC / self.rate)?;
            self.writer.WriteSample(self.stream, &piece)?;
        }
        Ok(())
    }
    fn silence(&mut self, at: Tick, duration: Tick) -> Result<()> {
        let total =
            ((duration as i128 * self.rate as i128 + SEC as i128 / 2) / SEC as i128) as Tick;
        let zero = [0u8; 16384];
        let mut done = 0;
        while done < total {
            let frames = (total - done).min(4096);
            let stamp = at - self.start
                + self.delay
                + (done as i128 * SEC as i128 / self.rate as i128) as Tick;
            self.write(stamp, &zero[..frames as usize * self.width])?;
            done += frames;
        }
        self.delay += duration;
        self.holds = &self.holds[1..];
        Ok(())
    }
    fn packet(&mut self, at: Tick, buf: &[u8]) -> Result<()> {
        let limit = buf.len() / self.width;
        let rate = self.rate;
        let index = |t: Tick, round_up: bool| {
            let delta = (t as i128 - at as i128).max(0);
            let units = delta * rate as i128 + if round_up { SEC as i128 - 1 } else { 0 };
            (units / SEC as i128).min(limit as i128) as usize
        };
        let mut from = index(self.start, true);
        let end = index(self.end, false);
        if from >= end {
            return Ok(());
        }
        let stamp = |i: usize| at + i as Tick * SEC / rate;
        while let Some(&(pos, duration)) = self.holds.first() {
            let cut = index(pos, true).max(from);
            if cut >= end {
                break;
            }
            self.write(
                stamp(from) - self.start + self.delay,
                &buf[from * self.width..cut * self.width],
            )?;
            self.silence(pos, duration)?;
            from = cut;
        }
        self.write(
            stamp(from) - self.start + self.delay,
            &buf[from * self.width..end * self.width],
        )
    }
}

#[cfg(windows)]
fn write_clip(
    path: &Path,
    to: &Path,
    info: &Info,
    range: std::ops::Range<Tick>,
    abort: &AtomicBool,
    progress: impl Fn(f32),
    render: Render<'_>,
) -> Result<usize> {
    let (start, end) = (range.start, range.end);
    unsafe {
        let video = Reader::new(path, V, render.overlay.is_some())?;
        let mut paint = if let Some(draw) = render.overlay {
            let (w, h) = split(video.ty.GetUINT64(&MF_MT_FRAME_SIZE)?);
            let native = video.src.GetNativeMediaType(V, 0)?;
            ensure!(
                native.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or_default() == 0,
                "旋转录像暂不支持带标注导出，请先将原片转正"
            );
            ensure!(
                (w, h) == (info.w, info.h)
                    && (2..=8192).contains(&w)
                    && (2..=8192).contains(&h)
                    && w.is_multiple_of(2)
                    && h.is_multiple_of(2),
                "带标注导出需要与工程匹配且宽高为偶数的录像"
            );
            let stride = video
                .ty
                .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                .map(|v| v as i32)
                .unwrap_or(-(w as i32) * 4);
            ensure!(stride.unsigned_abs() == w * 4, "不支持此录像的解码行宽");
            Some((draw, stride, image::RgbaImage::new(w, h)))
        } else {
            None
        };
        let audio = if info.audio {
            Some(Reader::new(path, A, false)?)
        } else {
            None
        };
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 2)?;
        let attrs = attrs.unwrap();
        // Let the encoder apply backpressure instead of queuing full-resolution RGBA frames.
        attrs.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 0)?;
        let wr = MFCreateSinkWriterFromURL(&wide(to), None, &attrs)?;
        let out = MFCreateMediaType()?;
        out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
        out.SetUINT32(
            &MF_MT_AVG_BITRATE,
            (info.w * info.h * 5).clamp(1_500_000, 34_000_000),
        )?;
        out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        out.SetUINT64(&MF_MT_FRAME_SIZE, pair(info.w, info.h))?;
        out.SetUINT64(&MF_MT_FRAME_RATE, pair(info.num, info.den))?;
        out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
        if info.rot != 0 {
            out.SetUINT32(&MF_MT_VIDEO_ROTATION, info.rot)?
        }
        let vi = wr.AddStream(&out)?;
        wr.SetInputMediaType(vi, &video.ty, None)
            .context("系统 H.264 编码器不支持该尺寸")?;
        let mut ai = 0;
        let (mut chans, mut hz) = (0, 0);
        if let Some(a) = &audio {
            (chans, hz) = a.sound_format()?;
            ensure!(
                chans <= 2 && [44100, 48000].contains(&hz),
                "仅支持 44.1 或 48 kHz 单声道与立体声导出"
            );
            let ty = MFCreateMediaType()?;
            ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            ty.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
            ty.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, chans)?;
            ty.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, hz)?;
            ty.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            ty.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 16000)?;
            ai = wr.AddStream(&ty)?;
            wr.SetInputMediaType(ai, &a.ty, None)?;
            a.seek(start)?;
        }
        wr.BeginWriting()?;
        let mut track = AudioTrack {
            writer: &wr,
            stream: ai,
            width: 2 * chans as usize,
            rate: hz as Tick,
            start,
            end,
            delay: 0,
            holds: render.holds,
            abort,
        };
        let mut freezes = render.holds;
        let mut delay = 0;
        video.seek(start)?;
        let mut count = 0;
        let mut cur = video.sample()?;
        let mut snd = if let Some(a) = &audio {
            a.sample()?
        } else {
            None
        };
        while let Some((t, s)) = cur.take() {
            if abort.load(Ordering::Relaxed) {
                bail!("导出已取消")
            }
            if t >= end {
                break;
            }
            cur = video.sample()?;
            let until = cur.as_ref().map(|p| p.0).unwrap_or(info.dur).min(end);
            if until <= start {
                continue;
            }
            let pts = t.max(start);
            if until <= pts {
                continue;
            }
            let s = if let Some((draw, stride, image)) = paint.as_mut() {
                Video::decode_rgb32(&s, *stride, image)?;
                // The first frame can start before the trim point. Draw against
                // its original presentation timestamp, never a synthetic frame index.
                draw(t, image)?;
                ensure!(
                    image.dimensions() == (info.w, info.h)
                        && image.as_raw().len() == info.w as usize * info.h as usize * 4,
                    "标注改变了画面尺寸"
                );
                ensure!(!abort.load(Ordering::Relaxed), "导出已取消");
                for pixel in image.chunks_exact_mut(4) {
                    pixel.swap(0, 2);
                    pixel[3] = 0;
                }
                memory_sample(image.as_raw(), (*stride < 0).then_some(info.w as usize * 4))?
            } else {
                s
            };
            s.SetSampleTime(pts - start + delay)?;
            s.SetSampleDuration(until - pts)?;
            wr.WriteSample(vi, &s)?;
            count += 1;
            while let Some(&(pos, duration)) = freezes.first() {
                if pos >= until {
                    break;
                }
                ensure!(pos >= pts, "定格位置没有可用画面");
                // Each repeated presentation has independent timestamps but
                // references the same immutable, already composited RGB buffer.
                let pixels = s.GetBufferByIndex(0)?;
                let frame_time = SEC as i128 * info.den.max(1) as i128;
                let frames = ((duration as i128 * info.num as i128 + frame_time / 2) / frame_time)
                    .clamp(1, duration as i128);
                let mut elapsed = 0;
                for i in 1..=frames {
                    ensure!(!abort.load(Ordering::Relaxed), "导出已取消");
                    // Rounded boundaries eliminate tiny trailing samples at 30 or 29.97 fps.
                    let next = (duration as i128 * i / frames) as Tick;
                    let dt = next - elapsed;
                    let held = MFCreateSample()?;
                    held.AddBuffer(&pixels)?;
                    held.SetSampleTime(until - start + delay)?;
                    held.SetSampleDuration(dt)?;
                    wr.WriteSample(vi, &held)?;
                    count += 1;
                    delay += dt;
                    elapsed = next;
                }
                freezes = &freezes[1..];
            }
            while snd.as_ref().is_some_and(|p| p.0 < until) {
                let (at, packet) = snd.take().unwrap();
                bytes(&packet, |b| track.packet(at, b))??;
                snd = audio.as_ref().unwrap().sample()?;
            }
            progress((until - start) as f32 / (end - start) as f32)
        }
        ensure!(count > 0, "选择范围内没有视频帧");
        ensure!(freezes.is_empty(), "定格位置没有可用画面");
        if audio.is_some() {
            while let Some(&(pos, duration)) = track.holds.first() {
                track.silence(pos, duration)?;
            }
        }
        wr.Finalize()?;
        Ok(count)
    }
}
pub fn export_clip(
    path: &Path,
    to: &Path,
    info: &Info,
    start: Tick,
    end: Tick,
    abort: &AtomicBool,
    progress: impl Fn(f32),
) -> Result<usize> {
    export_range(
        path,
        to,
        info,
        start..end,
        abort,
        progress,
        Render::default(),
    )
}

/// Burn annotations into the decoded image at each original video PTS.
/// The callback sees top-down RGBA pixels and absolute 100-nanosecond ticks.
#[allow(clippy::too_many_arguments)]
pub fn export_annotated(
    path: &Path,
    to: &Path,
    info: &Info,
    start: Tick,
    end: Tick,
    abort: &AtomicBool,
    progress: impl Fn(f32),
    overlay: impl Fn(Tick, &mut image::RgbaImage) -> Result<()>,
) -> Result<usize> {
    export_lesson(path, to, info, start, end, abort, &[], progress, overlay)
}

/// Insert pauses at strictly increasing source times, in 100 ns ticks.
/// The returned count includes repeated frames; the overlay runs once per source frame.
#[allow(clippy::too_many_arguments)]
pub fn export_lesson(
    path: &Path,
    to: &Path,
    info: &Info,
    start: Tick,
    end: Tick,
    abort: &AtomicBool,
    holds: &[(Tick, Tick)],
    progress: impl Fn(f32),
    overlay: impl Fn(Tick, &mut image::RgbaImage) -> Result<()>,
) -> Result<usize> {
    ensure!(info.rot == 0, "旋转录像暂不支持带标注导出，请先将原片转正");
    ensure!(!abort.load(Ordering::Relaxed), "导出已取消");
    ensure!(
        holds
            .iter()
            .all(|&(pos, duration)| (start..end).contains(&pos) && duration > 0)
            && holds.windows(2).all(|w| w[0].0 < w[1].0),
        "定格位置须在片段内、按时间递增，时长须大于零"
    );
    export_range(
        path,
        to,
        info,
        start..end,
        abort,
        progress,
        Render {
            overlay: Some(&overlay),
            holds,
        },
    )
}

fn export_range(
    path: &Path,
    to: &Path,
    info: &Info,
    range: std::ops::Range<Tick>,
    abort: &AtomicBool,
    progress: impl Fn(f32),
    render: Render<'_>,
) -> Result<usize> {
    let (start, end) = (range.start, range.end);
    ensure!(
        end > start && start >= 0 && start < info.dur && end <= info.dur,
        "片段范围不正确"
    );
    ensure!(!to.exists(), "请改用新文件名，不覆盖已有文件");
    let duration = render
        .holds
        .iter()
        .try_fold(end - start, |dur, &(_, pause)| dur.checked_add(pause))
        .context("定格总时长超出可用范围")?;
    let dir = to.parent().context("无效路径")?;
    let tmp = tempfile::Builder::new()
        .prefix(".mf-")
        .suffix(".mp4")
        .tempfile_in(dir)?
        .into_temp_path();
    let n = write_clip(path, &tmp, info, range, abort, progress, render)?;
    ensure!(!abort.load(Ordering::Relaxed), "导出已取消");
    {
        let mut v = Video::new(&tmp).context("生成文件无法重开")?;
        ensure!(v.info.audio == info.audio, "导出音轨检查失败");
        v.at(0)?;
        ensure!(
            (v.info.dur - duration).abs() <= info.dt() * 2 + SEC / 15,
            "导出时长异常"
        );
    }
    ensure!(!abort.load(Ordering::Relaxed), "导出已取消");
    tmp.persist_noclobber(to).map_err(|e| anyhow!(e.error))?;
    Ok(n)
}
