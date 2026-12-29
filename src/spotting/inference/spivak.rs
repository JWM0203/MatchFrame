//! Independent Yahoo Spivak ResNet path. The two temporal heads consume
//! 112-second windows; displacement votes move confidence to the action frame.
use super::*;
const BATCH: usize = 8;
const DIM: usize = 2048;
const LENGTH: usize = 224;
const BORDER: usize = 100;
const STRIDE: usize = LENGTH - 2 * BORDER;
const RGB_BATCH: usize = BATCH * H * H * 3;
// One 2048-float vector per half-second. Below this cap, keeping the vectors
// costs less than keeping both model sessions live. A full match instead
// retains just one overlapping window plus one stride (under 2 MiB).
const MAX_CACHED_FRAMES: usize = 8192; // 64 MiB
const STREAM_MIN: Tick = MAX_CACHED_FRAMES as Tick * (SEC / 2);
pub(super) const EXTRACTOR: &str = "spivak-resnet152.uint8.onnx";
const EXTRACTOR_HASH: &str = "fa9d200a7a941f26aad390e88dfd6ae3c33a8d8c8116571533bdda70d67ce643";
const HEADS: &str = "spivak-heads.onnx";
const HEADS_HASH: &str = "3e905abe345c654b5e465e6107c25f9632767b231076e8d4f9a63c844dbe7080";
fn load(dir: &Path, name: &str, hash: &str) -> Result<ort::session::Session> {
    let weights = std::fs::read(dir.join(name)).context("缺少比赛分析模型")?;
    ensure!(
        format!("{:x}", Sha256::digest(&weights)) == hash,
        "比赛分析模型校验失败"
    );
    // Leave room for video decoding on larger machines. Limit the worker pool
    // and keep it asleep between batches on smaller machines too.
    let available = std::thread::available_parallelism().map_or(4, usize::from);
    let threads = available.saturating_sub(2).clamp(6, 16).min(available);
    // ORT's default CPU arena retains both networks' peak scratch allocations
    // during a streamed scan. The CPU provider without an arena releases them.
    Ok(ort::session::Session::builder()?
        .with_execution_providers([
            ort::execution_providers::CPUExecutionProvider::default().build()
        ])?
        .with_intra_threads(threads)?
        .with_inter_threads(1)?
        .with_config_entry("session.intra_op.allow_spinning", "0")?
        .commit_from_memory(&weights)?)
}
fn center(info: &Info) -> Scale {
    let side = info.w.min(info.h) as usize;
    let mut scale = Scale::new(info);
    let slice = |n: usize| {
        (0..H)
            .map(|i| {
                std::array::from_fn(|j| (n - side) / 2 + ((i * 8 + j * 2 + 1) * side) / (8 * H))
            })
            .collect()
    };
    scale.rows = slice(info.h as usize);
    scale.columns = slice(info.w as usize);
    scale
}
fn extract(m: &ort::session::Session, batch: Vec<u8>, features: &mut Vec<f32>) -> Result<()> {
    let count = batch.len() / (H * H * 3);
    let mut bytes = batch;
    bytes.resize(RGB_BATCH, 0);
    let input = ndarray::Array4::from_shape_vec((BATCH, H, H, 3), bytes)?;
    let out = m.run(ort::inputs!["rgb"=>input]?)?;
    let z = out
        .get("features")
        .context("缺少图像特征")?
        .try_extract_tensor::<f32>()?;
    ensure!(z.shape() == [BATCH, DIM], "图像特征形状不符");
    features.extend(z.iter().take(count * DIM).copied());
    Ok(())
}
fn windows(n: usize, first: usize) -> impl Iterator<Item = (usize, usize, usize)> {
    let last = n.saturating_sub(LENGTH);
    (first..last)
        .step_by(STRIDE)
        .chain(std::iter::once(last))
        .map(move |s| {
            let a = if s == 0 { 0 } else { BORDER };
            let b = if s == last {
                (n - s).min(LENGTH)
            } else {
                LENGTH - BORDER
            };
            (s, a, b)
        })
}
fn ready_window(first: usize, buffered: usize) -> Option<(usize, usize, usize)> {
    (buffered >= LENGTH + STRIDE).then_some((
        first,
        if first == 0 { 0 } else { BORDER },
        LENGTH - BORDER,
    ))
}

type Votes = Vec<[(usize, f32); 3]>;
fn vote(
    heads: &ort::session::Session,
    features: &[f32],
    (s, a, b): (usize, usize, usize),
    votes: &mut Votes,
) -> Result<()> {
    votes.resize(s + b, [(0, 0.); 3]);
    let x = ndarray::Array2::from_shape_vec((LENGTH, DIM), features[..LENGTH * DIM].to_vec())?;
    let out = heads.run(ort::inputs!["features"=>x]?)?;
    let conf = out
        .get("confidence")
        .context("缺少事件输出")?
        .try_extract_tensor::<f32>()?;
    let delta = out
        .get("delta")
        .context("缺少时间偏移")?
        .try_extract_tensor::<f32>()?;
    ensure!(
        conf.shape() == [LENGTH, 17] && delta.shape() == [LENGTH, 17],
        "事件输出形状不符"
    );
    for i in a..b {
        for (k, j) in [2, 5, 6].iter().copied().enumerate() {
            let c = conf[[i, j]];
            let d = delta[[i, j]];
            ensure!(c.is_finite() && d.is_finite(), "模型分数无效");
            let pos = (s + i).saturating_add_signed(d.round_ties_even() as isize);
            votes[s + i][k] = (pos, c);
        }
    }
    Ok(())
}
pub(super) fn run(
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
    let dll = models.join(crate::vision::RUNTIME);
    ensure!(dll.is_file(), "缺少推理组件");
    ort::init_from(dll.to_string_lossy())
        .with_name("MatchFrame")
        .commit()?;
    // Keep both sessions only for long recordings. Short clips are cheaper when
    // the extractor is dropped before loading the temporal heads.
    let heads = (info.dur >= STREAM_MIN)
        .then(|| load(models, HEADS, HEADS_HASH))
        .transpose()?;
    let mut votes = Votes::new();
    let mut first = 0;
    let backbone = load(models, EXTRACTOR, EXTRACTOR_HASH)?;
    let mut trace = Trace {
        times: vec![],
        probabilities: vec![],
        digits: vec![],
        spivak: true,
    };
    let capacity = if heads.is_some() {
        LENGTH + STRIDE
    } else {
        // The decoder samples at most once per half second.
        (1 + (info.dur - 1) / (SEC / 2)) as usize
    };
    let mut features = Vec::with_capacity(capacity.max(LENGTH) * DIM);
    std::thread::scope(|scope| -> Result<()> {
        let (tx, rx) = crossbeam_channel::bounded::<Image>(16);
        let decoder = scope.spawn(move || {
            let scale = center(info);
            let mut ocr = scoreboard::Reader::new();
            let mut index = 0;
            media::samples(path, info, SEC / 2, cancel, |t, buf, pitch| {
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
        let mut batch = Vec::with_capacity(RGB_BATCH);
        for im in rx {
            check()?;
            trace.times.push(im.t);
            if !im.digits.is_empty() {
                trace.digits.push((im.t, im.digits));
            }
            batch.extend(im.rgb);
            if batch.len() == RGB_BATCH {
                extract(
                    &backbone,
                    std::mem::replace(&mut batch, Vec::with_capacity(RGB_BATCH)),
                    &mut features,
                )?;
                // Only release a stride after retaining enough context for an
                // end-anchored window, even if EOF arrives in the very next batch.
                if let Some(heads) = heads.as_ref() {
                    if let Some(window) = ready_window(first, features.len() / DIM) {
                        vote(heads, &features, window, &mut votes)?;
                        features.drain(..STRIDE * DIM);
                        first += STRIDE;
                    }
                }
                progress(0.94 * (im.t as f32 / info.dur as f32));
            }
        }
        decoder
            .join()
            .map_err(|_| anyhow::anyhow!("视频解码任务中断"))??;
        if !batch.is_empty() {
            extract(&backbone, batch, &mut features)?;
        }
        Ok(())
    })?;
    drop(backbone);
    let n = trace.times.len();
    ensure!(
        n > 0 && first <= n && features.len() == (n - first) * DIM,
        "解码结果或特征数量不符"
    );
    check()?;
    let heads = match heads {
        Some(h) => h,
        None => load(models, HEADS, HEADS_HASH)?,
    };
    if n < LENGTH {
        features.resize(LENGTH * DIM, 0.);
    }
    // The final anchor can replace earlier border votes. Clamp displacement
    // only after the true recording length is known.
    for (s, a, b) in windows(n, first) {
        check()?;
        vote(
            &heads,
            &features[(s - first) * DIM..],
            (s, a, b),
            &mut votes,
        )?;
        progress(0.94 + 0.06 * ((s + b) as f32 / n as f32));
    }
    trace.probabilities.resize(n, [0.; C]);
    for row in votes {
        for ((pos, score), kind) in row.into_iter().zip([GOAL, SHOT, SHOT]) {
            let v = &mut trace.probabilities[pos.min(n - 1)][kind];
            *v = (*v).max(score);
        }
    }
    check()?;
    Ok(trace)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streaming_matches_all_windows_including_partial_batches_and_final_overlap() {
        for n in (1..=512).chain([8191, 8192, 8193, 10800, 13770]) {
            let mut first = 0;
            let mut emitted = vec![];
            for decoded in (BATCH..=n).step_by(BATCH) {
                if let Some(window) = ready_window(first, decoded - first) {
                    emitted.push(window);
                    first += STRIDE;
                }
                assert!(decoded - first < LENGTH + STRIDE);
            }
            emitted.extend(windows(n, first));
            assert_eq!(emitted, windows(n, 0).collect::<Vec<_>>());
        }
    }
    #[test]
    fn final_window_covers_all_frames() {
        for n in [1, 223, 224, 225, 231, 248, 249, 10800] {
            let mut seen = vec![false; n];
            for (s, a, b) in windows(n, 0) {
                assert!(a < b && b <= LENGTH);
                seen[s + a..s + b].fill(true);
            }
            assert!(seen.into_iter().all(|x| x));
        }
    }
}
