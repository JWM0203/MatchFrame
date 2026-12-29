use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
};

fn tool(name: &str) -> Command {
    if let Ok(executable) = std::env::current_exe() {
        if let Some(dir) = executable
            .parent()
            .filter(|dir| dir.ends_with("Contents/MacOS"))
        {
            return Command::new(dir.join(name));
        }
    }
    Command::new(name)
}

fn ffmpeg() -> Command {
    let mut command = tool("ffmpeg");
    command.args(["-nostdin", "-hide_banner", "-loglevel", "error"]);
    command
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn probe(path: &Path) -> Result<Info> {
    Ok(probe_display(path)?.0)
}

fn probe_display(path: &Path) -> Result<(Info, bool)> {
    let output = tool("ffprobe")
        .args([
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
            "-i",
        ])
        .arg(path)
        .output()
        .context("无法启动 ffprobe，请检查应用包是否完整，或检查开发环境的 PATH")?;
    ensure!(
        output.status.success(),
        "无法读取录像：{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let streams = data["streams"].as_array().context("缺少媒体流")?;
    let video = streams
        .iter()
        .find(|stream| stream["codec_type"] == "video")
        .context("缺少视频轨")?;
    let duration: f64 = video["duration"]
        .as_str()
        .or_else(|| data["format"]["duration"].as_str())
        .context("缺少时长")?
        .parse()?;
    let mut width = video["width"].as_u64().unwrap_or_default();
    let mut height = video["height"].as_u64().unwrap_or_default();
    if video["side_data_list"].as_array().is_some_and(|list| {
        list.iter()
            .any(|item| item["rotation"].as_i64().unwrap_or(0) % 180 != 0)
    }) {
        std::mem::swap(&mut width, &mut height);
    }
    ensure!(
        (2..=8192).contains(&width)
            && (2..=8192).contains(&height)
            && duration.is_finite()
            && duration > 0.,
        "录像尺寸或时长无效"
    );
    let (num, den) = ["avg_frame_rate", "r_frame_rate"]
        .into_iter()
        .find_map(|key| {
            let (num, den) = video[key].as_str()?.split_once('/')?;
            let pair = (num.parse::<u32>().ok()?, den.parse::<u32>().ok()?);
            (pair.1 > 0 && (1.0..=240.).contains(&(pair.0 as f64 / pair.1 as f64))).then_some(pair)
        })
        .unwrap_or((30, 1));
    // HD broadcasts without matrix metadata should use the same limited-range
    // BT.709 conversion for preview, detector input and tracker templates.
    // Keep FFmpeg's metadata-aware conversion for explicit alternate formats.
    let native = height >= 720
        && width % 2 == 0
        && height % 2 == 0
        && matches!(video["pix_fmt"].as_str(), Some("yuv420p" | "nv12"))
        && matches!(
            video["color_space"].as_str(),
            None | Some("unknown" | "bt709")
        )
        && matches!(video["color_range"].as_str(), None | Some("tv" | "unknown"));
    Ok((
        Info {
            w: width as u32,
            h: height as u32,
            dur: (duration * SEC as f64).round() as Tick,
            num,
            den,
            audio: streams.iter().any(|stream| stream["codec_type"] == "audio"),
            rot: 0,
        },
        native,
    ))
}

enum FrameMode {
    Display,
    Tracking,
    Sampled(Tick),
}

struct Frames {
    process: Process,
    times: ch::Receiver<Tick>,
    length: usize,
}
impl Frames {
    fn open(path: &Path, info: &Info, start: Tick, mode: FrameMode) -> Result<Self> {
        let nv12 = !matches!(mode, FrameMode::Display);
        let format = if nv12 { "nv12" } else { "rgba" };
        // Only whole-match analysis needs sparse frames. Keep the first real
        // PTS in each nonempty bucket before scaling or crossing the pipe.
        // Work in the same integer ticks as Rust, not a rounded fps clock.
        let select = match mode {
            FrameMode::Sampled(step) => format!(
                "settb=1/{SEC},select='gte(pts,0)*(isnan(prev_selected_pts)+gt(floor(pts/{step}),floor(prev_selected_pts/{step})))',"
            ),
            _ => String::new(),
        };
        let mut process = Process(
            ffmpeg()
                .args([
                    "-loglevel",
                    "info",
                    "-nostats",
                    "-copyts",
                    "-start_at_zero",
                    "-ss",
                    &seconds(start).to_string(),
                    "-i",
                ])
                .arg(path)
                .args([
                    "-map",
                    "0:v:0",
                    "-vf",
                    &format!(
                        "{select}scale={}:{},format={format},settb=1/{SEC},showinfo=checksum=0",
                        info.w, info.h
                    ),
                    "-fps_mode",
                    "passthrough",
                    "-threads",
                    "1",
                    "-f",
                    "rawvideo",
                    "pipe:1",
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?,
        );
        let stderr = process.0.stderr.take().unwrap();
        let (sender, times) = ch::unbounded();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if !line.contains("Parsed_showinfo") {
                    continue;
                }
                if let Some(time) = line
                    .split_once(" pts:")
                    .and_then(|(_, rest)| rest.split_whitespace().next()?.parse::<Tick>().ok())
                {
                    if sender.send(time).is_err() {
                        break;
                    }
                }
            }
        });
        let length = info.w as usize * info.h as usize * if nv12 { 3 } else { 8 } / 2;
        Ok(Self {
            process,
            times,
            length,
        })
    }
    fn read(&mut self) -> Result<Option<(Tick, Vec<u8>)>> {
        let mut pixels = vec![0; self.length];
        let output = self.process.0.stdout.as_mut().unwrap();
        if output.read(&mut pixels[..1])? == 0 {
            ensure!(self.process.0.wait()?.success(), "录像解码失败");
            return Ok(None);
        }
        output.read_exact(&mut pixels[1..])?;
        let time = self
            .times
            .recv_timeout(std::time::Duration::from_secs(3))
            .context("无法读取视频时间戳")?;
        Ok(Some((time, pixels)))
    }
}

pub struct Video {
    pub info: Info,
    path: PathBuf,
    native: bool,
    frames: Option<Frames>,
    next: Option<(Tick, Vec<u8>)>,
    last: Option<Frame>,
}
impl Video {
    pub fn new(path: &Path) -> Result<Self> {
        let (info, native) = probe_display(path)?;
        Ok(Self {
            info,
            native,
            path: path.into(),
            frames: None,
            next: None,
            last: None,
        })
    }
    pub fn at(&mut self, time: Tick) -> Result<Frame> {
        self.at_cancel(time, || false)
    }
    pub(super) fn at_cancel(&mut self, time: Tick, stop: impl Fn() -> bool) -> Result<Frame> {
        let time = time.clamp(0, self.info.dur - 1);
        if let Some(frame) = &self.last {
            if (frame.t..frame.end()).contains(&time) {
                return Ok(frame.clone());
            }
        }
        if self
            .next
            .as_ref()
            .is_none_or(|(pts, _)| time < *pts || time - pts > SEC)
        {
            let mut start = (time - (self.info.dt() * 3).max(SEC / 8)).max(0);
            loop {
                let mode = if self.native {
                    FrameMode::Tracking
                } else {
                    FrameMode::Display
                };
                let mut frames = Frames::open(&self.path, &self.info, start, mode)?;
                self.next = frames.read()?;
                if start == 0 || self.next.as_ref().is_some_and(|(pts, _)| *pts <= time) {
                    self.frames = Some(frames);
                    break;
                }
                ensure!(!stop(), "已取消");
                start = (start - (time - start) * 2).max(0);
            }
        }
        loop {
            ensure!(!stop(), "已取消");
            let (pts, pixels) = self.next.take().context("没有可用视频帧")?;
            self.next = self.frames.as_mut().unwrap().read()?;
            let end = self.next.as_ref().map_or(self.info.dur, |frame| frame.0);
            if end <= time {
                continue;
            }
            let (w, h) = (self.info.w, self.info.h);
            let img = if self.native {
                let (y, uv) = pixels.split_at((w * h) as usize);
                let frame = Nv12 {
                    w,
                    h,
                    y,
                    uv,
                    pitch: w as usize,
                    hd: true,
                };
                image::RgbaImage::from_fn(w, h, |x, y| {
                    let [r, g, b] = frame.rgb(x as usize, y as usize);
                    image::Rgba([r, g, b, 255])
                })
            } else {
                image::RgbaImage::from_raw(w, h, pixels).context("视频帧不完整")?
            };
            let frame = Frame {
                t: pts,
                len: (end - pts).max(1),
                img: Arc::new(img),
            };
            self.last = Some(frame.clone());
            return Ok(frame);
        }
    }
}

pub(crate) fn samples(
    path: &Path,
    info: &Info,
    step: Tick,
    cancel: &AtomicBool,
    mut visit: impl FnMut(Tick, &[u8], usize) -> Result<()>,
) -> Result<()> {
    ensure!(
        info.w % 2 == 0 && info.h % 2 == 0 && step > 0,
        "分析需要偶数宽高"
    );
    let mut frames = Frames::open(path, info, 0, FrameMode::Sampled(step))?;
    let mut due = 0;
    while let Some((time, pixels)) = frames.read()? {
        ensure!(!cancel.load(Ordering::Relaxed), "分析已取消");
        if time >= due && time < info.dur {
            visit(time, &pixels, info.w as usize)?;
            due = (time / step + 1) * step;
        }
    }
    ensure!(due > 0 && due + 2 * SEC >= info.dur, "录像解码提前结束");
    Ok(())
}

pub(crate) fn track_nv12<T>(
    path: &Path,
    start: Tick,
    end: Tick,
    cancel: &AtomicBool,
    mut map: impl FnMut(Tick, Nv12<'_>) -> Result<T>,
    mut visit: impl FnMut(Tick, Tick, Tick, T) -> Result<bool>,
) -> Result<bool> {
    let info = probe(path)?;
    if info.w % 2 != 0 || info.h % 2 != 0 {
        return Ok(false);
    }
    let end = end.min(info.dur);
    let mut frames = Frames::open(path, &info, (start - SEC / 8).max(0), FrameMode::Tracking)?;
    let mut next = frames.read()?;
    let mut emitted = false;
    while let Some((time, pixels)) = next {
        ensure!(!cancel.load(Ordering::Relaxed), "已取消跟踪");
        if time >= end {
            break;
        }
        next = frames.read()?;
        if time < start {
            continue;
        }
        if !emitted && time != start {
            return Ok(false);
        }
        let until = next.as_ref().map_or(end, |frame| frame.0.min(end));
        let (luma, chroma) = pixels.split_at((info.w * info.h) as usize);
        let item = map(
            time,
            Nv12 {
                w: info.w,
                h: info.h,
                y: luma,
                uv: chroma,
                pitch: info.w as usize,
                hd: info.h >= 720,
            },
        )?;
        emitted = true;
        if !visit(time, until, end, item)? {
            break;
        }
    }
    Ok(emitted)
}

pub(super) struct Audio<'a> {
    path: &'a Path,
    process: Option<Process>,
    start: Tick,
    count: Tick,
}
impl<'a> Audio<'a> {
    pub(super) fn new(path: &'a Path) -> Self {
        Self {
            path,
            process: None,
            start: 0,
            count: 0,
        }
    }
    pub(super) fn seek(&mut self, time: Tick) -> Result<()> {
        self.process = Some(Process(
            ffmpeg()
                .args(["-ss", &seconds(time).to_string(), "-i"])
                .arg(self.path)
                .args([
                    "-map", "0:a:0", "-ac", "2", "-ar", "48000", "-f", "s16le", "pipe:1",
                ])
                .stdout(Stdio::piped())
                .spawn()?,
        ));
        self.start = time;
        self.count = 0;
        Ok(())
    }
    pub(super) fn sample(&mut self) -> Result<Option<(Tick, Vec<u8>)>> {
        let process = &mut self.process.as_mut().unwrap().0;
        let mut packet = Vec::with_capacity(4096);
        process
            .stdout
            .as_mut()
            .unwrap()
            .take(4096)
            .read_to_end(&mut packet)?;
        if packet.is_empty() {
            ensure!(process.wait()?.success(), "音频解码失败");
            return Ok(None);
        }
        let time = self.start + self.count * SEC / 48000;
        self.count += packet.len() as Tick / 4;
        Ok(Some((time, packet)))
    }
}
pub(super) fn bytes<T>(packet: &[u8], convert: impl FnOnce(&[u8]) -> T) -> Result<T> {
    Ok(convert(packet))
}

fn soundtrack(range: &std::ops::Range<Tick>, holds: &[(Tick, Tick)]) -> String {
    let mut graph = String::from("[1:a:0]aresample=48000:async=1:first_pts=0,apad,atrim=duration=");
    graph.push_str(&seconds(range.end - range.start).to_string());
    if holds.is_empty() {
        return format!("{graph}[sound]");
    }
    let count = holds.len() + 1;
    graph.push_str(&format!(",asplit={count}"));
    for index in 0..count {
        graph.push_str(&format!("[a{index}]"));
    }
    let mut begin = 0.;
    let mut inputs = String::new();
    for (index, &(pos, pause)) in holds
        .iter()
        .chain(std::iter::once(&(range.end, 0)))
        .enumerate()
    {
        let end = seconds(pos - range.start);
        graph.push_str(&format!(
            ";[a{index}]atrim=start={begin}:end={end},asetpts=PTS-STARTPTS[part{index}]"
        ));
        inputs.push_str(&format!("[part{index}]"));
        if pause > 0 {
            graph.push_str(&format!(
                ";anullsrc=r=48000:cl=stereo:d={}[gap{index}]",
                seconds(pause)
            ));
            inputs.push_str(&format!("[gap{index}]"));
        }
        begin = end;
    }
    format!("{graph};{inputs}concat=n={}:v=0:a=1[sound]", 2 * count - 1)
}

pub(super) fn write_clip(
    path: &Path,
    to: &Path,
    info: &Info,
    range: std::ops::Range<Tick>,
    abort: &AtomicBool,
    progress: impl Fn(f32),
    render: Render<'_>,
) -> Result<usize> {
    let mut video = Video::new(path)?;
    ensure!(video.info.size() == info.size(), "视频尺寸已变化");
    let mut command = ffmpeg();
    command.args([
        "-y",
        "-f",
        "rawvideo",
        "-pixel_format",
        "rgba",
        "-video_size",
        &format!("{}x{}", info.w, info.h),
        "-framerate",
        &format!("{}/{}", info.num, info.den),
        "-i",
        "pipe:0",
    ]);
    if info.audio {
        command
            .args([
                "-ss",
                &seconds(range.start).to_string(),
                "-t",
                &seconds(range.end - range.start).to_string(),
                "-i",
            ])
            .arg(path)
            .args([
                "-filter_complex",
                &soundtrack(&range, render.holds),
                "-map",
                "[sound]",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
            ]);
    }
    let mut encoder = Process(
        command
            .args([
                "-map",
                "0:v:0",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "18",
                "-pix_fmt",
                if info.w % 2 == 0 && info.h % 2 == 0 {
                    "yuv420p"
                } else {
                    "yuv444p"
                },
                "-movflags",
                "+faststart",
            ])
            .arg(to)
            .stdin(Stdio::piped())
            .spawn()?,
    );
    let mut input = encoder.0.stdin.take().unwrap();
    let mut cursor = range.start;
    let mut holds = render.holds.iter().peekable();
    let mut delay = 0;
    let mut written = 0;
    let mut count = 0;
    while cursor < range.end {
        ensure!(!abort.load(Ordering::Relaxed), "导出已取消");
        let frame = video.at(cursor)?;
        let mut pixels = frame.img.clone();
        if let Some(draw) = render.overlay {
            draw(frame.t, Arc::make_mut(&mut pixels))?;
        }
        let until = frame.end().min(range.end);
        ensure!(until > cursor, "时间戳异常");
        let mut pause = 0;
        while holds.peek().is_some_and(|hold| hold.0 < until) {
            pause += holds.next().unwrap().1;
        }
        delay += pause;
        let target = (seconds(until - range.start + delay) * info.num as f64 / info.den as f64)
            .round() as usize;
        let copies = target
            .saturating_sub(written)
            .max(usize::from(written == 0));
        for _ in 0..copies {
            ensure!(!abort.load(Ordering::Relaxed), "导出已取消");
            input.write_all(pixels.as_raw())?;
        }
        written += copies;
        count += 1 + copies.saturating_sub(1) * usize::from(pause > 0);
        cursor = until;
        progress((cursor - range.start) as f32 / (range.end - range.start) as f32);
    }
    drop(input);
    ensure!(
        encoder.0.wait()?.success(),
        "FFmpeg 导出失败，请检查编码器和磁盘空间"
    );
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires FFmpeg with libx264"]
    fn sampling_preserves_native_pts_pixels_and_empty_buckets() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("sparse.mp4");
        // One microsecond either side of a boundary, plus an entire missing
        // bucket. Neither resampling nor a minimum time since last frame works.
        let us = [
            0, 499999, 500000, 500001, 999999, 1550001, 1999999, 2000000, 2550001,
        ];
        let mut pts = us.last().unwrap().to_string();
        for (i, time) in us[..us.len() - 1].iter().enumerate().rev() {
            pts = format!("if(eq(N,{i}),{time},{pts})");
        }
        let status = ffmpeg()
            .args([
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=64x64:rate=25:duration=0.36",
            ])
            .args(["-vf", &format!("settb=1/1000000,setpts='{pts}'")])
            .args(["-enc_time_base", "1/1000000", "-fps_mode", "passthrough"])
            .args([
                "-video_track_timescale",
                "1000000",
                "-bf",
                "0",
                "-c:v",
                "libx264",
            ])
            .arg(&path)
            .status()?;
        assert!(status.success());

        let info = probe(&path)?;
        let mut all = Frames::open(&path, &info, 0, FrameMode::Tracking)?;
        let mut native = Vec::new();
        while let Some(frame) = all.read()? {
            native.push(frame);
        }
        assert_eq!(
            native.iter().map(|f| f.0).collect::<Vec<_>>(),
            us.map(|t| t * 10)
        );
        let expected = [0, 2, 5, 7, 8].map(|i| native[i].clone());
        // Check the pipe itself: filtering only in Rust passes the callback
        // check but still copies every full-resolution frame.
        let mut pipe = Frames::open(&path, &info, 0, FrameMode::Sampled(SEC / 2))?;
        for frame in &expected {
            assert_eq!(pipe.read()?.as_ref(), Some(frame));
        }
        assert!(pipe.read()?.is_none());
        let mut actual = Vec::new();
        samples(
            &path,
            &info,
            SEC / 2,
            &AtomicBool::new(false),
            |time, bytes, pitch| {
                assert_eq!(pitch, 64);
                actual.push((time, bytes.to_vec()));
                Ok(())
            },
        )?;
        assert_eq!(actual, expected);
        Ok(())
    }
}
