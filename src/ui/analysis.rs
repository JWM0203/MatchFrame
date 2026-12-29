use super::*;
use matchframe::spotting::{self, Spot};

#[cfg(test)]
mod tests;

pub(super) const BATCH: usize = 6;

#[derive(Default, PartialEq, Eq)]
pub(super) enum ClipFilter {
    #[default]
    All,
    Action(String),
    Pending,
}

// Match translated action names alongside the original title, team and notes.
// Event::matches owns exact player-number matching, including "#17" and "17号".
fn matches_text(event: &Event, text: &str) -> bool {
    if text.is_empty() || event.matches(text) {
        return true;
    }
    if language::language() == Language::Zh {
        return false;
    }
    let action = tr(&event.action).to_lowercase();
    let pending = spotting::is_pending(event).then(|| tr("待确认").to_lowercase());
    text.split_whitespace().all(|token| {
        if token.bytes().any(|b| b.is_ascii_digit()) {
            return event.matches(token);
        }
        let lower = token.to_lowercase();
        action.contains(&lower)
            || pending.as_ref().is_some_and(|p| p.contains(&lower))
            || event.matches(token)
    })
}

impl ClipFilter {
    pub(super) fn matches(&self, event: &Event, text: &str) -> bool {
        (match self {
            Self::All => true,
            Self::Action(kind) => event.kind == *kind,
            Self::Pending => spotting::is_pending(event),
        }) && matches_text(event, text)
    }

    pub(super) fn ids(&self, p: &Project, text: &str, scope: Option<&Group>) -> Vec<u64> {
        let mut events: Vec<_> = p
            .events
            .iter()
            .filter(|e| scope.is_none_or(|g| g.contains(e)) && self.matches(e, text))
            .collect();
        events.sort_by_key(|e| e.t);
        events.iter().map(|e| e.id).collect()
    }

    pub(super) fn action(&self, kind: &str) -> bool {
        matches!(self, Self::Action(key) if key == kind)
    }
}

fn batch_ids(
    p: &Project,
    filter: &ClipFilter,
    text: &str,
    marked: &HashSet<u64>,
    scope: Option<&Group>,
) -> Vec<u64> {
    let mut ids = filter.ids(p, text, scope);
    if !marked.is_empty() {
        ids.retain(|id| marked.contains(id));
    }
    ids
}

fn next_pending(p: &Project, visible: &[u64], id: u64) -> Option<u64> {
    let index = visible.iter().position(|&i| i == id)?;
    visible[index + 1..]
        .iter()
        .chain(&visible[..index])
        .copied()
        .find(|&i| p.event(i).is_some_and(spotting::is_pending))
}

pub(super) fn set_action(event: &mut Event, kind: &str, name: &str) {
    if event
        .title
        .strip_prefix("待确认 · ")
        .unwrap_or(&event.title)
        == event.action
    {
        event.title = name.into();
    }
    event.kind = kind.into();
    event.action = name.into();
}

// The same rejected source should stay dismissed whether the coach used
// the review bar, the editor's delete button, or a multi-selection.
pub(super) fn remove_clips(p: &mut Project, ids: &[u64]) {
    for &id in ids {
        if p.event(id).is_some_and(spotting::is_pending) {
            spotting::reject(p, id);
        } else {
            p.remove(&[id]);
        }
    }
}

// A job and its receiver belong to one loaded project. Switching projects drops
// the receiver and disarms even a completion already queued on the other thread.
struct Scan {
    cancel: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    percent: Arc<AtomicU32>,
    origin: Tick,
    done: ch::Receiver<Result<(Vec<Spot>, Duration)>>,
}
impl Drop for Scan {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl Scan {
    fn new(done: ch::Receiver<Result<(Vec<Spot>, Duration)>>) -> Self {
        Self {
            cancel: Default::default(),
            paused: Default::default(),
            percent: Default::default(),
            origin: 0,
            done,
        }
    }

    fn start(p: &Project, origin: Tick, ctx: eg::Context) -> Self {
        let (tx, done) = ch::bounded(1);
        let mut job = Self::new(done);
        job.origin = origin;
        let cancel = job.cancel.clone();
        let paused = job.paused.clone();
        let percent = job.percent.clone();
        let path = p.source.clone();
        let info = p.info.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let run = || -> Result<Vec<Spot>> {
                let signature = || -> Result<_> {
                    let meta = path.metadata().context("无法读取比赛录像")?;
                    Ok((meta.len(), meta.modified().ok()))
                };
                let before = signature()?;
                let spots =
                    spotting::analyze(&path, &info, &resource("models"), &cancel, |value| {
                        percent.store((value.clamp(0., 1.) * 100.) as u32, Ordering::Relaxed);
                        while paused.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
                            std::thread::sleep(Duration::from_millis(60));
                        }
                    })?;
                ensure!(signature()? == before, "分析期间录像改变，请重新打开");
                Ok(spots)
            };
            let _ = tx.send(run().map(|spots| (spots, started.elapsed())));
            ctx.request_repaint();
        });
        job
    }
}

// Only decode the cards people actually visit. Never seek the playback decoder
// to make a thumbnail, or replace an existing full-resolution annotation frame.
struct Thumbnails {
    requested: HashSet<Tick>,
    request: ch::Sender<Tick>,
    results: ch::Receiver<Result<(Tick, Vec<u8>)>>,
}
impl Thumbnails {
    fn new(path: PathBuf, ctx: eg::Context) -> Self {
        let (request, rx) = ch::bounded::<Tick>(8);
        let (tx, results) = ch::bounded(4);
        std::thread::spawn(move || {
            let mut video = None;
            loop {
                let t = match rx.recv_timeout(Duration::from_secs(12)) {
                    Ok(t) => t,
                    Err(ch::RecvTimeoutError::Timeout) => {
                        video = None;
                        continue;
                    }
                    Err(ch::RecvTimeoutError::Disconnected) => break,
                };
                let result = (|| {
                    if video.is_none() {
                        video = Some(Video::new(&path)?);
                    }
                    let f = video.as_mut().unwrap().at(t)?;
                    Ok((t, jpg(&f.img, 200)?))
                })();
                if tx.send(result).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            requested: Default::default(),
            request,
            results,
        }
    }
}

#[derive(Default)]
pub(super) struct Clips {
    scan: Option<Scan>,
    thumbnails: Option<Thumbnails>,
    pub(super) last_scan: Option<String>,
    pub(super) filter: ClipFilter,
    pub(super) reveal: Option<u64>,
    pub(super) preview: Option<u64>,
}
impl Clips {
    pub(super) fn scanning(&self) -> bool {
        self.scan.is_some()
    }
    pub(super) fn stop(&mut self) {
        self.scan = None;
        self.thumbnails = None;
    }
}

impl Coach {
    fn scan_finished(&mut self, summary: String) {
        self.clips.last_scan = Some(summary.clone());
        self.say(summary);
    }
    pub(super) fn scan_button(&mut self, ui: &mut Ui, right: f32, y: f32) {
        if self.p.sport_id != "football" || self.decoder.is_none() {
            return;
        }
        let Some(job) = &self.clips.scan else {
            if button(ui, rect(right - 84., y, 84., 27.), "全场分析", 2)
                .on_hover_text(
                    localize(
                        self.clips
                            .last_scan
                            .as_deref()
                            .unwrap_or("在本机查找进球和射门，保留已有片段"),
                    )
                    .as_ref(),
                )
                .clicked()
            {
                self.pause();
                if !self.thinking {
                    self.vision.release();
                }
                self.clips.last_scan = None;
                self.clips.scan = Some(Scan::start(&self.p, self.t, ui.ctx().clone()));
            }
            return;
        };
        let p = ui.painter();
        if job.cancel.load(Ordering::Relaxed) {
            text(
                p,
                pos2(right - 5., y + 14.),
                Align2::RIGHT_CENTER,
                "正在取消",
                13.,
                DIM,
            );
            return;
        }
        let paused = job.paused.load(Ordering::Relaxed);
        let percent = job.percent.load(Ordering::Relaxed);
        let left = right - 123.;
        let status = if paused { "暂停" } else { "分析" };
        text(
            p,
            pos2(left, y + 11.),
            Align2::LEFT_CENTER,
            format!("{status} {percent}%"),
            12.5,
            MINT,
        );
        bg(p, rect(left, y + 23., 65., 2.), 1., EDGE);
        bg(p, rect(left, y + 23., 0.65 * percent as f32, 2.), 1., MINT);
        if glyph(
            ui,
            rect(right - 53., y, 26., 27.),
            if paused { '\u{e768}' } else { '\u{e769}' },
            if paused {
                "继续全场分析"
            } else {
                "暂停全场分析"
            },
            paused,
        )
        .clicked()
        {
            job.paused.store(!paused, Ordering::Relaxed);
        }
        if glyph(
            ui,
            rect(right - 26., y, 26., 27.),
            '\u{e711}',
            "取消全场分析",
            false,
        )
        .clicked()
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn set_clip_filter(&mut self, filter: ClipFilter) {
        self.clips.filter = filter;
        self.marked.clear();
        let visible = self.visible_clips();
        self.clips.reveal = visible.first().copied();
        if self.active.is_some_and(|id| !visible.contains(&id)) {
            if self.clips.preview.is_some() {
                self.pause();
            }
            self.active = None;
        }
    }

    pub(super) fn category_row(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if self.mode != Mode::Video
            || self.p.sport_id != "football"
            || !self.p.events.iter().any(|e| e.detection.is_some())
        {
            return 0.;
        }
        let mut counts = [0; 3];
        for e in &self.p.events {
            if self.coach.group.contains(e) && matches_text(e, &self.filter) {
                counts[0] += usize::from(e.kind == "goal");
                counts[1] += usize::from(e.kind == "shot");
                counts[2] += usize::from(spotting::is_pending(e));
            }
        }
        bg(ui.painter(), rect(x - 2., y - 2., w + 4., 32.), 7., BASE);
        let width = (w - 10.) / 3.;
        for (i, (name, filter)) in [
            ("进球", ClipFilter::Action("goal".into())),
            ("射门", ClipFilter::Action("shot".into())),
            ("待确认", ClipFilter::Pending),
        ]
        .into_iter()
        .enumerate()
        {
            let selected = self.clips.filter == filter;
            if button(
                ui,
                rect(x + i as f32 * (width + 5.), y, width, 28.),
                &format!("{name} {}", counts[i]),
                if selected { 2 } else { 0 },
            )
            .on_hover_text(tr(if selected {
                "显示全部动作"
            } else {
                "按此分类查看"
            }))
            .clicked()
            {
                self.set_clip_filter(if selected { ClipFilter::All } else { filter });
            }
        }
        36.
    }

    pub(super) fn decision_bar(
        &mut self,
        ui: &mut Ui,
        ids: &[u64],
        x: f32,
        y: f32,
        w: f32,
    ) -> bool {
        let Some(event) = self
            .current()
            .filter(|e| spotting::is_pending(e) && ids.contains(&e.id))
        else {
            return false;
        };
        let id = event.id;
        let label = if event.kind == "goal" {
            "确认进球"
        } else {
            "确认射门"
        };
        let side = (w * 0.28).floor();
        let running = self.clips.preview == Some(id);
        if button(
            ui,
            rect(x, y, side, 39.),
            if running { "暂停" } else { "回放" },
            3,
        )
        .on_hover_text(tr("从片段起点播放，结束后返回关键时刻"))
        .clicked()
        {
            if running {
                self.pause();
            } else if self.decoder.is_some() {
                self.play_clip(id);
                self.clips.preview = Some(id);
            } else {
                self.say("请先重新关联录像");
            }
        }
        if button(
            ui,
            rect(x + side + 6., y, w - 2. * side - 12., 39.),
            label,
            1,
        )
        .on_hover_text(tr("确认并查看下一个候选。再次点片段可修改分类和时间"))
        .clicked()
        {
            self.decide(ids, id, true);
        }
        if button(ui, rect(x + w - side, y, side, 39.), "误报", 3)
            .on_hover_text(localize("移除此候选，Ctrl Z 可撤销").into_owned())
            .clicked()
        {
            self.decide(ids, id, false);
        }
        true
    }

    pub(super) fn decide(&mut self, ids: &[u64], id: u64, approve: bool) {
        if !self.p.event(id).is_some_and(spotting::is_pending) {
            return;
        }
        let next = next_pending(&self.p, ids, id);
        self.pause();
        self.before();
        self.marked.remove(&id);
        if approve {
            if let Some(e) = self.p.events.iter_mut().find(|e| e.id == id) {
                spotting::confirm(e);
            }
        } else {
            remove_clips(&mut self.p, &[id]);
            self.active = None;
        }
        if let Some(next) = next {
            self.clips.reveal = Some(next);
            self.jump(next);
        } else if self.clips.filter == ClipFilter::Pending {
            self.set_clip_filter(ClipFilter::All);
            self.clips.reveal = self.active;
        }
        if !approve {
            self.say("已移除候选　Ctrl Z 可撤销");
        }
    }

    pub(super) fn batch(&self) -> Vec<u64> {
        if self.mode == Mode::Review {
            return self.review_ids();
        }
        batch_ids(
            &self.p,
            &self.clips.filter,
            &self.filter,
            &self.marked,
            self.clip_scope(),
        )
    }

    fn cache_thumbnail(&mut self, t: Tick, texture: TextureHandle) {
        // Keep a bounded neighborhood around the visible list. Older thumbnails
        // are already stored in the project and can be read back without seeking.
        if self.thumbs.len() >= 64 && !self.thumbs.contains_key(&t) {
            let lo = *self.thumbs.first_key_value().unwrap().0;
            let hi = *self.thumbs.last_key_value().unwrap().0;
            let old = if lo.abs_diff(t) > hi.abs_diff(t) {
                lo
            } else {
                hi
            };
            self.thumbs.remove(&old);
            if let Some(jobs) = &mut self.clips.thumbnails {
                jobs.requested.remove(&old);
            }
        }
        self.thumbs.insert(t, texture);
    }
    pub(super) fn card_thumbnail(&mut self, ctx: &eg::Context, event: &Event) {
        let t = event.t;
        if self.thumbs.contains_key(&t)
            || self
                .clips
                .thumbnails
                .as_ref()
                .is_some_and(|j| j.requested.contains(&t))
        {
            return;
        }
        if let Some(img) = self.db.as_ref().and_then(|db| db.still(t, false)) {
            self.cache_thumbnail(t, tex(ctx, &img));
        } else if self.decoder.is_some() && event.detection.is_some() {
            let jobs = self
                .clips
                .thumbnails
                .get_or_insert_with(|| Thumbnails::new(self.p.source.clone(), ctx.clone()));
            if jobs.request.try_send(t).is_ok() {
                jobs.requested.insert(t);
            }
        }
    }

    pub(super) fn poll_analysis(&mut self, ctx: &eg::Context) {
        if let Some(jobs) = &self.clips.thumbnails {
            if let Ok(result) = jobs.results.try_recv() {
                ctx.request_repaint();
                if let Ok((t, data)) = result {
                    if self.p.events.iter().any(|e| e.t == t) {
                        if let Ok(img) = image::load_from_memory(&data) {
                            self.cache_thumbnail(t, tex(ctx, &img.to_rgba8()));
                        }
                        if let Some(Err(err)) =
                            self.db.as_ref().map(|db| db.put_frame(t, &data, None))
                        {
                            self.say(format!("缩略图未保存　{err}"));
                        }
                    }
                }
            }
        }
        let Some(job) = &self.clips.scan else { return };
        ctx.request_repaint_after(Duration::from_millis(150));
        if self.load.is_some()
            || self.relinking.is_some()
            || self.drag.is_some()
            || self.sheet != Sheet::None
        {
            return;
        }
        let result = match job.done.try_recv() {
            Err(ch::TryRecvError::Empty) => return,
            Err(ch::TryRecvError::Disconnected) => Err(anyhow::anyhow!("全场分析意外中断")),
            Ok(r) => r,
        };
        let origin = job.origin;
        let cancelled = job.cancel.load(Ordering::Relaxed);
        self.clips.scan = None;
        if cancelled {
            self.say("已取消全场分析");
            return;
        }
        let Some((spots, duration)) = self.outcome(result) else {
            return;
        };
        let elapsed = if duration.as_secs() < 60 {
            format!("{:.1} 秒", duration.as_secs_f32())
        } else {
            stamp(duration.as_secs() as i64 * SEC)
        };
        if spots.is_empty() {
            self.scan_finished(format!("全场分析完成　{elapsed}　未找到进球或射门候选"));
            return;
        }
        // Merge against the latest edits, never the snapshot that started the job.
        let mut project = self.p.clone();
        let ids = spotting::insert(&mut project, &spots);
        if ids.is_empty() {
            self.scan_finished(format!("全场分析完成　{elapsed}　没有新增候选"));
            return;
        }
        if self.outcome(project.validate()).is_none() {
            return;
        }
        let goals = ids
            .iter()
            .filter(|&&id| project.event(id).is_some_and(|e| e.kind == "goal"))
            .count();
        let shots = ids.len() - goals;
        self.before();
        self.p = project;
        if self.t == origin
            && self.mode == Mode::Video
            && self.run.is_none()
            && !self.focus
            && self.selected.is_none()
            && self.follow.is_none()
            && self.binding.is_none()
            && self.circles.indices().is_empty()
            && !self.detect
            && !self.thinking
            && self.marked.is_empty()
            && !self.search
            && self.range == [None, None]
            && self.clips.filter == ClipFilter::All
            && self.poly.is_empty()
        {
            self.coach.group = Group::default();
            self.clips.filter = ClipFilter::Pending;
            self.clips.reveal = Some(ids[0]);
            self.jump(ids[0]);
        }
        self.scan_finished(format!(
            "新增待确认　进球 {goals}　射门 {shots}　用时 {elapsed}"
        ));
    }
}
