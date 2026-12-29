use super::*;
fn open_file(path: PathBuf, stop: Arc<AtomicBool>, is_demo: bool) -> Result<Load> {
    let dir = root().join("Projects");
    let (db, mut p, frame, unlinked) = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mfcase"))
    {
        let path = if is_demo {
            std::fs::create_dir_all(&dir)?;
            let target = unique(&dir, "比赛练习", "mfcase");
            std::fs::copy(&path, &target)?;
            target
        } else {
            path
        };
        let (db, mut p) = Store::load(&path)?;
        if is_demo {
            p.source = resource("fixtures/match1.mp4")
        }
        let blank = p.source.as_os_str().is_empty();
        let missing = !blank && fingerprint(&p.source).ok().as_ref() != Some(&p.fingerprint);
        let frame = if blank || missing {
            None
        } else {
            Some(Video::new(&p.source)?.at(p.last)?)
        };
        (db, p, frame, missing)
    } else {
        let path = std::path::absolute(path)?;
        let mut v = Video::new(&path)?;
        let f = v.at(0)?;
        let sig = fingerprint(&path)?;
        ensure!(!stop.load(Ordering::Relaxed), "已取消");
        let p = Project::new(&Football, path, v.info, sig);
        let db = Store::create(&dir, &p)?;
        (db, p, Some(f), false)
    };
    if let Some(ref f) = frame {
        p.last = f.t
    }
    Ok(Load {
        db,
        p,
        frame,
        unlinked,
    })
}
impl Coach {
    pub(super) fn demo(&mut self, ctx: &eg::Context) {
        self.open(ctx, resource("fixtures/coach.mfcase"))
    }
    pub(super) fn open(&mut self, ctx: &eg::Context, path: PathBuf) {
        if self.exporter.is_some() {
            self.say("请等待导出完成或取消");
            return;
        }
        if self.load.is_some() {
            return;
        }
        self.stop_follow();
        self.pause();
        self.sheet = Sheet::None;
        let demo = path == resource("fixtures/coach.mfcase");
        let mut path = path;
        if !demo
            && !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("mfcase"))
        {
            if let Some(old) = self
                .recent
                .iter()
                .find(|r| r.source == path && r.path.is_file())
            {
                path = old.path.clone()
            }
        }
        if self.db.as_ref().is_some_and(|d| d.path == path) {
            return;
        }
        self.flush_stills();
        if let Err(e) = self.save() {
            self.say(format!("保存当前工程失败　{e}"));
            return;
        }
        let (tx, rx) = ch::bounded(1);
        self.load = Some(rx);
        let stop = Arc::new(AtomicBool::new(false));
        self.load_stop = Some(stop.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(open_file(path, stop, demo));
            ctx.request_repaint()
        });
    }
    pub(super) fn board_only(&mut self, ctx: &eg::Context) {
        self.flush_stills();
        if let Err(e) = self.save() {
            self.say(e.to_string());
            return;
        }
        let p = Project::new(
            &Football,
            PathBuf::new(),
            Info {
                w: 1920,
                h: 1080,
                dur: SEC,
                num: 25,
                den: 1,
                ..Default::default()
            },
            String::new(),
        );
        if let Some(db) = self.outcome(Store::create(&root().join("Projects"), &p)) {
            self.install(
                ctx,
                Load {
                    db,
                    p,
                    frame: None,
                    unlinked: false,
                },
            )
        }
    }
    fn install(&mut self, ctx: &eg::Context, l: Load) {
        self.pause();
        self.clips = Default::default();
        self.coach = Default::default();
        self.reset();
        self.vision_id += 1;
        self.thinking = false;
        self.raw.clear();
        self.layer = None;
        self.p = l.p;
        self.t = self.p.last;
        self.db = Some(l.db);
        self.unlinked = l.unlinked;
        self.active = self.p.events.iter().find(|e| e.t == self.t).map(|e| e.id);
        self.mode = if self.p.source.as_os_str().is_empty() {
            Mode::Board
        } else {
            Mode::Video
        };
        self.choose(if self.board() {
            Tool::Select
        } else {
            Tool::Pass
        });
        self.undo.clear();
        self.redo.clear();
        self.sheet = Sheet::None;
        self.thumbs.clear();
        self.frame = None;
        self.texture = None;
        self.decoder = None;
        self.sound = None;
        self.marked.clear();
        self.edited_stills.clear();
        self.message = None;
        self.filter.clear();
        self.search = false;
        self.focus = false;
        self.rate = 1.;
        self.mute = false;
        if let Some(f) = l.frame {
            self.receive(ctx, f);
            self.decoder = Some(Decoder::open(self.p.source.clone(), ctx.clone()));
            if self.p.info.audio {
                self.sound = Some(Sound::open(self.p.source.clone()))
            }
        } else if self.unlinked {
            self.seek(self.t);
            self.say("录像缺失或内容已改变，可从文件菜单重新关联")
        }
        self.dirty = true;
        self.save_after = Instant::now();
    }
    pub(super) fn relink(&mut self, ctx: &eg::Context, path: PathBuf) -> Result<()> {
        self.pause();
        self.stop_follow();
        let expected = self.p.fingerprint.clone();
        let t = self.t;
        let (send, recv) = ch::bounded(1);
        let ctx = ctx.clone();
        self.relinking = Some(recv);
        self.sheet = Sheet::None;
        std::thread::spawn(move || {
            let _ = send.send((|| {
                ensure!(fingerprint(&path)? == expected, "与原片内容不同，未替换");
                let f = Video::new(&path)?.at(t)?;
                Ok((path, f))
            })());
            ctx.request_repaint()
        });
        Ok(())
    }
    fn linked(&mut self, ctx: &eg::Context, path: PathBuf, f: Frame) -> Result<()> {
        self.clips.stop();
        self.p.source = path;
        self.receive(ctx, f);
        self.decoder = Some(Decoder::open(self.p.source.clone(), ctx.clone()));
        self.unlinked = false;
        if self.p.info.audio {
            self.sound = Some(Sound::open(self.p.source.clone()))
        }
        self.undo.clear();
        self.redo.clear();
        self.dirty = true;
        self.save()?;
        self.sheet = Sheet::None;
        Ok(())
    }
    pub(super) fn changed(&mut self) {
        self.dirty = true;
        self.save_after = Instant::now() + Duration::from_millis(180);
    }
    pub(super) fn before(&mut self) {
        self.remember_change(Change::Project(Box::new(self.p.clone())));
    }
    pub(super) fn before_draw(&mut self) {
        self.remember_change(Change::page(&self.p, self.t))
    }
    pub(super) fn remember_change(&mut self, change: Change) {
        self.undo.push(Revision {
            change,
            time: self.t,
            circles: self.circles.clone(),
        });
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.changed()
    }
    pub(super) fn undo(&mut self, redo: bool) {
        self.stop_follow();
        self.pause();
        let history = if redo { &mut self.redo } else { &mut self.undo };
        if let Some(rev) = history.pop() {
            let origin = match &rev.change {
                Change::Tracking(t, ..) => Some(*t),
                _ => None,
            };
            let old = Revision {
                change: rev.change.swap(&mut self.p),
                time: self.t,
                circles: std::mem::take(&mut self.circles),
            };
            if redo {
                self.undo.push(old)
            } else {
                self.redo.push(old)
            }
            if !self.p.coaching.has_group(&self.coach.group) {
                self.coach.group = Group::default();
            }
            self.active = self.active.filter(|id| self.p.event(*id).is_some());
            self.selected = None;
            if !self.board() && self.t == rev.time && !rev.circles.indices().is_empty() {
                if let Some(start) = origin.filter(|at| *at != self.t) {
                    self.seek(start);
                }
                self.circles = rev.circles;
                if !matches!(self.tool, Tool::Ring | Tool::Select) || self.detect {
                    self.choose(Tool::Select);
                }
                self.restore_last_circle();
            }
            self.drag = None;
            self.marked.clear();
            self.changed()
        }
    }
    pub(super) fn save(&mut self) -> Result<()> {
        if let Some(db) = &mut self.db {
            self.p.last = self.t;
            db.save(&self.p)?;
            remember(&mut self.recent, &self.p, &db.path)?;
        }
        self.dirty = false;
        self.last_bookmark = Instant::now();
        Ok(())
    }
    fn store_still(&mut self, r: Result<(Tick, Vec<u8>, Vec<u8>)>) {
        match r.and_then(|(t, thumb, full)| {
            self.db
                .as_ref()
                .context("工程已关闭")?
                .put_frame(t, &thumb, Some(&full))
        }) {
            Ok(_) => {}
            Err(e) => {
                self.say(format!("定格图保存失败　{e}"));
                self.edited_stills.clear();
            }
        }
    }
    fn write_pending(&mut self) {
        if self.writing.is_none() {
            if let Some(frame) = self.pending.pop() {
                let (tx, rx) = ch::bounded(1);
                self.writing = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send((|| {
                        Ok((
                            frame.t,
                            jpg(&frame.img, 200)?,
                            jpg(&frame.img, frame.img.width())?,
                        ))
                    })());
                });
            }
        }
    }
    pub(super) fn flush_stills(&mut self) {
        self.write_pending();
        while let Some(rx) = self.writing.take() {
            if let Ok(x) = rx.recv() {
                self.store_still(x)
            }
            self.write_pending();
        }
    }
    pub(super) fn retain_still(&mut self) {
        if let Some(f) = &self.frame {
            if f.t == self.t && self.edited_stills.insert(self.t) {
                self.pending.push(f.clone());
                self.write_pending();
            }
        }
    }
    pub(super) fn receive(&mut self, ctx: &eg::Context, f: Frame) {
        self.t = f.t;
        // Video::decode_rgb32 outputs opaque RGBA, so no alpha conversion is needed.
        let ci = ColorImage::from_rgba_premultiplied(
            [f.img.width() as usize, f.img.height() as usize],
            f.img.as_raw(),
        );
        if let Some(h) = &mut self.texture {
            h.set(ci, TextureOptions::LINEAR)
        } else {
            self.texture = Some(ctx.load_texture("match", ci, TextureOptions::LINEAR))
        }
        self.frame = Some(f)
    }
    pub(super) fn audio_sync(&self) {
        if let Some(s) = &self.sound {
            let _ = s.cmd.send(if self.mute || self.freezes.holding() {
                None
            } else {
                self.run
            });
        }
    }
    pub(super) fn pause(&mut self) {
        self.freezes = Default::default();
        self.replay_until = None;
        if self.follow.as_ref().is_some_and(|j| j.live) {
            self.play_after_follow = false;
        }
        self.clips.preview = None;
        if self.run.take().is_some() {
            if let Some(d) = self.decoder.as_mut() {
                d.discard()
            }
        }
        self.audio_sync();
        self.anime = None;
    }
    pub(super) fn play(&mut self) {
        if self.freezes.holding() {
            self.resume_freeze();
            return;
        }
        if self.live_horizon().is_some() {
            if self.run.is_some() {
                self.pause()
            } else {
                self.play_after_follow = !self.play_after_follow;
            }
            return;
        }
        if (self.follow.is_some() || self.binding.is_some()) && !self.board() {
            self.play_after_follow = !self.play_after_follow;
            self.say(
                if self.binding.is_some() && self.effective_length() == Length::Auto {
                    if self.play_after_follow {
                        "匹配后保持暂停"
                    } else {
                        "匹配后播放"
                    }
                } else if self.play_after_follow {
                    "跟随完成后自动播放"
                } else {
                    "跟随完成后保持暂停"
                },
            );
            return;
        }
        if self.board() {
            self.plan = true;
            self.anime = if self.anime.is_none() {
                Some(Instant::now())
            } else {
                None
            };
            return;
        }
        if self.run.is_some() {
            self.pause();
            return;
        }
        if self.decoder.is_none() {
            return;
        }
        let mut t = self.t;
        if let Some(f) = self.frame.as_ref() {
            if f.end() >= self.p.info.dur {
                t = 0
            }
        }
        if let Some(e) = self.current() {
            if self.mode == Mode::Review && (t >= e.end - self.p.info.dt() || t < e.start) {
                t = e.start
            }
        }
        self.start_play(t)
    }
    pub(super) fn start_play(&mut self, t: Tick) {
        self.drag = None;
        self.stop_follow();
        self.circles.clear();
        if self.frame.as_ref().is_none_or(|f| f.t != t) {
            self.seek(t)
        } else {
            self.pause();
            self.detect = false;
            self.vision_id += 1;
            self.thinking = false;
            self.selected = None
        }
        self.freezes = freezes::Freezes::schedule(&self.p, t);
        self.run = Some(Run {
            start: Instant::now(),
            at: t,
            rate: self.rate,
        });
        self.audio_sync();
    }
    pub(super) fn speed(&mut self) {
        let a = [0.5, 0.75, 1., 1.5, 2.];
        self.rate = a[(a.iter().position(|v| *v == self.rate).unwrap_or(1) + 1) % 5];
        if self.freezes.holding() {
            return;
        }
        if self.run.is_some() && self.live_horizon().is_some() {
            self.run = Some(Run {
                start: Instant::now(),
                at: self.t,
                rate: self.rate,
            });
            self.audio_sync()
        } else if self.run.is_some() {
            let end = self.replay_until;
            self.start_play(self.t);
            self.replay_until = end;
        }
    }
    pub(super) fn volume(&mut self) {
        self.mute = !self.mute;
        self.audio_sync();
    }
    pub(super) fn seek(&mut self, t: Tick) {
        self.drag = None;
        self.stop_follow();
        self.circles.clear();
        self.pause();
        self.detect = false;
        self.vision_id += 1;
        self.thinking = false;
        self.selected = None;
        self.poly.clear();
        let t = t.clamp(0, self.p.info.dur - 1);
        if let Some(d) = &mut self.decoder {
            self.t = t;
            d.ask(t, true)
        } else if self.unlinked {
            self.t = t;
            self.frame = self
                .db
                .as_ref()
                .and_then(|d| d.still(t, true))
                .map(|img| Frame {
                    t,
                    len: self.p.info.dt(),
                    img: Arc::new(img),
                });
            self.texture = None
        }
    }
    pub(super) fn ready(&self) -> bool {
        self.frame.as_ref().is_some_and(|f| f.t == self.t)
            || self.p.source.as_os_str().is_empty() && !self.empty()
    }
    pub(super) fn jump(&mut self, id: u64) {
        if let Some(t) = self.p.event(id).map(|e| e.t) {
            self.active = Some(id);
            self.seek(t);
            self.range = [None, None];
            self.short = false
        }
    }
    pub(super) fn skip(&mut self, dir: i64) {
        if self.mode == Mode::Review {
            let ids = self.review_ids();
            let idx = ids
                .iter()
                .position(|&id| Some(id) == self.active)
                .unwrap_or(0) as i64
                + dir;
            if let Some(&id) = ids.get(idx as usize) {
                if self.focus && self.run.is_some() {
                    self.play_clip(id)
                } else {
                    self.jump(id)
                }
            }
        } else {
            self.seek(self.t + dir * 5 * SEC)
        }
    }
    pub(super) fn step(&mut self, dir: i64) {
        if !self.ready() {
            return;
        }
        if let Some(v) = &self.frame {
            self.seek(if dir < 0 { v.t - 1 } else { v.end() })
        }
    }
    pub(super) fn mode(&mut self, m: Mode) {
        if self.empty() && m == Mode::Board {
            return;
        }
        if self.p.source.as_os_str().is_empty() && !self.empty() && m != Mode::Board {
            self.say("独立战术板可从文件菜单打开录像");
            return;
        }
        self.pause();
        self.mode = m;
        self.reset();
        self.choose(if m == Mode::Video && self.motion {
            Tool::Ring
        } else if m == Mode::Video {
            Tool::Pass
        } else {
            Tool::Select
        });
        if m == Mode::Review {
            self.coach.all_clips =
                self.p.queue.is_empty() || self.p.review_ids(&self.coach.group, true).is_empty();
            self.open_review_group();
        }
    }
    pub(super) fn play_clip(&mut self, id: u64) {
        if let Some(start) = self.p.event(id).map(|e| e.start) {
            self.active = Some(id);
            self.range = [None, None];
            self.short = false;
            if self.decoder.is_some() {
                self.start_play(start)
            } else {
                self.jump(id)
            }
        }
    }
    pub(super) fn present(&mut self) {
        if let Some(&id) = self.review_ids().first() {
            self.focus = true;
            self.play_clip(id)
        } else {
            self.say("请先收藏讲评片段")
        }
    }
    pub(super) fn mark(&mut self, i: usize) {
        self.mark_inner(i, None)
    }
    pub(super) fn mark_inner(&mut self, i: usize, action: Option<Action>) {
        if !self.ready() {
            self.say("请等待当前帧加载");
            return;
        }
        if i == FREEZE {
            if let Some(e) = self
                .p
                .events
                .iter()
                .find(|e| e.t == self.t && e.freeze().is_some())
            {
                self.edit = e.clone();
                self.dialog(Sheet::Edit);
                return;
            }
        }
        let playing = self.run.is_some() && i < FREEZE;
        if !playing {
            self.pause()
        }
        self.before();
        if let Some(action) = action {
            self.p.actions.push(action);
        }
        let id = self.p.mark(self.t, i);
        let e = self.p.events.last_mut().unwrap();
        e.group = self.coach.group.clone();
        if i == FREEZE {
            e.freeze_seconds = Some(self.coach.freeze);
        }
        self.active = Some(id);
        self.filter.clear();
        self.set_clip_filter(ClipFilter::All);
        self.clips.reveal = Some(id);
        if i == SELECTION {
            if let [Some(a), Some(b)] = self.range {
                let e = self.p.events.last_mut().unwrap();
                e.start = a;
                e.end = b;
                e.t = e.t.clamp(a, b - 1);
                self.range = [None, None];
                if e.t != self.t {
                    let t = e.t;
                    self.seek(t);
                }
            }
        }
        self.retain_still();
        self.say(format!(
            "{}　已标记{}",
            stamp(self.t),
            self.p.events.last().unwrap().title
        ));
    }
    pub(super) fn cut(&mut self, i: usize) {
        self.pause();
        let t = if i == 1 {
            self.frame
                .as_ref()
                .map(|f| f.end())
                .unwrap_or(self.t)
                .min(self.p.info.dur)
        } else {
            self.t
        };
        self.range[i] = Some(t);
        if let [Some(a), Some(b)] = self.range {
            if b <= a {
                self.range[1 - i] = None
            }
        }
    }
    pub(super) fn toggle_queue(&mut self, id: u64) {
        self.before();
        if self.p.queue.contains(&id) {
            self.p.queue.retain(|v| *v != id);
            if self.mode == Mode::Review && self.active == Some(id) {
                if self.p.queue.is_empty() {
                    self.coach.all_clips = true;
                }
                self.active = self.review_ids().first().copied();
                if let Some(i) = self.active {
                    self.jump(i)
                }
            }
        } else {
            self.p.queue.push(id)
        }
    }
    pub(super) fn set_quality(&mut self, detail: bool) {
        if self.detail == detail {
            return;
        }
        self.stop_follow();
        let refresh = self.detect || self.thinking;
        if self.prefs.detail != detail {
            let mut prefs = self.prefs.clone();
            prefs.detail = detail;
            let r = atomic(
                &root().join("settings.json"),
                &serde_json::to_vec_pretty(&prefs).unwrap(),
                true,
            );
            if self.outcome(r).is_none() {
                return;
            }
            self.prefs = prefs;
        }
        self.detail = detail;
        self.vision_id += 1;
        self.detect = false;
        self.thinking = false;
        self.raw.clear();
        self.candidates.clear();
        if refresh {
            self.detect()
        }
    }
    pub(super) fn detect(&mut self) {
        self.stop_follow();
        if self.thinking || self.detect {
            self.detect = false;
            self.vision_id += 1;
            self.thinking = false;
            return;
        }
        self.pause();
        if !self.ready() {
            return;
        }
        self.choose(Tool::Ring);
        if let Some(f) = &self.frame {
            self.vision_id += 1;
            self.thinking = true;
            self.hide = false;
            self.selected = None;
            let _ = self
                .vision
                .send
                .send(Some((self.vision_id, f.img.clone(), self.detail)));
        }
    }
    pub(super) fn refresh_candidates(&mut self) {
        self.candidates = self
            .raw
            .iter()
            .copied()
            .filter(|b| !self.turf || self.frame.as_ref().is_some_and(|f| on_grass(&f.img, b)))
            .collect();
        if self.candidates.is_empty() && !self.raw.is_empty() {
            self.turf = false;
            self.candidates = self.raw.clone();
        }
    }
    pub(super) fn destination(&self, kind: &str, ext: &str) -> Option<PathBuf> {
        let base = format!(
            "{}-{}-{}.{}",
            self.p
                .name
                .replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "-"),
            stamp(self.t).replace(':', "-"),
            kind,
            ext
        );
        rfd::FileDialog::new()
            .set_file_name(base)
            .add_filter(kind, &[ext])
            .save_file()
            .map(|p| p.with_extension(ext))
    }
    pub(super) fn wrote(&mut self, to: PathBuf) {
        self.say(format!(
            "已保存　{}",
            to.file_name().unwrap_or_default().to_string_lossy()
        ));
        self.last_file = Some(to);
    }
    pub(super) fn export(&mut self, kind: usize) -> Result<()> {
        self.pause();
        self.flush_stills();
        self.save()?;
        if kind == analysis::BATCH {
            if let Some(dir) = rfd::FileDialog::new()
                .set_title("选择保存分类片段的文件夹")
                .pick_folder()
            {
                self.export_to(kind, dir)?;
            }
            return Ok(());
        }
        let what = match kind {
            0 => ("标注图", "png"),
            1 => ("事件表", "csv"),
            2 => ("工程备份", "mfcase"),
            3 => ("原片", "mp4"),
            5 => ("讲评", "mp4"),
            _ => ("战术板", "png"),
        };
        let Some(dest) = self.destination(what.0, what.1) else {
            return Ok(());
        };
        self.export_to(kind, dest)
    }
    pub(super) fn export_to(&mut self, kind: usize, dest: PathBuf) -> Result<()> {
        if kind == analysis::BATCH {
            let events = self
                .batch()
                .into_iter()
                .filter_map(|id| self.p.event(id).cloned())
                .collect::<Vec<_>>();
            ensure!(!events.is_empty(), "请先选择比赛片段");
            ensure!(!self.unlinked, "请先重新关联录像");
            let source = self.p.source.clone();
            let info = self.p.info.clone();
            return self.export_job("分类切片", move |cancel, progress| {
                matchframe::spotting::export_clips(&source, &info, &events, &dest, cancel, progress)
            });
        }
        ensure!(!dest.exists(), "文件已存在，请选择新名称");
        let mut page = self.page().cloned().unwrap_or_default();
        if kind == 0 {
            page.ink.extend(self.p.region_ink(self.t))
        }
        match kind {
            0 => {
                ensure!(self.ready(), "请等待画面加载");
                let f = self.frame.as_ref().context("未找到原画面")?;
                let img = if self.hide {
                    (*f.img).clone()
                } else {
                    still(&f.img, &page)?
                };
                atomic(&dest, &png(&img)?, false)?
            }
            1 => atomic(&dest, self.p.csv().as_bytes(), false)?,
            2 => self.db.as_ref().unwrap().backup(&dest)?,
            3 | 5 => {
                let (a, b) = self.output_bounds(kind).context("请先选择片段或设定范围")?;
                let lesson = (kind == 5).then(|| self.p.clone());
                let hold = self.hold_seconds * SEC;
                let source = self.p.source.clone();
                let info = self.p.info.clone();
                let label = if lesson.is_some() {
                    "导出讲评"
                } else {
                    "导出原片"
                };
                return self.export_job(label, move |cancel, progress| {
                    let r = if let Some(project) = lesson {
                        let holds = project.holds(a, b, hold);
                        export_lesson(
                            &source,
                            &dest,
                            &info,
                            a,
                            b,
                            cancel,
                            &holds,
                            progress,
                            |t, img| annotate(&project, t, img),
                        )
                    } else {
                        export_clip(&source, &dest, &info, a, b, cancel, progress)
                    };
                    r.map(|_| dest)
                });
            }
            _ => atomic(
                &dest,
                &png(&tactics(&self.p.field(), &page, self.plan)?)?,
                false,
            )?,
        }
        self.sheet = Sheet::None;
        self.wrote(dest);
        Ok(())
    }
    fn export_job(
        &mut self,
        label: &'static str,
        work: impl FnOnce(&AtomicBool, &(dyn Fn(f32) + Sync)) -> Result<PathBuf> + Send + 'static,
    ) -> Result<()> {
        ensure!(self.exporter.is_none(), "请先等待导出完成");
        if !self.thinking {
            self.vision.release();
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let percent = Arc::new(AtomicU32::new(0));
        let (tx, done) = ch::bounded(1);
        self.exporter = Some(Export {
            label,
            cancel: cancel.clone(),
            percent: percent.clone(),
            done,
        });
        std::thread::spawn(move || {
            let progress =
                |p: f32| percent.store((p.clamp(0., 1.) * 100.) as u32, Ordering::Relaxed);
            let _ = tx.send(work(&cancel, &progress));
        });
        self.sheet = Sheet::None;
        Ok(())
    }
    pub(super) fn output_bounds(&self, kind: usize) -> Option<(Tick, Tick)> {
        if let [Some(a), Some(b)] = self.range {
            return Some((a, b));
        }
        if kind == 5 {
            if let Some(r) = self.active_layer().map(|idx| &self.p.regions[idx]) {
                return Some((r.start(), (r.end() + self.p.info.dt()).min(self.p.info.dur)));
            }
        }
        self.bounds()
    }
    pub(super) fn bounds(&self) -> Option<(Tick, Tick)> {
        if let [Some(a), Some(b)] = self.range {
            Some((a, b))
        } else {
            self.current().map(|e| (e.start, e.end))
        }
    }

    pub(super) fn tick(&mut self, ctx: &eg::Context) {
        if let Some(r) = self.relinking.as_ref().and_then(|q| q.try_recv().ok()) {
            self.relinking = None;
            if let Some((path, frame)) = self.outcome(r) {
                let saved = self.linked(ctx, path, frame);
                if self.outcome(saved).is_some() {
                    self.say("已关联原片")
                }
            }
        }
        if let Some(r) = self.load.as_ref().and_then(|q| q.try_recv().ok()) {
            self.load = None;
            self.load_stop = None;
            if let Some(l) = self.outcome(r) {
                self.install(ctx, l)
            }
        }
        if let Some(r) = self.writing.as_ref().and_then(|w| w.try_recv().ok()) {
            self.writing = None;
            self.store_still(r);
            self.write_pending()
        }
        if let Some(r) = self
            .exporter
            .as_ref()
            .and_then(|q| match q.done.try_recv() {
                Ok(r) => Some(r),
                Err(ch::TryRecvError::Empty) => None,
                Err(ch::TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("导出意外中断"))),
            })
        {
            self.exporter = None;
            if let Some(p) = self.outcome(r) {
                self.wrote(p)
            }
        }
        if let Some(e) = self.sound.as_ref().and_then(|s| s.errors.try_recv().ok()) {
            self.say(e);
            self.sound = None
        }
        if let Some((id, r)) = self.vision.recv.try_iter().last() {
            if id == self.vision_id {
                self.thinking = false;
                if let Some(binding) = self.binding.take() {
                    self.match_circles(binding, r)
                } else if let Some(boxes) = self.outcome(r) {
                    self.raw = boxes;
                    self.refresh_candidates();
                    self.detect = true;
                    if self.candidates.is_empty() {
                        self.say("没有检测到人物，可以手动点选脚下")
                    }
                }
            }
        }
        self.poll_analysis(ctx);
        self.poll_follow(ctx);
        let holding = self.play_freeze(ctx);
        let due = !holding
            && match (self.run, self.frame.as_ref()) {
                (Some(c), Some(f)) => c.now() >= f.end() || self.t != f.t,
                _ => true,
            };
        if due {
            if let Some(r) = self.decoder.as_mut().and_then(Decoder::poll) {
                if let Some(f) = self.outcome(r) {
                    self.receive(ctx, f);
                    if self.run.is_some()
                        && self.mode == Mode::Video
                        && self.clips.preview.is_none()
                        && self
                            .current()
                            .is_some_and(|e| e.end <= self.t || e.start > self.t)
                    {
                        self.active = None
                    }
                } else {
                    self.pause()
                }
            }
        }
        if self.texture.is_none() {
            if let Some(f) = &self.frame {
                self.texture = Some(tex(ctx, &f.img))
            }
        }
        if let Some(c) = self.run.filter(|_| !holding) {
            let horizon = self.live_horizon();
            let t = horizon.map_or_else(|| c.now(), |last| c.now().min(last));
            let end = self.playback_end(horizon);
            let presenting = self.mode == Mode::Review
                && self.focus
                && horizon.is_none()
                && self.replay_until.is_none();
            let stop = self.current().map(|e| e.t).filter(|at| {
                presenting
                    && c.at < *at
                    && *at <= t
                    && self.p.pages.get(at).is_some_and(|p| {
                        !p.ink.is_empty() || p.tokens.iter().any(|t| t.foot.is_some())
                    })
            });
            if let Some(at) = stop {
                self.seek(at)
            } else if t >= end {
                let ids = if presenting {
                    self.review_ids()
                } else {
                    Vec::new()
                };
                let next = ids
                    .iter()
                    .position(|id| Some(*id) == self.active)
                    .and_then(|i| ids.get(i + 1))
                    .copied()
                    .filter(|_| presenting);
                if let Some(id) = self.clips.preview {
                    self.jump(id)
                } else if let Some(id) = next {
                    self.play_clip(id)
                } else {
                    self.seek(end - 1)
                }
            } else if let Some(d) = self.decoder.as_mut() {
                let next = self.frame.as_ref().map(|v| v.end()).unwrap_or(t);
                if next < end && horizon.is_none_or(|last| next <= last) {
                    d.ask(next.max(t), false)
                }
            }
            ctx.request_repaint_after(Duration::from_millis(6))
        }
        if self
            .anime
            .is_some_and(|at| at.elapsed().as_secs_f32() > 2.4)
        {
            self.anime = None
        }
        if self.anime.is_some() {
            ctx.request_repaint()
        }
        if self.load.is_some()
            || self.thinking
            || self.exporter.is_some()
            || self.writing.is_some()
            || self.message.is_some()
            || self.dirty
        {
            ctx.request_repaint_after(Duration::from_millis(60))
        }
        if (self.dirty && Instant::now() >= self.save_after && self.drag.is_none())
            || (!self.empty()
                && self.follow.is_none()
                && self.last_bookmark.elapsed().as_secs() > 6
                && self.t != self.p.last
                && self.ready()
                && !self.dirty)
        {
            if let Err(e) = self.save() {
                self.dirty = true;
                self.save_after = Instant::now() + Duration::from_secs(4);
                self.say(format!("未保存　{e}"))
            }
        }
    }
    pub(super) fn keys(&mut self, ctx: &eg::Context) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.follow.is_some() || self.binding.is_some() {
                self.cancel_follow();
                return;
            }
            if !self.circles.indices().is_empty() {
                self.finish_circles();
                return;
            }
            if self.focus {
                self.focus = false;
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false))
            } else if self.cal.is_some() {
                self.cal = None
            } else if self.search {
                self.search = false;
                self.filter.clear()
            } else {
                self.choose(Tool::Select)
            }
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let (keys, m) = ctx.input(|i| {
            (
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        eg::Event::Key {
                            key,
                            pressed: true,
                            repeat,
                            ..
                        } if !*repeat
                            || matches!(
                                key,
                                Key::Comma | Key::Period | Key::ArrowLeft | Key::ArrowRight
                            ) =>
                        {
                            Some(*key)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                i.modifiers,
            )
        });
        for k in keys {
            if m.command {
                match k {
                    Key::Z | Key::Y => self.undo(k == Key::Y || m.shift),
                    Key::S => {
                        let result = self.save();
                        if self.outcome(result).is_some() {
                            self.say("已保存")
                        }
                    }
                    Key::C => {
                        if let Some(Pick::Line(i)) = self.selected {
                            self.copy = self
                                .page()
                                .and_then(|p| p.lines(self.board()).get(i))
                                .cloned()
                        }
                    }
                    Key::V => {
                        if let Some(mut line) = self.copy.clone() {
                            line.shift([0.025, 0.025]);
                            self.push_line(line)
                        }
                    }
                    Key::O => self.dialog(Sheet::Open),
                    Key::F => self.search = true,
                    _ => {}
                }
                continue;
            }
            if self.cal.is_some() {
                continue;
            }
            match k {
                Key::Space => self.play(),
                Key::ArrowLeft | Key::PageUp => self.skip(-1),
                Key::ArrowRight | Key::PageDown => self.skip(1),
                Key::Comma => self.step(-1),
                Key::Period => self.step(1),
                Key::F => {
                    self.focus = !self.focus;
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.focus))
                }
                Key::I => self.cut(0),
                Key::O => self.cut(1),
                Key::M if !self.board() => self.mark(FREEZE),
                Key::A => self.choose(Tool::Pass),
                Key::D => self.choose(Tool::Run),
                Key::V => self.choose(Tool::Select),
                Key::T => self.choose(Tool::Text),
                Key::C => self.choose(Tool::Ring),
                Key::P if !self.board() && !self.unlinked && self.decoder.is_some() => {
                    self.detect()
                }
                Key::R => self.choose(Tool::Area),
                Key::E => self.choose(Tool::Erase),
                Key::S => self.choose(Tool::View),
                Key::Delete | Key::Backspace => {
                    if let Some(p) = self.selected {
                        self.remove_pick(p)
                    }
                }
                Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 if !self.board() => {
                    self.mark(match k {
                        Key::Num1 => 0,
                        Key::Num2 => 1,
                        Key::Num3 => 2,
                        _ => 3,
                    })
                }
                Key::Num5 if self.mode == Mode::Video => {
                    if let Some(index) = self.custom_index() {
                        self.mark(index)
                    } else {
                        self.new_tag()
                    }
                }
                Key::Enter if self.tool == Tool::Poly => self.finish_poly(),
                Key::F1 => self.dialog(Sheet::Keys),
                _ => {}
            }
        }
    }
}
