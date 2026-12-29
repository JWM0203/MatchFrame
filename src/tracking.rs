//! Local tracking. Return only frames with a measured match for each
//! selection, preserving their order. No identity inference or gap filling.
use crate::{
    geo::P,
    media::{track_nv12, Nv12, Tick, Video},
    vision::Candidate,
};
use anyhow::{ensure, Result};
use image::RgbaImage;
use std::{
    ops::ControlFlow,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

// The grid spans the head and torso, including a narrow border for contrast.
// Excluding the lower legs avoids locking on to the alternating running stride.
const NX: usize = 13;
const NY: usize = 15;
const N: usize = NX * NY;
type Pixel = [f32; 3];

trait Surface {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn color(&self, x: usize, y: usize) -> [u8; 3];
}
impl Surface for RgbaImage {
    fn width(&self) -> u32 {
        self.width()
    }
    fn height(&self) -> u32 {
        self.height()
    }
    #[inline]
    fn color(&self, x: usize, y: usize) -> [u8; 3] {
        let [r, g, b, _] = self.get_pixel(x as u32, y as u32).0;
        [r, g, b]
    }
}
impl Surface for Nv12<'_> {
    fn width(&self) -> u32 {
        self.w
    }
    fn height(&self) -> u32 {
        self.h
    }
    #[inline]
    fn color(&self, x: usize, y: usize) -> [u8; 3] {
        self.rgb(x, y)
    }
}

// The search revisits most pixels many times. Cache one bounded window in
// source coordinates and reuse it for all players, avoiding any resampling.
#[derive(Default)]
struct Tile {
    w: u32,
    h: u32,
    x: usize,
    y: usize,
    pitch: usize,
    data: Vec<[u8; 3]>,
}

impl Surface for Tile {
    fn width(&self) -> u32 {
        self.w
    }
    fn height(&self) -> u32 {
        self.h
    }
    #[inline]
    fn color(&self, x: usize, y: usize) -> [u8; 3] {
        self.data[(y - self.y) * self.pitch + (x - self.x)]
    }
}

impl Tile {
    fn advance(&mut self, img: &impl Surface, track: &mut Track) -> bool {
        let (px, py, radius, step) = track.search();
        // Include re-centring by 40% of the refined height and rounding.
        let extent = (0.55 + 0.40) * 1.04 * track.pose.h + (radius + step + 3) as f32;
        if extent > 128. {
            return track.advance(img);
        }
        self.w = img.width();
        self.h = img.height();
        self.x = (px - extent) as usize;
        self.y = (py - extent) as usize;
        let right = ((px + extent) as usize).min(self.w as usize);
        let bottom = ((py + extent) as usize).min(self.h as usize);
        self.pitch = right.saturating_sub(self.x);
        self.data.clear();
        self.data
            .reserve(self.pitch * bottom.saturating_sub(self.y));
        for y in self.y..bottom {
            for x in self.x..right {
                self.data.push(img.color(x, y));
            }
        }
        track.advance(self)
    }
}

#[derive(Clone, Copy)]
struct Pose {
    x: f32,
    y: f32,
    h: f32,
}

impl Pose {
    fn foot(self, image: &impl Surface) -> P {
        [
            self.x / image.width() as f32,
            (self.y + 0.5 * self.h) / image.height() as f32,
        ]
    }

    fn sample(self, image: &impl Surface, aspect: f32) -> Option<Patch> {
        let half = 0.5 * aspect * self.h;
        let top = self.y - self.h * 0.55;
        let w = image.width() as usize;
        if self.x - half < 0.
            || self.x + half >= w as f32
            || top < 0.
            || self.y + 0.5 * self.h > image.height() as f32
        {
            return None;
        }
        let xs: [usize; NX] =
            std::array::from_fn(|x| (self.x + half * (x as f32 / 6. - 1.)) as usize);
        let mut rgb = [[0.; 3]; N];
        let mut sum = [0.; 3];
        let mut energy = 0.;
        for (y, row) in rgb.chunks_exact_mut(NX).enumerate() {
            let offset = (top + y as f32 * 0.05 * self.h) as usize;
            for (x, pix) in row.iter_mut().enumerate() {
                let data = image.color(xs[x], offset);
                for k in 0..3 {
                    let v = data[k] as f32;
                    pix[k] = v;
                    sum[k] += v;
                    energy += v * v;
                }
            }
        }
        let mean = sum.map(|a| a / N as f32);
        let norm = (energy - dot(sum, mean)).max(0.).sqrt();
        // A flat patch (e.g. bare turf after a disappearance) isn't a match.
        if norm < 9. * (3. * N as f32).sqrt() {
            return None;
        }
        Some(Patch { rgb, mean, norm })
    }
}

fn dot(a: Pixel, b: Pixel) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[derive(Clone)]
struct Patch {
    rgb: [Pixel; N],
    mean: Pixel,
    norm: f32,
}

impl Patch {
    // A white shirt crossing a touchline can leave the tracker on the paint.
    // Reject a thin bright stripe extending through the head and torso with
    // little contrasting detail. Test only the winning unnormalised patch.
    fn pitch_line(&self) -> bool {
        let mut lit_rows = 0;
        let mut dark_rows = 0;
        let mut bright = 0;
        for row in self.rgb.chunks_exact(NX) {
            let intensity = |p: &Pixel| (p[0] + p[1] + p[2]) as i32 / 3;
            let mean = row.iter().map(intensity).sum::<i32>() / NX as i32;
            let width = row.iter().filter(|p| intensity(p) > mean + 28).count();
            bright += width;
            lit_rows += usize::from(width > 0);
            dark_rows += usize::from(row.iter().any(|p| intensity(p) < mean - 35));
        }
        lit_rows >= NY - 1 && bright <= 3 * NY && dark_rows <= NY / 3
    }

    fn normalize(&mut self) {
        for pixel in &mut self.rgb {
            for (v, m) in pixel.iter_mut().zip(self.mean) {
                *v = (*v - m) / self.norm;
            }
        }
    }
    // The reference is zero-mean and normalized, so the query's constant
    // component cancels. Keep some absolute colour information for kit changes.
    fn similarity(&self, reference: &Self) -> f32 {
        let corr = self
            .rgb
            .iter()
            .zip(&reference.rgb)
            .map(|(&a, &b)| dot(a, b))
            .sum::<f32>()
            / self.norm;
        let delta = self
            .mean
            .iter()
            .zip(reference.mean)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>();
        corr - delta / 750.
    }
}

// A colored shirt can cross a neutral opponent with a very similar
// silhouette. Lock only when the central torso has a clear red/blue bias.
// Green turf is never a cue. Neutral and green kits retain texture matching.
#[derive(Clone, Copy)]
struct Kit {
    hot: usize,
    cold: usize,
}
impl Kit {
    fn read(patch: &Patch) -> Option<Self> {
        [Self { hot: 0, cold: 2 }, Self { hot: 2, cold: 0 }]
            .into_iter()
            .find(|kit| kit.evidence(patch, 32., 7.) >= 10)
    }

    fn evidence(self, patch: &Patch, contrast: f32, turf: f32) -> usize {
        patch
            .rgb
            .chunks_exact(NX)
            .skip(5)
            .take(8)
            .flat_map(|row| &row[3..10])
            .filter(|p| p[self.hot] - p[self.cold] >= contrast && p[self.hot] - p[1] >= turf)
            .count()
    }

    fn matches(self, patch: &Patch) -> bool {
        self.evidence(patch, 21., 2.) >= 5
    }
}

struct Track {
    pose: Pose,
    height: f32,
    aspect: f32,
    velocity: P,
    kit: Option<Kit>,
    navy: bool,
    initial: Patch,
    recent: Patch,
}

impl Track {
    fn new(img: &impl Surface, c: Candidate) -> Result<Self> {
        let h = c.h * img.height() as f32;
        let w = c.w * img.width() as f32;
        ensure!(
            c.x.is_finite()
                && c.y.is_finite()
                && h >= 12.
                && h <= img.height() as f32
                && w >= 3.
                && w <= img.width() as f32,
            "请选取清晰完整的球员"
        );
        let pose = Pose {
            x: c.x * img.width() as f32,
            y: c.y * img.height() as f32,
            h,
        };
        let aspect = (w / h * 1.15).clamp(0.54, 0.95);
        let mut initial = pose
            .sample(img, aspect)
            .ok_or_else(|| anyhow::anyhow!("球员靠近边界或缺少可跟踪的特征"))?;
        let kit = Kit::read(&initial);
        // Weak blue evidence cannot safely rank individual candidate patches.
        // Keep it only to veto a patch drifting onto paint once the shirt leaves.
        let navy = kit.is_none() && Kit { hot: 2, cold: 0 }.evidence(&initial, 25., 5.) >= 10;
        initial.normalize();
        let recent = initial.clone();
        Ok(Self {
            pose,
            height: h,
            aspect,
            velocity: [0.; 2],
            kit,
            navy,
            initial,
            recent,
        })
    }

    fn search(&self) -> (f32, f32, i32, i32) {
        let p = self.pose;
        let px = p.x + self.velocity[0];
        let py = p.y + self.velocity[1];
        let radius = (p.h * 0.23).clamp(6., 44.) as i32;
        let step = (radius / 6).max(1);
        (px, py, radius, step)
    }

    fn supported(&self, img: &impl Surface) -> bool {
        if !self.navy {
            return true;
        }
        let r = 0.45;
        let p = self.pose;
        let mut n = 0;
        for j in -8..=6 {
            for i in -10..=10 {
                let x = (p.x + i as f32 * p.h * r / 10.).round() as usize;
                let y = (p.y + j as f32 * p.h / 16.).round() as usize;
                if x >= img.width() as usize || y >= img.height() as usize {
                    continue;
                }
                let [red, green, blue] = img.color(x, y).map(i32::from);
                if blue - red >= 21 && blue - green >= 2 {
                    n += 1;
                    if n >= 4 {
                        return true;
                    }
                }
            }
        }
        false
    }
    fn advance(&mut self, img: &impl Surface) -> bool {
        self.try_match(img, false)
    }

    fn try_match(&mut self, img: &impl Surface, retry: bool) -> bool {
        let p = self.pose;
        let (px, py, radius, step) = self.search();
        let mut best: Option<(Pose, Patch)> = None;
        let mut score = f32::NEG_INFINITY;
        // Find the local mode at the previous scale, then refine its pixel
        // position and scale. Velocity orders likely matches, never supplies one.
        for level in 0..2 {
            let local_retry = level == 1 && best.is_none();
            let (cx, cy, r, stride) = if level == 0 {
                (px.round(), py.round(), radius, step)
            } else if let Some((v, _)) = &best {
                (v.x, v.y, step, 1)
            } else {
                // A field stripe entering the patch can obscure the shirt at
                // the old scale. Check the two adjacent scales within one
                // coarse step of the prediction before declaring a loss.
                (px.round(), py.round(), step, 1)
            };
            let scales: &[f32] = if level == 0 { &[1.] } else { &[1., 0.96, 1.04] };
            for &scale in scales {
                let h = p.h * scale;
                if !(0.72..=1.32).contains(&(h / self.height)) {
                    continue;
                }
                for dy in (-r..=r).step_by(stride as usize) {
                    for dx in (-r..=r).step_by(stride as usize) {
                        // The coarse winner already has a score at this scale.
                        if level == 1 && scale == 1. && dx == 0 && dy == 0 {
                            continue;
                        }
                        let next = Pose {
                            x: cx + dx as f32,
                            y: cy + dy as f32,
                            h,
                        };
                        let Some(query) = next.sample(img, self.aspect) else {
                            continue;
                        };
                        if query.norm < self.initial.norm * 0.32 {
                            continue;
                        }
                        let recent = query.similarity(&self.recent);
                        if recent < 0.48 {
                            continue;
                        }
                        // A turn may hide the shirt number. Require a good
                        // consecutive match and veto strongly conflicting kits.
                        let anchor = query.similarity(&self.initial);
                        if anchor < -0.12 {
                            continue;
                        }
                        // With no coarse winner, demand a textured, non-line
                        // patch that also resembles the original shirt.
                        if local_retry
                            && (anchor < 0.35
                                || query.norm < self.initial.norm * 0.75
                                || query.pitch_line())
                        {
                            continue;
                        }
                        let shift = ((next.x - px).powi(2) + (next.y - py).powi(2))
                            / (radius * radius) as f32;
                        let quality = 0.78 * recent + 0.22 * anchor
                            - 0.11 * shift
                            - 0.45 * (scale - 1.).abs();
                        if quality > score && self.kit.is_none_or(|kit| kit.matches(&query)) {
                            best = Some((next, query));
                            score = quality;
                        }
                    }
                }
            }
        }
        let Some((mut next, mut patch)) = best else {
            return false;
        };
        if score < 0.45 {
            return false;
        }
        if patch.pitch_line() {
            // A pitch marking passing behind a white jersey can capture the
            // upper edge of a patch. Re-centre only on a nearby, strong match
            // to the original shirt, never on unverified paint.
            let Some((pose, shirt)) = self.recenter(img, next) else {
                return false;
            };
            next = pose;
            patch = shirt;
        }
        if retry
            && (patch.similarity(&self.initial) < 0.70 || patch.similarity(&self.recent) < 0.75)
        {
            return false;
        }
        self.velocity = [
            0.4 * self.velocity[0] + 0.6 * (next.x - p.x),
            0.4 * self.velocity[1] + 0.6 * (next.y - p.y),
        ];
        patch.normalize();
        self.recent = patch;
        self.pose = next;
        true
    }

    fn recenter(&self, img: &impl Surface, pose: Pose) -> Option<(Pose, Patch)> {
        let mut best = None;
        let mut score = 0.45;
        for dy in -8..=8 {
            for dx in -4..=4 {
                let next = Pose {
                    x: (pose.x + dx as f32 * pose.h * 0.05).round(),
                    y: (pose.y + dy as f32 * pose.h * 0.05).round(),
                    h: pose.h,
                };
                let Some(query) = next.sample(img, self.aspect) else {
                    continue;
                };
                if query.norm < self.initial.norm * 0.75 || query.pitch_line() {
                    continue;
                }
                let similarity = query.similarity(&self.initial);
                if similarity > score && self.kit.is_none_or(|kit| kit.matches(&query)) {
                    score = similarity;
                    best = Some((next, query));
                }
            }
        }
        best
    }
}

fn separated(tracks: &[Track]) -> bool {
    tracks.iter().enumerate().all(|(i, a)| {
        tracks[..i].iter().all(|b| {
            let h = (a.pose.h + b.pose.h) * 0.5;
            (a.pose.x - b.pose.x).abs() > 0.32 * h || (a.pose.y - b.pose.y).abs() > 0.58 * h
        })
    })
}

type Signature = [[u8; 3]; 32 * 18];

fn signature(img: &impl Surface) -> Signature {
    // A single pixel per cell aliases the moving crowd and advertising
    // boards into false cuts during pans. Average stratified samples without
    // retaining a frame or changing the cut or player-match thresholds.
    let xs: [usize; 128] = std::array::from_fn(|i| (2 * i + 1) * img.width() as usize / 256);
    let ys: [usize; 72] = std::array::from_fn(|i| (2 * i + 1) * img.height() as usize / 144);
    std::array::from_fn(|i| {
        let (x, y) = ((i % 32) * 4, (i / 32) * 4);
        let mut sum = [0u16; 3];
        for &row in &ys[y..y + 4] {
            for &col in &xs[x..x + 4] {
                let rgb = img.color(col, row);
                for k in 0..3 {
                    sum[k] += u16::from(rgb[k]);
                }
            }
        }
        sum.map(|s| ((s + 8) / 16) as u8)
    })
}

fn cut(a: &Signature, b: &Signature) -> bool {
    // Wide-to-wide cuts can retain a large area of similar grass. Check the
    // distribution of colours as well as the number of large pixel changes.
    // A brisk pan reorders the crowd but usually preserves this distribution.
    let mut changed = 0;
    let mut strong = 0;
    for (u, v) in a.iter().zip(b) {
        let delta = (0..3).map(|k| u[k].abs_diff(v[k]) as u32).sum::<u32>();
        changed += usize::from(delta > 90);
        strong += usize::from(delta > 135);
    }
    if changed <= a.len() / 5 {
        return false;
    }
    let mut histogram = [0i16; 512];
    let bin = |[r, g, b]: [u8; 3]| {
        ((r as usize >> 5) << 6) | ((g as usize >> 5) << 3) | (b as usize >> 5)
    };
    for (&u, &v) in a.iter().zip(b) {
        histogram[bin(u)] += 1;
        histogram[bin(v)] -= 1;
    }
    let shifted = histogram
        .iter()
        .map(|v| v.unsigned_abs() as usize)
        .sum::<usize>()
        / 2;
    strong > a.len() / 3 || shifted > a.len() / 7
}

/// Reason for a normal stop. Cancellation and media errors use the error path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    End,
    Cut,
    Lost,
    Manual,
}

type Observation = ControlFlow<StopReason, Vec<P>>;

#[derive(Default)]
struct Session {
    tracks: Vec<Track>,
    last: Option<Signature>,
    last_time: Tick,
    interval: Tick,
    tile: Tile,
}

impl Session {
    fn visit(
        &mut self,
        time: Tick,
        img: &impl Surface,
        players: &[Candidate],
    ) -> Result<Observation> {
        let current = signature(img);
        let points = if let Some(last) = &self.last {
            if cut(last, &current) {
                return Ok(ControlFlow::Break(StopReason::Cut));
            }
            let interval = time - self.last_time;
            ensure!(interval > 0, "视频帧时刻不连续");
            for track in &mut self.tracks {
                if self.interval > 0 && interval != self.interval {
                    let ratio = (interval as f32 / self.interval as f32).clamp(0.25, 4.);
                    let speed = track.velocity[0].hypot(track.velocity[1]);
                    let factor = ratio.min(0.6 * track.pose.h / speed.max(0.01));
                    track.velocity = track.velocity.map(|value| value * factor);
                }
                if !self.tile.advance(img, track) {
                    let speed = track.velocity[0].hypot(track.velocity[1]);
                    track.velocity = [0.; 2];
                    if speed < 0.08 * track.pose.h || !track.try_match(img, true) {
                        return Ok(ControlFlow::Break(StopReason::Lost));
                    }
                }
                if !track.supported(img) {
                    return Ok(ControlFlow::Break(StopReason::Lost));
                }
            }
            self.interval = interval;
            if !separated(&self.tracks) {
                return Ok(ControlFlow::Break(StopReason::Lost));
            }
            self.tracks
                .iter()
                .map(|track| track.pose.foot(img))
                .collect()
        } else {
            self.tracks = players
                .iter()
                .map(|&p| Track::new(img, p))
                .collect::<Result<_>>()?;
            ensure!(separated(&self.tracks), "请选择没有重叠的球员");
            players.iter().map(Candidate::foot).collect()
        };
        self.last = Some(current);
        self.last_time = time;
        Ok(ControlFlow::Continue(points))
    }
}

/// Track in [start, end), including the selected frame. Emit one validated
/// group in selection order at each native PTS; never retain past positions.
/// Returning false from the callback stops immediately with Manual. Cancelling
/// via the atomic flag returns an error, matching the fixed-length API.
pub fn follow_stream(
    path: &Path,
    start: Tick,
    end: Tick,
    players: impl AsRef<[Candidate]>,
    cancel: &AtomicBool,
    mut emit: impl FnMut(Tick, Vec<P>) -> bool,
) -> Result<StopReason> {
    run(
        path,
        start,
        end,
        players.as_ref(),
        cancel,
        |t, points, _| emit(t, points),
    )
}

/// Follows one to eight distinct players on [start, end), returning the verified
/// prefix on loss of evidence. Timestamps are native presentation ticks.
pub fn follow(
    path: &Path,
    start: Tick,
    end: Tick,
    players: impl AsRef<[Candidate]>,
    cancel: &AtomicBool,
    progress: impl Fn(f32),
) -> Result<Vec<(Tick, Vec<P>)>> {
    let mut out = Vec::new();
    run(
        path,
        start,
        end,
        players.as_ref(),
        cancel,
        |t, points, fraction| {
            out.push((t, points));
            progress(fraction);
            true
        },
    )?;
    Ok(out)
}

fn run(
    path: &Path,
    start: Tick,
    end: Tick,
    players: &[Candidate],
    cancel: &AtomicBool,
    mut emit: impl FnMut(Tick, Vec<P>, f32) -> bool,
) -> Result<StopReason> {
    ensure!(!cancel.load(Ordering::Relaxed), "已取消跟踪");
    ensure!((1..=8).contains(&players.len()), "请选择一至八名球员");
    ensure!(start >= 0 && start < end, "跟踪时段无效");
    let mut session = Session::default();
    let mut reason = StopReason::End;
    let mut consume = |t: Tick, until: Tick, end: Tick, item: Observation| -> Result<bool> {
        ensure!(!cancel.load(Ordering::Relaxed), "已取消跟踪");
        reason = match item {
            ControlFlow::Break(stop) => stop,
            ControlFlow::Continue(points) => {
                let fraction = (until - start) as f32 / (end - start) as f32;
                if emit(t, points, fraction) {
                    ensure!(!cancel.load(Ordering::Relaxed), "已取消跟踪");
                    return Ok(true);
                }
                StopReason::Manual
            }
        };
        Ok(false)
    };
    if !track_nv12(
        path,
        start,
        end,
        cancel,
        |time, frame| session.visit(time, &frame, players),
        &mut consume,
    )? {
        let mut video = Video::new(path)?;
        let end = end.min(video.info.dur);
        ensure!(start < end, "跟踪时段无效");
        let mut t = start;
        while t < end {
            ensure!(!cancel.load(Ordering::Relaxed), "已取消跟踪");
            let frame = video.at(t)?;
            ensure!(frame.t == t, "请从实际视频帧开始跟踪");
            let until = frame.end().min(end);
            if !consume(
                t,
                until,
                end,
                session.visit(t, frame.img.as_ref(), players)?,
            )? {
                break;
            }
            t = until;
        }
    }
    Ok(reason)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::SEC;
    use image::Rgba;

    #[test]
    fn camera_pan_past_a_busy_stand_is_not_a_cut() {
        // Alternating dark/light shirts in the crowd move a few pixels
        // across the frame. The touchline stays in view throughout.
        let wide = |shift: u32| {
            RgbaImage::from_fn(640, 360, |x, y| {
                let x = x + shift;
                if y < 140 {
                    let c = if (x / 4 + y / 7).is_multiple_of(2) {
                        35
                    } else {
                        235
                    };
                    Rgba([c, c, c, 255])
                } else if (x / 9 + 180..x / 9 + 184).contains(&y) {
                    Rgba([240, 235, 238, 255])
                } else {
                    Rgba([60, 135, 45, 255])
                }
            })
        };
        let first = signature(&wide(0));
        assert!(!cut(&first, &signature(&wide(4))));
        // A new camera showing just the pitch really is a cut.
        let other = RgbaImage::from_pixel(640, 360, Rgba([60, 135, 45, 255]));
        assert!(cut(&first, &signature(&other)));
    }

    #[test]
    #[ignore = "requires fixtures/match1.mp4"]
    fn macos_medium_triangle_survives_midfield_crossing() -> Result<()> {
        let path = Path::new("fixtures/match1.mp4");
        // Live Apple Silicon Medium detections differ sub-pixel amounts
        // from the Windows reference, enough to alter the sample grid.
        let picks = [
            [0.6306492, 0.6475438, 0.020828778, 0.06611568, 0.85773456],
            [0.4085502, 0.7278889, 0.021633808, 0.063290656, 0.7898518],
            [0.34871605, 0.5349668, 0.011124327, 0.047397923, 0.82239217],
        ]
        .map(|[x, y, w, h, score]| Candidate { x, y, w, h, score });
        let frames = follow(path, 6 * SEC, 11 * SEC, picks, &false.into(), |_| {})?;
        assert_eq!(frames.len(), 125);
        for (&[x, y], [u, v]) in
            frames[124]
                .1
                .iter()
                .zip([[533., 302.], [492., 298.], [369., 304.]])
        {
            assert!((x * 768. - u).hypot(y * 432. - v) < 9.);
        }
        Ok(())
    }

    fn candidate(x: i32, y: i32) -> Candidate {
        Candidate {
            x: x as f32 / 320.,
            y: y as f32 / 180.,
            w: 16. / 320.,
            h: 40. / 180.,
            score: 1.,
        }
    }

    fn scene(x: i32, y: i32) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(320, 180, Rgba([60, 130, 45, 255]));
        for yy in -20..18 {
            let (width, color) = if yy < -14 {
                (3, [220, 150, 80, 255])
            } else if yy < 0 {
                (8, [220, 20, 30, 255])
            } else {
                (5, [50, 50, 50, 255])
            };
            for xx in -width..width {
                img.put_pixel((x + xx) as u32, (y + yy) as u32, Rgba(color));
            }
        }
        img
    }

    #[test]
    #[ignore = "requires original match footage and corresponding box data"]
    fn stream_emits_native_prefix_and_distinguishes_manual_stop() -> Result<()> {
        let path = Path::new("fixtures/match1.mp4");
        let json = Path::new("validation/model-comparison/medium-1-1-6.json");

        let all: Vec<Candidate> = serde_json::from_slice(&std::fs::read(json)?)?;
        let picks = [all[0], all[7], all[6]];
        let start = 6 * SEC;
        let end = start + 11 * SEC / 25 + 1;
        let cancel = AtomicBool::new(false);
        let expected = follow(path, start, end, picks, &cancel, |_| {})?;
        assert_eq!(expected.len(), 12);
        for (limit, wanted) in [
            (1, StopReason::Manual),
            (6, StopReason::Manual),
            (100, StopReason::End),
        ] {
            let mut calls = 0;
            let reason = follow_stream(path, start, end, picks, &cancel, |t, feet| {
                assert_eq!((t, feet), expected[calls]);
                calls += 1;
                calls < limit
            })?;
            assert_eq!(reason, wanted);
            assert_eq!(calls, limit.min(expected.len()));
        }
        let mut calls = 0;
        let abort = follow_stream(path, start, end, picks, &cancel, |_, _| {
            calls += 1;
            cancel.store(true, Ordering::Relaxed);
            true
        });
        assert_eq!(calls, 1);
        assert!(abort.unwrap_err().to_string().contains("取消"));
        Ok(())
    }

    #[test]
    fn stream_stops_before_cut_or_target_loss() -> Result<()> {
        let turf = RgbaImage::from_pixel(320, 180, Rgba([60, 130, 45, 255]));
        let mut other_angle = turf.clone();
        // The new angle exposes a stand across a quarter of the shot and
        // changes the rest of the turf only slightly.
        for (x, y, pixel) in other_angle.enumerate_pixels_mut() {
            *pixel = if y < 45 {
                Rgba([140, 110, (x % 64 + 58) as u8, 255])
            } else {
                Rgba([65, 135, 50, 255])
            };
        }
        let picks = [candidate(80, 100)];
        for (frame, expected) in [(&turf, StopReason::Lost), (&other_angle, StopReason::Cut)] {
            let mut session = Session::default();
            for (index, center) in [80, 88, 96].into_iter().enumerate() {
                assert!(session
                    .visit(index as Tick, &scene(center, 100), &picks)?
                    .is_continue());
            }
            assert_eq!(
                session.visit(3, frame, &picks)?.break_value(),
                Some(expected)
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires original match footage and corresponding box data"]
    fn circle_selection_4800_recovers_after_midfield_crossing() -> Result<()> {
        let path = Path::new("fixtures/match1.mp4");
        let json = Path::new("validation/perf-0.3.0/tracking/medium-circle-4800.json");

        // Exact Medium boxes from the three manual rings in the native UI
        // acceptance case. Freeze these so the tracker test needs no ONNX.
        let picks: [Candidate; 3] = serde_json::from_slice(&std::fs::read(json)?)?;
        let start = 48 * SEC / 10;
        let points = follow(path, start, start + 5 * SEC, picks, &false.into(), |_| {})?;
        assert_eq!(points.len(), 125);
        for (i, (t, feet)) in points.iter().enumerate() {
            assert_eq!(*t, start + i as Tick * SEC / 25);
            assert_eq!(feet.len(), 3);
        }
        // The third shirt passes beneath the centre circle. A narrow patch
        // there is not enough evidence to stop, nor to follow the arc.
        for (i, [x, y]) in [
            (92, [1263., 569.]),
            (99, [1266., 574.]),
            (124, [1317., 604.]),
        ] {
            let [u, v] = points[i].1[2];
            assert!(
                (u * 1920. - x).hypot(v * 1080. - y) < 11.,
                "frame {i}: {u} {v}"
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires original match footage and corresponding box data"]
    fn observed_midfield_crossing_stops_before_tracking_the_paint() -> Result<()> {
        let path = Path::new("fixtures/match1.mp4");
        let json = Path::new("validation/model-comparison/medium-1-1-6.json");

        let all: Vec<Candidate> = serde_json::from_slice(&std::fs::read(json)?)?;
        let picks = [all[0], all[7], all[6]];
        let mut count = 0;
        let reason = follow_stream(path, 6 * SEC, 25 * SEC, picks, &false.into(), |t, p| {
            assert_eq!(t, 6 * SEC + count * SEC / 25);
            assert_eq!(p.len(), 3);
            count += 1;
            true
        })?;
        assert_eq!(reason, StopReason::Lost);
        // At ~20 s the white kit overlaps the midfield stripe. Before the
        // guard two tracks drifted along that stripe until video time 27.68.
        assert!((250..=375).contains(&count), "{count} frames");
        Ok(())
    }

    #[test]
    fn narrow_painted_line_is_not_a_white_shirt() {
        let mut image = RgbaImage::from_pixel(320, 180, Rgba([80, 135, 65, 255]));
        let pose = Pose {
            x: 80.,
            y: 100.,
            h: 40.,
        };
        for y in 0..180 {
            for x in 79..82 {
                image.put_pixel(x, y, Rgba([210, 218, 203, 255]));
            }
        }
        assert!(pose.sample(&image, 0.6).unwrap().pitch_line());
        for y in 85..102 {
            for x in 74..87 {
                image.put_pixel(x, y, Rgba([235, 235, 235, 255]));
            }
        }
        assert!(!pose.sample(&image, 0.6).unwrap().pitch_line());
    }

    #[test]
    fn abrupt_reversal_keeps_the_measured_shirt() -> Result<()> {
        let picks = [candidate(80, 100)];
        let mut session = Session::default();
        for (index, center) in [80, 89, 98, 107, 98, 89].into_iter().enumerate() {
            let result = session.visit(index as Tick, &scene(center, 100), &picks)?;
            let points = result.continue_value().expect("lost on reversal");
            assert!((points[0][0] * 320. - center as f32).abs() <= 1.);
        }
        Ok(())
    }

    #[test]
    fn follows_turns_without_extrapolating_occlusions() -> Result<()> {
        let first = scene(80, 100);
        let mut track = Track::new(&first, candidate(80, 100))?;
        for (x, y) in [(83, 98), (88, 96), (92, 96), (92, 99), (88, 101)] {
            assert!(track.advance(&scene(x, y)));
            assert!((track.pose.x - x as f32).abs() <= 1. && (track.pose.y - y as f32).abs() <= 1.);
        }
        let turf = RgbaImage::from_pixel(320, 180, Rgba([60, 130, 45, 255]));
        assert!(!track.advance(&turf));
        assert!(Track::new(&turf, candidate(80, 100)).is_err());
        assert!(!cut(&signature(&first), &signature(&turf)));
        assert!(cut(
            &signature(&first),
            &signature(&RgbaImage::new(320, 180))
        ));
        Ok(())
    }

    #[test]
    fn changing_from_a_colored_kit_to_neutral_after_overlap_stops() -> Result<()> {
        // Same silhouette, new kit. Texture correlation alone can follow the
        // wrong player through a turn, particularly in low-light broadcasts.
        let recolor = |x, rgb| {
            let mut img = scene(x, 100);
            for y in 86..100 {
                for dx in -8..8 {
                    img.put_pixel((x + dx) as u32, y, Rgba(rgb));
                }
            }
            img
        };
        let mut track = Track::new(&recolor(80, [133, 107, 69, 255]), candidate(80, 100))?;
        assert!(track.advance(&recolor(82, [115, 95, 61, 255])));
        assert!(!track.advance(&recolor(84, [106, 101, 115, 255])));
        Ok(())
    }

    #[test]
    fn overlapping_tracks_stop() -> Result<()> {
        let spawn = |x| Track::new(&scene(x, 100), candidate(x, 100));
        let mut tracks = [spawn(50)?, spawn(150)?, spawn(250)?];
        assert!(separated(&tracks));
        tracks[0].pose.x = 144.;
        assert!(!separated(&tracks));
        Ok(())
    }

    #[test]
    #[ignore = "requires original match footage and corresponding box data"]
    fn five_seconds_of_bundled_match() -> Result<()> {
        let path = Path::new("fixtures/match1.mp4");
        let json = Path::new("validation/model-comparison/medium-1-1-6.json");

        let all: Vec<Candidate> = serde_json::from_slice(&std::fs::read(json)?)?;
        let picked = [all[0], all[7], all[6]];
        let progress = std::cell::Cell::new(0.);
        let points = follow(path, 6 * SEC, 11 * SEC, picked, &false.into(), |v| {
            assert!(v > progress.get() && v <= 1.);
            progress.set(v);
        })?;
        assert_eq!(progress.get(), 1.);
        assert_eq!(points[0].1, picked.map(|p| p.foot()));
        assert_eq!(points.len(), 125);
        for (i, (t, _)) in points.iter().enumerate() {
            assert_eq!(*t, 6 * SEC + i as Tick * SEC / 25);
        }
        // Approximate foot locations read off the 768 x 432 reference frames.
        // One stride of tolerance allows changes in stance and decoder rounding.
        for (i, reference) in [
            (25, [[512., 292.], [346., 314.], [267., 248.]]),
            (50, [[552., 284.], [403., 304.], [293., 256.]]),
            (75, [[548., 278.], [465., 294.], [315., 269.]]),
            (100, [[543., 284.], [512., 291.], [367., 282.]]),
            (124, [[533., 302.], [492., 298.], [369., 304.]]),
        ] {
            for (&[x, y], [u, v]) in points[i].1.iter().zip(reference) {
                let error = (x * 768. - u).hypot(y * 432. - v);
                assert!(error < 9., "frame {i}: {error} px from reference");
            }
        }
        Ok(())
    }

    #[test]
    fn reject_empty_and_oversized_groups_before_decoding() {
        for n in [0, 9] {
            let error = follow(
                Path::new("unused.mp4"),
                0,
                SEC,
                vec![candidate(80, 100); n],
                &false.into(),
                |_| panic!("unexpected progress"),
            )
            .unwrap_err();
            assert!(error.to_string().contains("一至八"));
        }
    }

    #[test]
    #[ignore = "requires original match footage and corresponding box data"]
    fn single_pair_and_early_cancellation() -> Result<()> {
        let path = Path::new("fixtures/match2.mp4");
        let json = Path::new("validation/model-comparison/medium-1-2-6.json");

        let all: Vec<Candidate> = serde_json::from_slice(&std::fs::read(json)?)?;
        let start = 6 * SEC;
        let end = start + SEC / 2;
        let cancel = AtomicBool::new(false);
        let single = follow(path, start, end, [all[2]], &cancel, |_| {})?;
        let pair = follow(path, start, end, vec![all[3], all[2]], &cancel, |_| {})?;
        assert_eq!(single.len(), 13);
        assert_eq!(pair.len(), single.len());
        assert_ne!(single[0].1, single.last().unwrap().1);
        for ((t, a), (u, b)) in single.iter().zip(&pair) {
            assert_eq!(t, u);
            assert_eq!(a.len(), 1);
            assert_eq!(b.len(), 2);
            assert_eq!(a[0], b[1]);
        }
        let seen = std::cell::Cell::new(0);
        let stopped = follow(path, start, end, &all[2..4], &cancel, |_| {
            seen.set(seen.get() + 1);
            if seen.get() == 3 {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        assert_eq!(seen.get(), 3);
        assert!(stopped.unwrap_err().to_string().contains("取消"));
        Ok(())
    }

    #[test]
    #[ignore = "requires original match footage and corresponding box data"]
    fn match_two_line() -> Result<()> {
        let path = Path::new("fixtures/match2.mp4");
        let json = Path::new("validation/model-comparison/medium-1-2-6.json");

        let all: Vec<Candidate> = serde_json::from_slice(&std::fs::read(json)?)?;
        let line = [5, 9, 0, 3].map(|i| all[i]);
        let points = follow(path, 6 * SEC, 11 * SEC, line, &false.into(), |_| {})?;
        assert_eq!(points.len(), 125);
        assert!(points.iter().all(|(_, p)| p.len() == 4));
        assert_eq!(points[0].1, line.map(|c| c.foot()));
        // Four white shirts ordered from the far touchline to the near one.
        // Positions independently read off the last frame at 768 x 432.
        for (&[x, y], [u, v]) in
            points[124]
                .1
                .iter()
                .zip([[373., 143.], [624., 184.], [454., 208.], [624., 239.]])
        {
            assert!((x * 768. - u).hypot(y * 432. - v) < 9.);
        }
        Ok(())
    }
}
