//! Fixed-shape local inference, independent of frame rate, filenames and editor state.
use super::{
    scoreboard::{self, Digit},
    Spot,
};
use crate::media::{self, Info, Tick, SEC};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
mod spivak;
const MODEL_SHA256: &str = "21d97b9a292bbc84d0b89232506d99f1c4cd1e60b9de0baf08c851cc5ddd799a";
const SAMPLE_STEP: Tick = 12 * SEC / 25;
const N: usize = 100;
const H: usize = 224;
const W: usize = 398;
const PIXELS: usize = H * W * 3;
const C: usize = 13;
const SHOT: usize = 8;
const GOAL: usize = 12;
type Prob = [f32; C];

#[derive(Serialize, Deserialize, Debug)]
pub struct Trace {
    #[serde(default)]
    pub spivak: bool,
    pub times: Vec<Tick>,
    pub probabilities: Vec<Prob>,
    pub(super) digits: Vec<(Tick, Vec<Digit>)>,
}

struct Image {
    rgb: Vec<u8>,
    t: Tick,
    digits: Vec<Digit>,
}

// Box sampling of luma and chroma in the decoded NV12 surface. No 1080p RGB copies.
struct Scale {
    columns: Vec<[usize; 4]>,
    rows: Vec<[usize; 4]>,
    height: usize,
}
impl Scale {
    fn new(info: &Info) -> Self {
        let indices = |n: usize, d: usize| {
            (0..d)
                .map(|i| std::array::from_fn(|j| ((i * 8 + j * 2 + 1) * n) / (8 * d)))
                .collect()
        };
        Self {
            columns: indices(info.w as usize, W),
            rows: indices(info.h as usize, H),
            height: info.h as usize,
        }
    }
    fn resize(&self, buf: &[u8], pitch: usize) -> Vec<u8> {
        let offset =
            media::nv12_luma_len(buf.len(), pitch, self.height).unwrap_or(self.height * pitch);
        let uv = &buf[offset..];
        let mut rgb = Vec::with_capacity(self.columns.len() * self.rows.len() * 3);
        for yr in &self.rows {
            let ylines = yr.map(|y| &buf[y * pitch..(y + 1) * pitch]);
            let cr = [yr[1], yr[3]].map(|y| &uv[y / 2 * pitch..(y / 2 + 1) * pitch]);
            for xc in &self.columns {
                let mut y = 0i32;
                let mut u = 0i32;
                let mut v = 0i32;
                for line in ylines {
                    for &x in xc {
                        y += line[x] as i32;
                    }
                }
                for line in cr {
                    for x in [xc[1] & !1, xc[3] & !1] {
                        u += line[x] as i32;
                        v += line[x + 1] as i32;
                    }
                }
                let y = (y - 256) * 298 + 2048;
                let u = (u - 512) * 4;
                let v = (v - 512) * 4;
                let byte = |x: i32| ((x >> 12).clamp(0, 255)) as u8;
                rgb.extend_from_slice(&[
                    byte(y + 459 * v),
                    byte(y - 55 * u - 136 * v),
                    byte(y + 541 * u),
                ]);
            }
        }
        rgb
    }
}

fn run_window(
    session: &ort::session::Session,
    images: &[Image],
    trace: &mut Trace,
    start: usize,
) -> Result<()> {
    let n = images.len();
    ensure!(n > 0 && n <= N, "分析帧数有误");
    let mut x = Vec::with_capacity(PIXELS * N);
    for i in 0..N {
        x.extend_from_slice(&images[i.min(n - 1)].rgb);
    }
    let input = ndarray::Array4::from_shape_vec((N, H, W, 3), x)?;
    let out = session.run(ort::inputs!["rgb"=>input]?)?;
    let result = out
        .get("probabilities")
        .context("模型缺少事件输出")?
        .try_extract_tensor::<f32>()?;
    ensure!(result.shape() == [N, C], "模型的输出维度有误");
    for (i, im) in images.iter().enumerate() {
        let p: Prob = std::array::from_fn(|j| result[[i, j]]);
        ensure!(p.iter().all(|v| v.is_finite()), "模型分数异常");
        if start + i < trace.times.len() {
            // Prefer predictions away from the two temporal boundaries.
            let weight = (i as f32 + 1.) / ((N / 2 + 1) as f32);
            let row = &mut trace.probabilities[start + i];
            for (a, b) in row.iter_mut().zip(p) {
                *a += weight * (b - *a);
            }
        } else {
            trace.times.push(im.t);
            trace.probabilities.push(p);
            if !im.digits.is_empty() {
                trace.digits.push((im.t, im.digits.clone()));
            }
        }
    }
    Ok(())
}

pub fn scan(
    path: &Path,
    info: &Info,
    models: &Path,
    cancel: &AtomicBool,
    progress: impl Fn(f32),
) -> Result<Trace> {
    let check = || -> Result<()> {
        ensure!(!cancel.load(Ordering::Relaxed), "分析已取消");
        Ok(())
    };
    check()?;
    ensure!(info.dur > 0 && info.w > 0 && info.h > 0, "请先打开比赛录像");
    if models.join(spivak::EXTRACTOR).is_file() {
        return spivak::run(path, info, models, cancel, progress);
    }
    let dll = models.join(crate::vision::RUNTIME);
    let model =
        std::fs::read(models.join("snbas.onnx")).context("缺少比赛分析模型，请重新安装完整版本")?;
    ensure!(
        dll.is_file() && format!("{:x}", Sha256::digest(&model)) == MODEL_SHA256,
        "比赛分析模型校验失败"
    );
    ort::init_from(dll.to_string_lossy())
        .with_name("MatchFrame")
        .commit()?;
    let threads = std::thread::available_parallelism()
        .map_or(4, usize::from)
        .clamp(1, 6);
    let session = ort::session::Session::builder()?
        .with_intra_threads(threads)?
        .with_inter_threads(1)?
        .commit_from_memory(&model)?;
    drop(model);
    let mut trace = Trace {
        spivak: false,
        times: vec![],
        probabilities: vec![],
        digits: vec![],
    };
    // Backpressure bounds memory even on multi-hour recordings. Drop the
    // receiver on error so a decoder waiting on a full channel can exit.
    std::thread::scope(|scope| -> Result<()> {
        let (tx, rx) = crossbeam_channel::bounded::<Image>(16);
        let decoder = scope.spawn(move || {
            let scale = Scale::new(info);
            let mut ocr = scoreboard::Reader::new();
            let mut index = 0;
            media::samples(path, info, SAMPLE_STEP, cancel, |t, buf, pitch| {
                let digits = if index % 2 == 0 {
                    ocr.read(buf, pitch, info.w as usize, info.h as usize)
                } else {
                    vec![]
                };
                index += 1;
                let frame = Image {
                    t,
                    rgb: scale.resize(buf, pitch),
                    digits,
                };
                tx.send(frame).map_err(|_| anyhow::anyhow!("分析已停止"))
            })
        });
        let mut chunk = Vec::with_capacity(N);
        let mut start = 0;
        for image in rx {
            check()?;
            progress((image.t as f32 / info.dur as f32).min(0.99));
            chunk.push(image);
            if chunk.len() == N {
                run_window(&session, &chunk, &mut trace, start)?;
                chunk.drain(..N / 2);
                start += N / 2;
            }
        }
        decoder
            .join()
            .map_err(|_| anyhow::anyhow!("视频解码任务中断"))??;
        check()?;
        if start + chunk.len() > trace.times.len() {
            run_window(&session, &chunk, &mut trace, start)?;
        }
        Ok(())
    })?;
    check()?;
    ensure!(!trace.times.is_empty(), "没有可分析的画面");
    progress(1.);
    Ok(trace)
}

impl Trace {
    fn shot_cutoff(&self) -> f32 {
        if !self.spivak {
            return 0.045;
        }
        // Lighting, camera distance and compression change the scale of
        // confidences across broadcasts. Estimate the high tail per recording.
        // No quota: a quiet recording can still yield zero suggestions.
        if self.times.last().copied().unwrap_or(0) < 15 * 60 * SEC
            || !self.probabilities.iter().any(|p| p[SHOT] >= 0.20)
        {
            return 0.25;
        }
        let mut scores: Vec<_> = self.probabilities.iter().map(|p| p[SHOT]).collect();
        let index = scores.len() * 199 / 200;
        scores
            .select_nth_unstable_by(index, f32::total_cmp)
            .1
            .clamp(0.08, 0.25)
    }

    fn weak_goal_time(&self, from: Tick, changed: Tick) -> Option<Tick> {
        // Only use a relative peak to locate a confirmed score change.
        // This rule must never create a new goal from a small logit.
        if !self.spivak {
            return None;
        }
        let a = self
            .times
            .partition_point(|&t| t < from.max(changed - 16 * SEC));
        let b = self.times.partition_point(|&t| t <= changed - SEC);
        if b < a + 8 {
            return None;
        }
        let window = &self.probabilities[a..b];
        let avg = window.iter().map(|p| p[GOAL]).sum::<f32>() / window.len() as f32;
        let (offset, peak) = window
            .iter()
            .enumerate()
            .max_by(|a, b| a.1[GOAL].total_cmp(&b.1[GOAL]))?;
        (peak[GOAL] > 4. * avg && peak[GOAL] > 1e-4).then(|| self.times[a + offset])
    }
    pub fn score_changes(&self) -> Vec<Tick> {
        scoreboard::changes(&self.digits, self.times.last().copied().unwrap_or(0))
    }
    pub fn events(&self) -> Vec<Spot> {
        let samples: Vec<_> = self
            .times
            .iter()
            .copied()
            .zip(&self.probabilities)
            .collect();
        let changes = self.score_changes();
        let mut goals = Vec::<Spot>::new();
        for (index, &changed) in changes.iter().enumerate() {
            // Scoreboard operators often post the score well after the shot.
            // Prefer recent finishes, but allow an isolated strong earlier peak.
            let from = (changed - 22 * SEC).max(if index == 0 {
                0
            } else {
                changes[index - 1] + 3 * SEC
            });
            let priority = |(t, p): (Tick, &Prob)| {
                let lag = (changed - t) as f32 / SEC as f32;
                let evidence = if self.spivak {
                    p[SHOT] + 0.35 * p[GOAL]
                } else {
                    p[GOAL] + 0.4 * p[SHOT]
                };
                evidence / (1. + (lag - 6.).abs() / 9.)
            };
            let best = samples
                .iter()
                .copied()
                .filter(|(t, _)| *t >= from && *t <= changed - SEC)
                .max_by(|a, b| priority(*a).total_cmp(&priority(*b)));
            if let Some((peak, p)) = best {
                let t = if p[GOAL].max(p[SHOT]) > if self.spivak { 0.04 } else { 0.025 } {
                    peak
                } else if let Some(t) = self.weak_goal_time(from, changed) {
                    t
                } else {
                    let before = changed - 5 * SEC;
                    samples[samples
                        .partition_point(|(t, _)| *t < before)
                        .min(samples.len() - 1)]
                    .0
                };
                goals.push(Spot {
                    kind: "goal".into(),
                    t,
                    score: p[GOAL],
                    scoreboard: true,
                });
            }
        }
        let peaks = |k: usize, threshold: f32, separation: Tick| {
            let mut candidates: Vec<_> = samples
                .iter()
                .filter(|(_, p)| p[k] >= threshold)
                .map(|&(t, p)| (t, p[k]))
                .collect();
            candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
            let mut selected = Vec::<(Tick, f32)>::new();
            for (t, s) in candidates {
                if !selected.iter().any(|a| (a.0 - t).abs() < separation) {
                    selected.push((t, s))
                }
            }
            selected
        };
        for (t, score) in peaks(
            GOAL,
            if changes.is_empty() {
                if self.spivak {
                    0.20
                } else {
                    0.075
                }
            } else {
                0.60
            },
            20 * SEC,
        ) {
            if !goals.iter().any(|e| (e.t - t).abs() < 25 * SEC) {
                goals.push(Spot {
                    kind: "goal".into(),
                    t,
                    score,
                    scoreboard: false,
                });
            }
        }
        let mut out = goals;
        for (t, score) in peaks(
            SHOT,
            self.shot_cutoff(),
            if self.spivak { 6 * SEC } else { 5 * SEC },
        ) {
            if !out
                .iter()
                // Suppress a finish already represented by a goal, including
                // the first replay. Do not merge a shot earlier in the build-up.
                .any(|e| e.kind == "goal" && (-3 * SEC..=18 * SEC).contains(&(t - e.t)))
            {
                out.push(Spot {
                    kind: "shot".into(),
                    t,
                    score,
                    scoreboard: false,
                });
            }
        }
        out.sort_by_key(|s| s.t);
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Trace {
        Trace {
            spivak: false,
            times: (0..80).map(|n| n * SEC).collect(),
            probabilities: vec![[0.; C]; 80],
            digits: vec![],
        }
    }
    #[test]
    fn scoreboard_can_time_a_clear_relative_goal_peak_in_dim_footage() {
        let mut s = sample();
        s.spivak = true;
        let digit = |x, value| Digit {
            x,
            y: 33,
            h: 20,
            value,
            loss: 0,
        };
        s.digits = (0..80)
            .map(|i| (i * SEC, vec![digit(80, 0), digit(140, (i >= 35) as u8)]))
            .collect();
        s.probabilities.fill([0.0001; C]);
        s.probabilities[23][GOAL] = 0.001;
        assert_eq!(s.events()[0].t, 23 * SEC);
        s.probabilities[23][GOAL] = 0.0001;
        assert_eq!(s.events()[0].t, 30 * SEC);
    }
    #[test]
    fn relative_shot_cutoff_needs_evidence_and_does_not_fill_a_quota() {
        let mut s = sample();
        s.spivak = true;
        s.times = (0..4000).map(|t| t * SEC / 2).collect();
        s.probabilities = vec![[0.; C]; 4000];
        s.probabilities[25][SHOT] = 0.12;
        assert!(s.events().is_empty());
        s.probabilities[500][SHOT] = 0.35;
        s.probabilities[1200][SHOT] = 0.06;
        assert_eq!(s.events().len(), 2);
        for i in 3000..3050 {
            s.probabilities[i][SHOT] = 0.4;
        }
        assert!(s.events().iter().all(|s| s.score >= 0.25));
    }
    #[test]
    fn score_delay_balances_nearby_shots_and_late_updates() {
        let mut s = sample();
        s.spivak = true;
        let digit = |x, value| Digit {
            x,
            y: 24,
            h: 18,
            value,
            loss: 0,
        };
        s.digits = (0..80)
            .map(|i| {
                (
                    i * SEC,
                    vec![digit(100, 0), digit(175, (i >= 26) as u8 + (i >= 68) as u8)],
                )
            })
            .collect();
        s.probabilities[9][SHOT] = 0.39;
        s.probabilities[21][SHOT] = 0.35;
        s.probabilities[49][SHOT] = 0.17;
        let e = s.events();
        let times: Vec<_> = e
            .iter()
            .filter(|e| e.scoreboard)
            .map(|e| e.t / SEC)
            .collect();
        assert_eq!(times, vec![21, 49]);
    }
    #[test]
    fn model_only_peak_suppression_distinguishes_earlier_shots_and_replays() {
        let mut s = sample();
        s.probabilities[3][SHOT] = 0.32;
        s.probabilities[4][SHOT] = 0.30;
        s.probabilities[9][SHOT] = 0.81;
        s.probabilities[11][GOAL] = 0.49;
        s.probabilities[21][SHOT] = 0.42;
        s.probabilities[61][SHOT] = 0.22;
        let got: Vec<_> = s
            .events()
            .into_iter()
            .map(|e| (e.kind, e.t / SEC))
            .collect();
        assert_eq!(
            got,
            vec![("shot".into(), 3), ("goal".into(), 11), ("shot".into(), 61)]
        );
    }
    #[test]
    fn match_without_evidence_returns_empty_even_when_long() {
        let s = sample();
        assert!(s.events().is_empty());
    }
    #[test]
    fn event_colors_ignore_coded_luma_padding() {
        let info = Info {
            w: 1920,
            h: 1080,
            ..Default::default()
        };
        let mut padded = vec![128; 1920 * 1088 * 3 / 2];
        padded[1920 * 1080..1920 * 1088].fill(16);
        let scale = Scale::new(&info);
        let rgb = scale.resize(&padded, 1920);
        assert!(
            rgb.iter().all(|&v| v == 130),
            "NV12 padding entered the chroma plane"
        );
    }
    #[test]
    #[ignore = "requires fixtures/match1.mp4"]
    fn first_broadcast_frame_uses_the_coded_uv_offset() -> Result<()> {
        let path = Path::new("fixtures/match1.mp4");

        let info = media::Video::new(path)?.info;
        let scale = Scale::new(&info);
        let stop = AtomicBool::new(false);
        let mut equal = None;
        let result = media::samples(path, &info, SEC, &stop, |_, buf, pitch| {
            let coded = buf.len() / (3 * pitch) * 2;
            eprintln!("visible={} coded={} pitch={}", info.h, coded, pitch);
            let h = info.h as usize;
            let mut packed = buf[..h * pitch].to_vec();
            packed.extend_from_slice(&buf[coded * pitch..(coded + h / 2) * pitch]);
            equal = Some(scale.resize(buf, pitch) == scale.resize(&packed, pitch));
            stop.store(true, Ordering::Relaxed);
            Ok(())
        });
        if !stop.load(Ordering::Relaxed) {
            result?;
        }
        assert_eq!(equal, Some(true));
        Ok(())
    }
    #[test]
    fn constant_neutral_nv12_is_neutral_after_resizing() {
        let scale = Scale::new(&Info {
            w: 16,
            h: 12,
            ..Default::default()
        });
        let result = scale.resize(&[128; 16 * 12 * 3 / 2], 16);
        assert_eq!(result.len(), PIXELS);
        assert!(result.iter().all(|&x| x == 130));
    }
}
