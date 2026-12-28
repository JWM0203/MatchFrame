//! Tracking owns one worker and a bounded queue of validated coordinates.
//! Playback follows its buffered horizon. No decoded frame is queued here.
use super::*;
use matchframe::tracking::{follow_stream, StopReason};
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) enum Length {
    #[default]
    Auto,
    Fixed(Tick),
    Range,
}
impl Length {
    pub(super) fn label(self) -> String {
        match self {
            Self::Auto => tr("自动").into(),
            Self::Fixed(s) => format!("{} {}", s, tr("秒")),
            Self::Range => tr("选段").into(),
        }
    }
}
enum Source {
    Rings(CircleGroup),
    Extend(usize, Arc<TrackedRegion>),
}
enum Reply {
    Point(Tick, Vec<P>),
    End(Result<StopReason>),
}
pub(super) struct Job {
    pub(super) start: Tick,
    source: Source,
    until: Tick,
    cancel: Arc<AtomicBool>,
    queue: ch::Receiver<Reply>,
    pub(super) track: TrackedRegion,
    pub(super) live: bool,
    reason: Option<StopReason>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl Job {
    fn spawn(
        path: PathBuf,
        start: Tick,
        until: Tick,
        players: Vec<Candidate>,
        line: bool,
        live: bool,
        source: Source,
    ) -> Self {
        let (tx, queue) = ch::bounded(12);
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let sizes = players
            .iter()
            .map(|b| [b.w.clamp(0.001, 1.), b.h.clamp(0.001, 1.)])
            .collect();
        std::thread::spawn(move || {
            let result = follow_stream(&path, start, until, players, &stop, |t, pts| {
                tx.send(Reply::Point(t, pts)).is_ok()
            });
            let _ = tx.send(Reply::End(result));
        });
        Self {
            start,
            until,
            source,
            queue,
            live,
            cancel,
            reason: None,
            track: TrackedRegion {
                line,
                sizes,
                ..Default::default()
            },
        }
    }
    pub(super) fn elapsed(&self, now: Tick, dt: Tick) -> Tick {
        let t = if self.live {
            now.min(self.track.last())
        } else {
            self.track.last()
        };
        (t - self.start + dt).clamp(0, self.until - self.start)
    }
    pub(super) fn status(&self, now: Tick, dt: Tick) -> String {
        if self.live {
            format!("{:.1} {}", seconds(self.elapsed(now, dt)), tr("秒"))
        } else {
            format!(
                "{}%",
                self.elapsed(now, dt) * 100 / (self.until - self.start).max(1)
            )
        }
    }
    fn drain(&mut self, now: Tick) -> Result<()> {
        // At most one second ahead during automatic playback. Fixed ranges
        // and manual extensions run at decode speed with a per-tick UI budget.
        for _ in 0..160 {
            if self.reason.is_some() || self.live && self.track.last() >= now + SEC {
                break;
            }
            match self.queue.try_recv() {
                Ok(Reply::Point(t, p)) => Arc::make_mut(&mut self.track.frames).push((t, p)),
                Ok(Reply::End(reason)) => self.reason = Some(reason?),
                Err(ch::TryRecvError::Empty) => break,
                Err(ch::TryRecvError::Disconnected) => anyhow::bail!("跟随已中断"),
            }
        }
        Ok(())
    }
}
impl Coach {
    pub(super) fn active_layer(&self) -> Option<usize> {
        self.layer
            .filter(|&i| {
                self.p
                    .regions
                    .get(i)
                    .is_some_and(|r| r.sample(self.t).is_some())
            })
            .or_else(|| {
                self.p
                    .regions
                    .iter()
                    .rposition(|r| r.sample(self.t).is_some())
            })
    }
    pub(super) fn range_end(&self) -> Option<Tick> {
        match self.range {
            [Some(a), Some(b)] if a <= self.t && self.t + self.p.info.dt() < b => {
                Some(b.min(self.p.info.dur))
            }
            _ => None,
        }
    }
    pub(super) fn effective_length(&self) -> Length {
        match self.length {
            Length::Range if self.range_end().is_none() => Length::Auto,
            v => v,
        }
    }
    pub(super) fn stop_follow(&mut self) {
        self.play_after_follow = false;
        if self.binding.take().is_some() {
            self.vision_id += 1;
            self.thinking = false;
        }
        if self.follow.take().is_some_and(|j| j.live) {
            self.pause();
        }
    }
    pub(super) fn cancel_follow(&mut self) {
        let start = self.follow.as_ref().filter(|j| j.live).map(|j| j.start);
        self.stop_follow();
        if let Some(t) = start.filter(|t| *t != self.t) {
            let rings = std::mem::take(&mut self.circles);
            self.seek(t);
            self.circles = rings;
            self.restore_last_circle();
        }
    }
    pub(super) fn start_players(
        &mut self,
        players: Vec<Candidate>,
        line: bool,
        source: CircleGroup,
    ) {
        self.detect = false;
        self.vision.release();
        let length = self.effective_length();
        let until = match length {
            Length::Auto => self.p.info.dur,
            Length::Fixed(s) => (self.t + s * SEC).min(self.p.info.dur),
            Length::Range => self.range_end().unwrap_or(self.p.info.dur),
        };
        let live = length == Length::Auto;
        // The matching click opts in to playback in Auto. Space during
        // matching inverts that choice, just as it queues playback for Fixed.
        if live {
            self.play_after_follow = !self.play_after_follow;
        }
        self.follow = Some(Job::spawn(
            self.p.source.clone(),
            self.t,
            until,
            players,
            line,
            live,
            Source::Rings(source),
        ));
    }
    pub(super) fn extend_track(&mut self, idx: usize, until: Tick) {
        let Some(old) = self.p.regions.get(idx).cloned() else {
            return;
        };
        let Some((t, pts)) = old.frames.last() else {
            return;
        };
        if old.sealed || until <= *t + self.p.info.dt() || self.circle_busy() {
            return;
        }
        let players = pts
            .iter()
            .enumerate()
            .map(|(i, &[x, y])| {
                let [w, h] = old.sizes.get(i).copied().unwrap_or([0.018, 0.055]);
                Candidate {
                    x,
                    y: (y - h / 2.).clamp(0., 1.),
                    w,
                    h,
                    score: 1.,
                }
            })
            .collect();
        self.pause();
        self.vision.release();
        self.play_after_follow = false;
        self.follow = Some(Job::spawn(
            self.p.source.clone(),
            *t,
            until.min(self.p.info.dur),
            players,
            old.line,
            false,
            Source::Extend(idx, old),
        ));
    }
    pub(super) fn live_horizon(&self) -> Option<Tick> {
        self.follow
            .as_ref()
            .filter(|j| j.live)
            .map(|j| j.track.last().max(j.start))
    }
    pub(super) fn poll_follow(&mut self, ctx: &eg::Context) {
        let Some(job) = self.follow.as_mut() else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(if job.live { 16 } else { 8 }));
        if let Err(e) = job.drain(self.t) {
            self.cancel_follow();
            self.say(e.to_string());
            return;
        }
        let last = job.track.last();
        let ready = job.reason;
        if job.live && job.track.frames.len() >= 2 && self.t < last {
            if self.run.is_none()
                && self.play_after_follow
                && (last - self.t >= SEC / 4 || ready.is_some())
                && self.sheet == Sheet::None
            {
                self.run = Some(Run {
                    start: Instant::now(),
                    at: self.t,
                    rate: self.rate,
                });
                self.audio_sync();
            }
            return;
        }
        if let Some(reason) = ready {
            self.finish_follow(reason);
        } else if job.live && self.run.is_some() && self.t >= last {
            // A slow decoder must not run the audio/video clock beyond a
            // measured frame. Resume when a short buffer is available.
            self.pause();
            self.play_after_follow = true;
        }
    }
    pub(super) fn finish_follow(&mut self, reason: StopReason) {
        let Some(mut job) = self.follow.take() else {
            return;
        };
        let play = std::mem::take(&mut self.play_after_follow);
        self.pause();
        let t = job.start;
        if !self.dynamic_drawing() {
            return;
        }
        let dt = self.p.info.dt();
        if job.live && reason == StopReason::Manual {
            let count = job.track.frames.partition_point(|(t, _)| *t <= self.t);
            Arc::make_mut(&mut job.track.frames).truncate(count);
        }
        if job.track.frames.len() < 2 {
            self.say("未能连续跟随，原标记已保留");
            return;
        }
        let last = job.track.last();
        let sealed =
            matches!(reason, StopReason::Cut | StopReason::Lost) || last + dt >= self.p.info.dur;
        let frames = Arc::unwrap_or_clone(std::mem::take(&mut job.track.frames));
        let change = Change::tracking(&self.p, t);
        let idx = match &job.source {
            Source::Rings(group) => {
                let outcome = group.commit(&mut self.p, t, frames, job.track.line);
                if self.outcome(outcome).is_none() {
                    return;
                }
                let i = self.p.regions.len() - 1;
                let layer = Arc::make_mut(&mut self.p.regions[i]);
                layer.sizes = std::mem::take(&mut job.track.sizes);
                layer.sealed = sealed;
                i
            }
            Source::Extend(i, old) => {
                let Some(r) = self.p.regions.get_mut(*i).filter(|r| Arc::ptr_eq(r, old)) else {
                    return;
                };
                let start = r.start();
                if frames[0].0 != r.last() || frames[0].1.len() != r.frames[0].1.len() {
                    return;
                }
                let mut updated = (**r).clone();
                Arc::make_mut(&mut updated.frames).extend(frames.into_iter().skip(1));
                updated.sealed = sealed;
                if updated.trim(start, job.until).is_err() {
                    return;
                }
                *r = Arc::new(updated);
                *i
            }
        };
        self.remember_change(change);
        self.circles.clear();
        self.layer = Some(idx);
        self.choose(Tool::Select);
        self.hide = false;
        if self.t == t {
            self.retain_still();
        }
        let label = match reason {
            StopReason::Cut => "切镜停止",
            StopReason::Lost => "跟随中断",
            StopReason::Manual => "已停止",
            StopReason::End => "已跟随",
        };
        self.say(format!(
            "{}　{:.1} {}",
            tr(label),
            seconds(last - self.p.regions[idx].start() + dt),
            tr("秒")
        ));
        if !job.live && play && self.sheet == Sheet::None && self.mode == Mode::Video {
            self.play()
        }
    }
    pub(super) fn layer_actions(&mut self, ui: &mut Ui, rail: Rail, idx: usize) {
        let r = &self.p.regions[idx];
        let start = r.start();
        let end = (r.end() + self.p.info.dt()).min(self.p.info.dur);
        let beam = r.beam;
        let single = r.frames[0].1.len() == 1;
        let caption = format!("回放{}，按 V 可拖动脚点", r.name());
        let ids: Vec<_> = self
            .p
            .regions
            .iter()
            .enumerate()
            .filter(|(_, r)| r.sample(self.t).is_some())
            .map(|(i, _)| i)
            .collect();
        let mut i = 0;
        if ids.len() > 1 {
            let k = ids.iter().position(|&j| j == idx).unwrap_or(0);
            if button(ui, rail.action(i), &format!("{}/{}", k + 1, ids.len()), 3)
                .on_hover_text(tr("切换跟随图层"))
                .clicked()
            {
                self.layer = Some(ids[(k + 1) % ids.len()]);
                self.choose(Tool::Select)
            }
            i += 1;
        }
        if single {
            if button(ui, rail.action(i), if beam { "光柱" } else { "圆环" }, 3)
                .on_hover_text(tr("切换圆环与光柱"))
                .clicked()
            {
                self.remember_change(Change::tracking(&self.p, self.t));
                Arc::make_mut(&mut self.p.regions[idx]).beam = !beam;
            }
            i += 1;
        }
        if button(ui, rail.action(i), "回放", 2)
            .on_hover_text(localize(&caption).as_ref())
            .clicked()
        {
            self.start_play(start);
            self.replay_until = Some(end);
        }
        if button(ui, rail.action(i + 1), "移除", 0)
            .on_hover_text(tr("移除当前跟随，可撤销"))
            .clicked()
        {
            self.remember_change(Change::tracking(&self.p, self.t));
            self.p.regions.remove(idx);
            self.layer = None;
        }
    }
}
