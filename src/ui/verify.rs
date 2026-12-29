//! Isolated QA mode. Capture the actual eframe swapchain, never the user's desktop.
use super::*;
impl Coach {
    pub(super) fn qa_tick(&mut self, ctx: &eg::Context) {
        let Some(mut qa) = self.qa.take() else { return };
        if std::env::var_os("MATCHFRAME_VERIFY_COACHING").is_some() {
            if qa.since.elapsed().as_secs() > 18 {
                qa.check(&format!("coaching timeout at {}", qa.step), false);
            } else if !self.verify_coaching(&mut qa, ctx) {
                self.qa = Some(qa);
                ctx.request_repaint_after(Duration::from_millis(16));
                return;
            }
            let _ = std::fs::write(qa.dir.join("checks.txt"), qa.report.join("\n"));
            self.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if std::env::var_os("MATCHFRAME_VERIFY_SHIFT_LEFT").is_some() {
            if qa.since.elapsed().as_secs() > 15 {
                qa.check("navigation timed out", false);
            } else if !self.verify_shift_left(&mut qa) {
                self.qa = Some(qa);
                ctx.request_repaint_after(Duration::from_millis(25));
                return;
            }
            let _ = std::fs::write(qa.dir.join("checks.txt"), qa.report.join("\n"));
            self.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if qa.probe_follow {
            if qa.test == 4 {
                let name = ["single", "line", "triangle", "stop"][qa.step.min(3)];
                ctx.input(|i| {
                    for ev in &i.events {
                        if let eg::Event::Screenshot { image, .. } = ev {
                            let bytes: Vec<_> =
                                image.pixels.iter().flat_map(|px| px.to_array()).collect();
                            let _ = image::save_buffer(
                                qa.dir.join(format!("{name}.png")),
                                &bytes,
                                image.width() as u32,
                                image.height() as u32,
                                image::ColorType::Rgba8,
                            );
                        }
                    }
                });
            }
            if self.probe_follow(&mut qa, ctx) {
                let _ = std::fs::write(qa.dir.join("checks.txt"), qa.report.join("\n"));
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                self.qa = Some(qa)
            }
            return;
        }
        let pics = ["review", "detection", "board", "playlist", "settings"];
        if qa.step == pics.len() {
            let name = match qa.test {
                28 => Some("triangle"),
                36 => Some("layers"),
                38 => Some("output"),
                47 => Some("circle-one"),
                51 => Some("circle-three"),
                58 => Some("circle-follow"),
                62 => Some("static-three"),
                76 => Some("review-controls-synthetic"),
                85 => Some("analysis-smoke"),
                96 => Some("compact-three"),
                98 => Some("compact-static"),
                103 => Some("duration"),
                108 => Some("settings-en"),
                110 => Some("match-en"),
                112 => Some("clips-en"),
                114 => Some("review-en"),
                116 => Some("projects-en"),
                119 => Some("settings-tw"),
                125 => Some("support"),
                127 => Some("projects"),
                131 => Some("trim"),
                138 => Some("updates"),
                _ => None,
            };
            if let Some(name) = name {
                ctx.input(|i| {
                    for e in &i.events {
                        if let eg::Event::Screenshot { image, .. } = e {
                            let bytes: Vec<_> =
                                image.pixels.iter().flat_map(|px| px.to_array()).collect();
                            let _ = image::save_buffer(
                                qa.dir.join(format!("{name}.png")),
                                &bytes,
                                image.width() as u32,
                                image.height() as u32,
                                image::ColorType::Rgba8,
                            );
                        }
                    }
                });
            }
        }
        if qa.waiting {
            ctx.input(|i| {
                for ev in &i.events {
                    if let eg::Event::Screenshot { image, .. } = ev {
                        let f = qa.dir.join(format!("{}.png", pics[qa.step]));
                        let _ = std::fs::create_dir_all(&qa.dir);
                        let data: Vec<_> = image.pixels.iter().flat_map(|v| v.to_array()).collect();
                        let _ = image::save_buffer(
                            f,
                            &data,
                            image.width() as u32,
                            image.height() as u32,
                            image::ColorType::Rgba8,
                        );
                        qa.step += 1;
                        qa.since = Instant::now();
                        qa.waiting = false;
                    }
                }
            })
        } else if qa.step == pics.len() {
            if std::env::var_os("MATCHFRAME_SCREENSHOTS_ONLY").is_some() {
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            if qa.test == 0 && self.p.queue.is_empty() {
                let _ = std::fs::write(
                    qa.dir.join("error.log"),
                    "Full QA requires a project with a review queue",
                );
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            // Check the preview request on the button release frame. Waiting
            // for a seek here can skip the entire short preview under load.
            let preview_start = qa.test == 77;
            if qa.actions.is_empty()
                && (preview_start || self.ready())
                && !self.thinking
                && self.follow.is_none()
                && self.exporter.is_none()
                && self.relinking.is_none()
                && (qa.test != 84 || !self.clips.scanning())
                && (qa.test != 75
                    || self.thumbs.contains_key(&(4 * SEC))
                        && self.thumbs.contains_key(&(12 * SEC))
                    || qa.since.elapsed().as_secs() > 3)
                && (qa.test != 78 || self.run.is_none() || qa.since.elapsed().as_secs() > 4)
                && (!(qa.test == 19 || qa.test == 21)
                    || self.run.is_none()
                    || qa.since.elapsed().as_secs() > 2)
                && (preview_start || qa.since.elapsed().as_millis() > 100)
            {
                if self.exercise(&mut qa, ctx) {
                    let _ = std::fs::write(qa.dir.join("checks.txt"), qa.report.join("\n"));
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
                qa.since = Instant::now();
            }
        } else if self.db.is_some() && self.ready() {
            if qa.step == 1 && !self.detect && !self.thinking {
                self.detect()
            }
            if qa.step == 2 && !self.board() {
                self.mode(Mode::Board)
            }
            if qa.step == 3 && self.mode != Mode::Review {
                self.mode(Mode::Review)
            }
            if qa.step == 4 && self.sheet != Sheet::Settings {
                self.show_settings()
            }
            if qa.since.elapsed().as_millis() > 700
                && !self.thinking
                && (qa.step != 1 || self.detect)
            {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                qa.waiting = true;
            }
        }
        if qa.since.elapsed().as_secs() > 30 {
            self.clips.stop();
            let _ = std::fs::write(
                qa.dir.join("error.log"),
                format!("step {} test {} {:?}", qa.step, qa.test, self.message),
            );
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.qa = Some(qa);
        ctx.request_repaint_after(Duration::from_millis(30))
    }
}

impl Qa {
    pub(super) fn point(&mut self, p: Pos2, down: bool) {
        self.actions.push_back(vec![
            eg::Event::PointerMoved(p),
            eg::Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed: down,
                modifiers: Modifiers::NONE,
            },
        ])
    }
    pub(super) fn click(&mut self, p: Pos2) {
        self.point(p, true);
        self.point(p, false)
    }
    fn control(&mut self, ctx: &eg::Context, id: &str) {
        match ctx.data(|d| d.get_temp::<Pos2>(Id::new(id))) {
            Some(p) => {
                self.click(p);
                // Control clicks can change the language, modal hit layer or
                // dock layout. Render the new UI before the next assertion
                // or pointer-down, even on a slow frame.
                self.actions.push_back(vec![]);
            }
            None => self.check(&format!("missing {id}"), false),
        }
    }
    fn trim(&mut self, ctx: &eg::Context, i: usize, delta: f32) {
        match ctx.data(|d| d.get_temp::<Pos2>(Id::new(("duration-handle", i)))) {
            Some(p) => self.drag(p, p + vec2(delta, 0.)),
            None => self.check("missing timeline handle", false),
        }
    }
    fn drag(&mut self, a: Pos2, b: Pos2) {
        self.point(a, true);
        self.actions
            .push_back(vec![eg::Event::PointerMoved(a + (b - a) * 0.5)]);
        self.actions.push_back(vec![eg::Event::PointerMoved(b)]);
        self.point(b, false)
    }
    fn key(&mut self, k: Key) {
        self.modified_key(k, Modifiers::NONE);
    }
    fn modified_key(&mut self, k: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.actions.push_back(vec![eg::Event::Key {
                key: k,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }])
        }
    }
    pub(super) fn check(&mut self, what: &str, v: bool) {
        self.report
            .push(format!("{}  {what}", if v { "PASS" } else { "FAIL" }));
    }
}
impl Coach {
    fn verify_coaching(&mut self, q: &mut Qa, ctx: &eg::Context) -> bool {
        if self.db.is_none()
            || !self.ready()
            || !q.actions.is_empty()
            || (q.step != 20 && q.since.elapsed().as_millis() < 90)
        {
            return false;
        }
        let input = |q: &mut Qa, name: &str| {
            q.actions.push_back(vec![eg::Event::Text(name.into())]);
        };
        match q.step {
            0 => {
                if !self.p.events.is_empty() || self.p.info.dur < 7 * SEC {
                    q.check("requires a fresh test video of at least 7 seconds", false);
                    return true;
                }
                self.seek(SEC);
            }
            1 => q.control(ctx, "phase-attack"),
            2 => {
                q.check(
                    "select attack",
                    self.coach.group.phase == Some(Phase::Attack),
                );
                q.control(ctx, "add-group");
            }
            3 => q.control(ctx, "name-edit"),
            4 => {
                input(q, "左路");
                q.key(Key::Enter);
            }
            5 => {
                q.check(
                    "create a named subgroup",
                    self.coach.group.subgroup == "左路" && self.sheet == Sheet::None,
                );
                q.key(Key::Num5);
            }
            6 => {
                q.check("open custom tag", self.sheet == Sheet::NewTag);
                q.control(ctx, "name-edit");
            }
            7 => {
                input(q, "倒三角");
                q.key(Key::Enter);
            }
            8 => {
                q.check(
                    "tag first clip in active group",
                    self.current()
                        .is_some_and(|e| e.action == "倒三角" && e.group.subgroup == "左路"),
                );
                self.seek(2 * SEC);
            }
            9 => q.key(Key::Num5),
            10 => {
                q.check(
                    "reuse shortcut with no duplicate actions",
                    self.p.events.len() == 2
                        && self.p.actions.iter().filter(|a| a.name == "倒三角").count() == 1,
                );
                self.seek(3 * SEC);
            }
            11 => q.control(ctx, "hold-picker"),
            12 => q.control(ctx, "hold-one"),
            13 => q.key(Key::M),
            14 => {
                q.check(
                    "one second explicit still",
                    self.current().is_some_and(|e| e.freeze() == Some(1)),
                );
                self.mode(Mode::Review);
            }
            15 => {
                q.check(
                    "group review without bookmarks",
                    self.p.queue.is_empty()
                        && self.batch().len() == 3
                        && self.current().is_some_and(|e| e.t == SEC),
                );
                q.control(ctx, "open-note");
            }
            16 => q.control(ctx, "note-edit"),
            17 => {
                input(q, "弱侧包抄");
                q.control(ctx, "note-save");
            }
            18 => {
                q.check(
                    "subgroup note survives edit",
                    self.p.coaching.note(&self.coach.group) == "弱侧包抄",
                );
                self.rate = 2.;
                self.start_play(3 * SEC - SEC / 4);
            }
            19 => {
                if !self.freezes.holding() || self.t != 3 * SEC {
                    return false;
                }
                q.check("freeze reached at double speed", self.run.is_some());
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            20 => {
                ctx.input(|i| {
                    for ev in &i.events {
                        if let eg::Event::Screenshot { image, .. } = ev {
                            let bytes: Vec<_> =
                                image.pixels.iter().flat_map(|px| px.to_array()).collect();
                            let _ = image::save_buffer(
                                q.dir.join("coaching.png"),
                                &bytes,
                                image.width() as u32,
                                image.height() as u32,
                                image::ColorType::Rgba8,
                            );
                        }
                    }
                });
                if self.t <= 3 * SEC || self.freezes.holding() {
                    return false;
                }
                q.check(
                    &format!(
                        "timed hold at double speed {} ms, then automatic resume",
                        q.since.elapsed().as_millis()
                    ),
                    q.since.elapsed().as_millis() >= 900
                        && q.since.elapsed().as_secs() < 3
                        && self.run.is_some(),
                );
                self.pause();
                self.mode(Mode::Video);
                self.start_play(3 * SEC - SEC / 4);
            }
            21 => {
                if !self.freezes.holding() {
                    return false;
                }
                self.seek(4 * SEC);
            }
            _ => {
                q.check(
                    "seek cancels hold and pending resume",
                    self.t == 4 * SEC && self.run.is_none() && !self.freezes.holding(),
                );
                q.check(
                    "save and validate coaching project",
                    self.save().is_ok() && self.p.validate().is_ok(),
                );
                return true;
            }
        }
        q.since = Instant::now();
        q.step += 1;
        false
    }

    fn verify_shift_left(&mut self, qa: &mut Qa) -> bool {
        if self.db.is_none() || !self.ready() || !qa.actions.is_empty() {
            return false;
        }
        match qa.step {
            0 => {
                if self.p.info.dur <= 7 * SEC || !self.p.queue.is_empty() {
                    qa.check(
                        "requires a fresh test video longer than seven seconds",
                        false,
                    );
                    return true;
                }
                self.seek(7 * SEC);
            }
            1 => {
                qa.check("initial position 7s", self.t == 7 * SEC);
                qa.modified_key(Key::ArrowLeft, Modifiers::SHIFT);
            }
            2 => {
                qa.check("Shift+Left seeks from 7s to 2s", self.t == 2 * SEC);
                qa.modified_key(Key::ArrowLeft, Modifiers::SHIFT);
            }
            3 => {
                qa.check("Shift+Left clamps at zero", self.t == 0);
                qa.original = Some(self.p.clone());
                let first = self.p.mark(SEC, 0);
                let second = self.p.mark(7 * SEC, 1);
                self.p.queue = vec![first, second];
                self.mode(Mode::Review);
                self.jump(second);
            }
            4 => {
                qa.check(
                    "second review clip selected",
                    self.t == 7 * SEC && self.active == self.p.queue.last().copied(),
                );
                qa.modified_key(Key::ArrowLeft, Modifiers::SHIFT);
            }
            5 => {
                qa.check(
                    "Shift+Left selects previous clip",
                    self.t == SEC && self.active == self.p.queue.first().copied(),
                );
                qa.modified_key(Key::ArrowLeft, Modifiers::SHIFT);
            }
            _ => {
                qa.check(
                    "Shift+Left stays on first clip",
                    self.t == SEC && self.active == self.p.queue.first().copied(),
                );
                self.p = qa.original.take().unwrap();
                return true;
            }
        }
        qa.step += 1;
        false
    }

    fn exercise(&mut self, q: &mut Qa, ctx: &eg::Context) -> bool {
        let screen = ctx.screen_rect();
        let (w, h) = (screen.width(), screen.height());
        let canvas = self.last_view;
        let shell::Console {
            head: top,
            dock,
            pane,
            bar,
            track: tl,
        } = shell::Console::new(w, h);
        let bounds = rect(0., top, dock, h - top - bar - tl);
        let still = Rail::tab(bounds, false).center();
        let motion = Rail::tab(bounds, true).center();
        let fixed = Rail::new(bounds, 1, true);
        let dynamic = Rail::new(bounds, 0, true).motion();
        let rail = if self.dynamic_drawing() {
            dynamic
        } else {
            fixed
        };
        let act = |i| rail.action(i).center();
        let orig = q.original.clone().unwrap_or_else(|| self.p.clone());
        let t = orig.last;
        let n = orig.pages.get(&t).map(|p| p.ink.len()).unwrap_or(0);
        // White shirts in the midfield broadcast shot at 4.80 seconds.
        let shot = 48 * SEC / 10;
        let [a, b, c] = [[0.35267, 0.51935], [0.60231, 0.64491], [0.63308, 0.44849]]
            .map(|pos| point(canvas, pos));
        let rail_bottom = |fraction: f32| pos2(w - pane + 14. + fraction * (pane - 28.), h - 34.);
        match q.test {
            0 => {
                self.sheet = Sheet::None;
                self.mode(Mode::Video);
                self.jump(self.p.queue[0]);
                self.p.last = self.t;
                self.choose(Tool::Pass);
                q.original = Some(self.p.clone());
                #[cfg(windows)]
                q.check("tray registered", self.tray);
                #[cfg(target_os = "macos")]
                q.check(
                    "macOS keeps Dock access without a Windows tray",
                    !self.tray && !tray::available(),
                );
                q.check("local ONNX results", !self.raw.is_empty())
            }
            1 => q.drag(point(canvas, [0.24, 0.72]), point(canvas, [0.45, 0.51])),
            2 => {
                q.check(
                    "pointer drag creates a pass",
                    self.page().is_some_and(|p| p.ink.len() == n + 1),
                );
                q.click(pos2(w - pane - 277., h - tl - bar / 2.))
            }
            3 => {
                q.check(
                    "undo restores geometry",
                    self.page().is_some_and(|p| p.ink.len() == n),
                );
                q.key(Key::Num2)
            }
            4 => {
                q.check(
                    "shot hotkey",
                    self.p.events.len() == orig.events.len() + 1
                        && self.p.events.last().unwrap().kind == "shot",
                );
                q.click(pos2(w / 2., top / 2.))
            }
            5 => {
                q.check("tactical board tab", self.board());
                if let Some(token) = self.page().and_then(|p| p.tokens.first()) {
                    let a = point(canvas, token.plan);
                    q.drag(a, a + vec2(51., -29.))
                }
            }
            6 => {
                q.check(
                    "drag plan copy preserves real position",
                    self.page()
                        .and_then(|p| p.tokens.first())
                        .is_some_and(|tok| {
                            tok.plan != tok.home && orig.pages[&t].tokens[0].home == tok.home
                        }),
                );
                q.click(pos2(26., h - bar - 20.))
            }
            7 => {
                q.check("settings from bottom dock", self.sheet == Sheet::Settings);
                self.sheet = Sheet::None;
                self.mode(Mode::Video);
                q.key(Key::Period)
            }
            8 => {
                q.check("frame forward", self.t > t);
                q.key(Key::Comma)
            }
            9 => {
                q.check("frame backward", self.t == t);
                q.key(Key::Space)
            }
            10 => {
                q.check("video playing", self.run.is_some());
                q.key(Key::Space)
            }
            11 => {
                q.check(
                    "video paused at a new timestamp",
                    self.run.is_none() && self.t > t,
                );
                self.p = orig;
                self.seek(t);
                self.changed();
            }
            12 => {
                q.check("video starts in static mode", !self.dynamic_drawing());
                q.click(rail.top(2).center());
            }
            13 => {
                q.check(
                    "identify tool on left opens candidates",
                    self.detect && self.detail,
                );
                q.click(act(0))
            }
            14 => {
                q.check(
                    &format!("Nano on demo frame: {} candidates", self.raw.len()),
                    // Both HD video paths must retain the candidate count and player coverage.
                    self.detect
                        && !self.detail
                        && self.raw.len() == 20
                        && [[0.630659, 0.647653], [0.408513, 0.728092]]
                            .iter()
                            .all(|&p| self.raw.iter().any(|b| b.inside(p))),
                );
                q.click(act(0))
            }
            15 => {
                q.check(
                    &format!("Medium on same frame: {} candidates", self.raw.len()),
                    self.detect && self.detail && self.raw.len() == 25,
                );
                q.check(
                    "quality persisted",
                    std::fs::read(root().join("settings.json"))
                        .ok()
                        .and_then(|v| serde_json::from_slice::<Prefs>(&v).ok())
                        .is_some_and(|p| p.detail),
                );
                self.mode(Mode::Review);
            }
            16 => {
                let a = pos2(w - 135., top + 161.);
                q.drag(a, a + vec2(0., 77.))
            }
            17 => {
                q.check(
                    "drag changes presentation order",
                    self.p.queue[1] == orig.queue[0] && self.p.queue[0] == orig.queue[1],
                );
                self.p = orig;
                self.jump(self.p.queue[0]);
            }
            18 => {
                self.p.queue.truncate(2);
                for e in &mut self.p.events {
                    e.start = e.t - 3 * SEC / 10;
                    e.end = e.t + 3 * SEC / 10;
                }
                self.present();
                q.check(
                    "presentation begins at clip start",
                    self.run.is_some_and(|r| r.at == t - 3 * SEC / 10),
                );
            }
            19 => {
                q.check(
                    "presentation pauses on annotation",
                    self.run.is_none() && self.t == t,
                );
                if self.run.is_some() {
                    self.pause()
                }
                q.key(Key::Space)
            }
            20 => q.check(
                "presentation resumes",
                self.run.is_some() || self.active == Some(self.p.queue[1]),
            ),
            21 => {
                q.check(
                    "presentation advances to next clip",
                    self.active == Some(self.p.queue[1]) && self.run.is_none(),
                );
                self.p = orig;
                self.focus = false;
                self.mode(Mode::Video);
                self.jump(self.p.queue[0]);
                self.changed();
            }
            22 => {
                q.click(rail.top(2).center());
            }
            23 => {
                q.check("sidebar identification ready", self.detect);
                q.check(
                    "auto is the initial tracking duration",
                    self.length == Length::Auto,
                );
                self.length = Length::Fixed(5);
                q.click(motion);
                q.actions.push_back(vec![]);
                for p in [
                    [0.630659, 0.647653],
                    [0.408513, 0.728092],
                    [0.348705, 0.534932],
                ] {
                    q.click(point(canvas, p))
                }
            }
            24 => {
                q.check(
                    "switch to dynamic reuses the detected players",
                    self.dynamic_drawing() && self.detect,
                );
                q.check(
                    "three detected players use circle actions",
                    self.circles.indices().len() == 3,
                );
                // The stage handles the third tap after the dock has rendered.
                // Let the new triangle action replace the duration picker before
                // pressing it. On slower renderers the previous frame still has two rings.
                q.actions.push_back(vec![]);
                q.click(act(1));
            }
            25 => {
                let len = self.p.regions.last().map_or(0, |r| r.frames.len());
                q.check(
                    &format!(
                        "three selected people followed for {len} frames ({:?})",
                        self.message.as_ref().map(|m| m.0.as_str())
                    ),
                    len == 125,
                );
                self.seek(t + 2 * SEC)
            }
            26 => {
                q.check(
                    "dynamic vertices after seek",
                    self.p.region_at(self.t).is_some()
                        && self.p.region_at(t) != self.p.region_at(self.t),
                );
                q.check("dynamic PNG geometry", self.p.region_ink(self.t).len() == 4);
                self.undo(false);
                q.check("undo dynamic region", self.p.regions.is_empty());
                self.undo(true);
                q.check("redo dynamic region", self.p.region_at(t).is_some());
            }
            27 => {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                let path = q.dir.join("coaching.mp4");
                let result = self.export_to(5, path);
                q.check("lesson MP4 started", result.is_ok());
            }
            28 => {
                let path = q.dir.join("coaching.mp4");
                let duration = std::thread::spawn(move || Video::new(&path).map(|v| v.info.dur))
                    .join()
                    .unwrap();
                q.check(
                    &format!("five seconds with a two second annotation hold {duration:?}"),
                    duration.is_ok_and(|d| (d - 7 * SEC).abs() < SEC / 20),
                );
                self.seek(t);
            }
            29 => self.detect(),
            30 => {
                q.click(point(canvas, [0.630659, 0.647653]));
                q.actions.push_back(vec![]);
                q.click(act(0));
            }
            31 => {
                q.check(
                    "single follow layered with triangle",
                    self.p.regions.len() == 2
                        && self.p.region_ink(t).iter().any(|s| s.tool == Tool::Target),
                );
                self.detect()
            }
            32 => {
                for p in [[0.408513, 0.728092], [0.348705, 0.534932]] {
                    q.click(point(canvas, p))
                }
            }
            33 => {
                q.check(
                    "two connected targets picked",
                    self.circles.indices().len() == 2,
                );
                q.click(act(0))
            }
            34 => {
                q.check(
                    "three independent dynamic layers",
                    self.p.regions.len() == 3 && self.p.region_ink(t).len() == 8,
                );
                self.seek(t + SEC)
            }
            35 => {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            36 => self.dialog(Sheet::Out),
            37 => {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            38 => self.sheet = Sheet::None,
            39 => {
                if let Some((_, points)) = self.p.region_at(self.t) {
                    let at = point(canvas, points[0]);
                    q.drag(at, at + vec2(22., 11.));
                }
            }
            40 => {
                q.check(
                    "drag corrects the selected layer",
                    self.p
                        .regions
                        .last()
                        .is_some_and(|r| r.anchors.contains(&(self.t, 0))),
                );
                self.undo(false);
                q.check(
                    "undo preserves raw track",
                    self.p.regions.last().is_some_and(|r| r.anchors.is_empty()),
                );
                self.layer = Some(1);
            }
            41 => {
                q.click(act(1));
            }
            42 => {
                q.check(
                    "ring to spotlight without retracking",
                    self.p
                        .region_ink(self.t)
                        .iter()
                        .any(|s| s.tool == Tool::Spotlight),
                );
                let source = self.p.source.clone();
                self.unlinked = true;
                let _ = self.relink(ctx, source);
            }
            43 => {
                q.check(
                    "relink the same source by fingerprint",
                    !self.unlinked && self.decoder.is_some(),
                );
                self.p = orig;
                self.seek(shot);
                self.message = None;
                self.zoom = 1.;
                self.pan = Vec2::ZERO;
                self.changed();
                q.key(Key::C);
            }
            44 => {
                q.check(
                    "circle tool ready on unmarked shot",
                    self.t == shot && self.tool == Tool::Ring && self.page().is_none(),
                );
                q.click(a);
            }
            45 => {
                q.check(
                    "one tap selects a ring without opening detection",
                    self.circles.indices() == [0] && !self.detect && !self.thinking,
                );
            }
            46 => ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default())),
            47 => {
                q.click(b);
                q.click(c);
            }
            48 => {
                q.check(
                    "three taps select three circles",
                    self.circles.indices() == [0, 1, 2],
                );
                q.click(b);
            }
            49 => {
                q.check(
                    "retap deselects without duplicate ink",
                    self.circles.indices() == [0, 2]
                        && self.page().is_some_and(|page| page.ink.len() == 3),
                );
                q.click(b)
            }
            50 => {
                q.check(
                    "retap appends in click order",
                    self.circles.indices() == [0, 2, 1],
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            51 => q.key(Key::Escape),
            52 => {
                q.check(
                    "finish leaves static circles intact",
                    self.circles.indices().is_empty()
                        && self.page().is_some_and(|page| page.ink.len() == 3),
                );
                q.key(Key::A);
                q.click(a)
            }
            53 => {
                q.check(
                    "existing circle can be selected again",
                    self.circles.indices() == [0],
                );
                q.check(
                    "static pen hotkey leaves dynamic mode",
                    !self.dynamic_drawing(),
                );
                q.click(motion);
                q.actions.push_back(vec![]);
                q.click(dynamic.action(2).center());
            }
            54 => {
                q.check(
                    "select all existing circles in drawing order",
                    self.circles.indices() == [0, 1, 2],
                );
                q.click(act(1));
            }
            55 => {
                let count = self.p.regions.last().map_or(0, |layer| layer.frames.len());
                q.check(
                    &format!("circle to triangle tracked {count} frames"),
                    count == 125 && self.p.region_ink(shot).len() == 4,
                );
                q.check(
                    "converted circles leave no duplicates",
                    self.page().is_some_and(|p| p.ink.is_empty())
                        && self.circles.indices().is_empty(),
                );
                let expected = [[0.35267, 0.51935], [0.60231, 0.64491], [0.63308, 0.44849]];
                q.check(
                    "three feet match the selected shirts",
                    self.p.region_at(shot).is_some_and(|(_, pts)| {
                        pts.len() == 3
                            && pts.iter().zip(expected).all(|(p, c)| {
                                (p[0] - c[0]).abs() < 0.021 && (p[1] - c[1]).abs() < 0.065
                            })
                    }),
                );
                self.hold_seconds = 0;
                self.range = [Some(shot), Some(shot + 5 * SEC)];
                q.check(
                    "export circle triangle",
                    self.export_to(5, q.dir.join("circle-follow.mp4")).is_ok(),
                );
            }
            56 => {
                self.seek(shot + SEC);
                self.message = None;
                self.range = [None, None];
            }
            57 => {
                q.check(
                    "circle vertices move with playback position",
                    self.p.region_ink(self.t).len() == 4
                        && self.p.region_at(shot) != self.p.region_at(self.t),
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            58 => self.seek(shot),
            59 => {
                self.undo(false);
                q.check(
                    "one undo restores all selected source rings",
                    self.circles.indices() == [0, 1, 2]
                        && self.page().is_some_and(|p| p.ink.len() == 3)
                        && self.p.regions.is_empty(),
                );
                self.undo(true);
                q.check(
                    "one redo restores the tracked polygon",
                    self.p.region_ink(shot).len() == 4 && self.circles.indices().is_empty(),
                );
                self.undo(false);
            }
            60 => q.click(still),
            61 => {
                q.check(
                    "static tab keeps all three rings in order",
                    !self.dynamic_drawing() && self.circles.indices() == [0, 1, 2],
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                q.click(act(1));
            }
            62 => {
                q.check(
                    "choose static drawing without tracking",
                    !self.dynamic_drawing() && !self.circle_busy(),
                );
                q.check(
                    "instant static triangle",
                    self.page()
                        .is_some_and(|p| p.ink.len() == 4 && p.ink[3].tool == Tool::Poly)
                        && self.p.regions.is_empty(),
                );
                self.undo(false);
                q.click(motion);
                q.actions.push_back(vec![]);
                q.click(c);
            }
            63 => {
                q.check(
                    "dynamic tab keeps the undo selection",
                    self.dynamic_drawing() && self.page().is_some_and(|p| p.ink.len() == 3),
                );
                q.check(
                    "keep two selected circles",
                    self.circles.indices() == [0, 1],
                );
                // The unselected third ring adds the select-all button.
                q.click(act(0));
            }
            64 => {
                q.check(
                    "direct dynamic line leaves third circle",
                    self.p.regions.last().is_some_and(|r| {
                        r.line && r.frames.len() == 125 && r.frames[0].1.len() == 2
                    }) && self.page().is_some_and(|p| p.ink.len() == 1),
                );
                q.key(Key::C);
                q.click(c);
            }
            65 => {
                q.check(
                    "remaining ring is selectable",
                    self.circles.indices() == [0],
                );
                q.click(act(0));
                q.key(Key::Space);
            }
            66 => {
                q.check(
                    "space during matching queues playback after tracking",
                    self.run.is_some(),
                );
                q.check(
                    "single circle follows alongside line",
                    self.p.regions.len() == 2
                        && self
                            .p
                            .region_ink(shot)
                            .iter()
                            .any(|s| s.tool == Tool::Target),
                );
                self.seek(shot + SEC);
            }
            67 => {
                q.check(
                    "empty-pitch test frame ready before drawing",
                    self.t == shot + SEC && self.ready(),
                );
                q.key(Key::C);
                q.click(point(canvas, [0.20, 0.82]));
                q.actions.push_back(vec![]);
                q.click(act(0))
            }
            68 => {
                q.check(
                    &format!("empty circle cannot consume ink or another layer (time={}, rings={:?}, layers={}, ink={:?})",self.t,self.circles.indices(),self.p.regions.len(),self.page().map(|p|p.ink.len())),
                    self.t == shot + SEC
                        && self.circles.indices() == [0]
                        && self.p.regions.len() == 2
                        && self.page().is_some_and(|p| p.ink.len() == 1),
                );
                // A cached empty-pitch lookup can fail before Esc is even delivered.
                // Move to the blue midfielder, then cancel a real tracking job.
                q.drag(point(canvas, [0.20, 0.82]), point(canvas, [0.408, 0.743]));
                q.actions.push_back(vec![]);
                q.click(act(0));
                q.key(Key::Escape);
            }
            69 => {
                q.check(
                    "cancel on the midfielder keeps source rings and both prior layers",
                    self.circles.indices() == [0]
                        && !self.circle_busy()
                        && self.page().is_some_and(|p| {
                            p.ink.len() == 1
                                && (matchframe::circles::center(&p.ink[0])[0] - 0.408).abs() < 0.01
                        })
                        && self.p.regions.len() == 2,
                );
                self.seek(shot);
            }
            70 => {
                q.check(
                    "seek drops stale circle selection",
                    self.circles.indices().is_empty() && self.p.regions.len() == 2,
                );
                self.p = orig.clone();
                self.choose(Tool::Ring);
                q.drag(a - vec2(24., 10.), a + vec2(24., 10.));
            }
            71 => {
                q.check(
                    "dragged ellipse joins selection",
                    self.circles.indices() == [0],
                );
                q.drag(a, b);
            }
            72 => {
                q.check(
                    "drag adjusts the existing circle without duplicating",
                    self.page().is_some_and(|p| {
                        p.ink.len() == 1
                            && point(canvas, matchframe::circles::center(&p.ink[0])).distance(b)
                                < 2.
                    }),
                );
                q.click(c);
            }
            73 => {
                q.key(Key::Delete);
            }
            74 => {
                q.check(
                    "deleting the last mark retains the previous selection",
                    self.circles.indices() == [0] && self.page().is_some_and(|p| p.ink.len() == 1),
                );
                // Inject two UI test records into this disposable profile only.
                // They test review interactions, never detector accuracy.
                self.p = orig;
                self.mode(Mode::Video);
                self.filter.clear();
                self.search = false;
                let samples =
                    [(4, "shot"), (12, "goal")].map(|(sec, kind)| matchframe::spotting::Spot {
                        t: sec * SEC,
                        kind: kind.into(),
                        score: 0.75,
                        scoreboard: false,
                    });
                let ids = matchframe::spotting::insert(&mut self.p, &samples);
                q.check(
                    "injected metadata creates two candidate cards",
                    ids.len() == 2,
                );
                if ids.len() != 2 {
                    return true;
                }
                for e in self.p.events.iter_mut().filter(|e| ids.contains(&e.id)) {
                    e.start = e.t - SEC;
                    e.end = e.t + SEC / 2;
                    e.title = format!("待确认 · 测试{}", e.action);
                }
                self.set_clip_filter(ClipFilter::Pending);
                self.jump(self.p.next - 2);
            }
            75 => {
                q.check(
                    "pending filter excludes manual clips",
                    self.batch().len() == 2,
                );
                q.check(
                    "background thumbnail does not move playhead",
                    self.t == 4 * SEC
                        && self.thumbs.contains_key(&(4 * SEC))
                        && self.thumbs.contains_key(&(12 * SEC)),
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            76 => q.click(rail_bottom(0.13)),
            77 => q.check(
                "candidate preview starts from in point",
                self.run.is_some_and(|r| r.at == 3 * SEC) && self.clips.preview == self.active,
            ),
            78 => {
                q.check(
                    "preview stops and returns to key moment",
                    self.run.is_none() && self.t == 4 * SEC && self.clips.preview.is_none(),
                );
                q.click(rail_bottom(0.5));
            }
            79 => {
                q.check(
                    "approval advances to next pending candidate",
                    self.t == 12 * SEC
                        && self.batch() == vec![self.p.next - 1]
                        && self
                            .p
                            .event(self.p.next - 2)
                            .is_some_and(|e| !matchframe::spotting::is_pending(e)),
                );
                let bh = if h - top < 720. { 34. } else { 39. };
                q.click(pos2(
                    w - pane + 14. + (pane - 38.) / 6.,
                    top + 197. + 2. * bh,
                ));
            }
            80 => {
                q.check(
                    "goal chip narrows the classified MP4 batch",
                    self.clips.filter.action("goal") && self.batch() == vec![self.p.next - 1],
                );
                q.click(rail_bottom(0.87));
            }
            81 => {
                q.check(
                    "rejection removes only the candidate",
                    self.p.events.len() == orig.events.len() + 1
                        && self.p.queue == orig.queue
                        && self.p.rejected.len() == orig.rejected.len() + 1
                        && self.batch().is_empty(),
                );
                self.undo(false);
                q.check(
                    "undo restores rejected candidate",
                    self.batch() == vec![self.p.next - 1]
                        && self.p.rejected.len() == orig.rejected.len()
                        && self
                            .p
                            .event(self.p.next - 1)
                            .is_some_and(matchframe::spotting::is_pending),
                );
                let parent = q.dir.join("classification-ui-test-only");
                q.check(
                    "filtered MP4 export starts",
                    std::fs::create_dir(&parent).is_ok()
                        && self.export_to(analysis::BATCH, parent).is_ok(),
                );
            }
            82 => {
                let valid = self.last_file.as_ref().is_some_and(|dir| {
                    let Ok(index) = std::fs::read_to_string(dir.join("片段索引.csv")) else {
                        return false;
                    };
                    let Some(row) = index.lines().nth(1) else {
                        return false;
                    };
                    let Some(file) = row.split(',').next() else {
                        return false;
                    };
                    // Media Foundation readers own an MTA, unlike the shell's UI thread.
                    let path = dir.join(file);
                    let decoded = std::thread::spawn(move || -> Result<Tick> {
                        let mut video = Video::new(&path)?;
                        video.at(0)?;
                        Ok(video.info.dur)
                    }).join();
                    index.lines().count() == 2
                        && file.starts_with("进球/")
                        && row.contains("待确认")
                        && !dir.join("射门").exists()
                        && matches!(decoded, Ok(Ok(duration)) if (duration - 3 * SEC / 2).abs() < SEC / 10)
                });
                q.check(
                    "classified folder contains one readable clip and a matching review state",
                    valid,
                );
                self.p = orig;
                self.clips = Default::default();
                self.motion = false;
                self.active = None;
                self.seek(t);
                self.changed();
                self.message = None;
            }
            // Use the actual installed model and complete media fixture. This is a
            // pipeline check; the fixture need not contain a goal or a shot.
            83 => q.click(pos2(w - 89., top + 26.)),
            84 => {
                let measured = self.clips.last_scan.as_deref();
                q.check(
                    &format!(
                        "full analysis action completed via bundled model {:?}",
                        measured.or_else(|| self.message.as_ref().map(|m| m.0.as_str()))
                    ),
                    measured.is_some(),
                );
                q.check(
                    "real model results validated without changing manual work",
                    self.p.validate().is_ok()
                        && self.p.queue == orig.queue
                        && self.p.events.len() >= orig.events.len()
                        && self.p.events.iter().zip(&orig.events).all(|(a, b)| {
                            a.id == b.id && a.t == b.t && a.kind == b.kind && a.title == b.title
                        })
                        && self.p.events.iter().skip(orig.events.len()).all(|e| {
                            matchframe::spotting::is_pending(e)
                                && matches!(e.kind.as_str(), "goal" | "shot")
                        }),
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            85 => {
                self.p = orig;
                self.clips = Default::default();
                self.motion = false;
                self.active = None;
                self.seek(t);
                self.changed();
                self.choose(Tool::Select);
            }
            86 => q.click(rail.bottom(1).center()),
            87 => {
                q.check(
                    "left dock hides drawing without clearing it",
                    self.hide && self.page().is_some_and(|p| p.ink.len() == n),
                );
                q.click(rail.bottom(1).center())
            }
            88 => {
                q.check("left dock restores drawing", !self.hide);
                q.click(rail.more().center())
            }
            89 => {
                q.check(
                    "drawing menu opens from left dock",
                    self.sheet == Sheet::Tools,
                );
                self.sheet = Sheet::None;
                q.actions.push_back(vec![]);
                q.click(pos2(w - 28., top + 26.));
            }
            90 => {
                q.check(
                    "additional event menu stays separate from drawing tools",
                    self.sheet == Sheet::None && ctx.memory(|m| m.any_popup_open()),
                );
                ctx.memory_mut(|m| m.close_popup());
                q.click(pos2(w / 2., top / 2.))
            }
            91 => {
                q.check(
                    "board uses video timeline space",
                    self.board() && canvas.bottom() > h - tl - bar,
                );
                let x = w - pane;
                let left = if x < 845. { 14. } else { (x - 348.) * 0.5 };
                q.click(pos2(left + 44., h - bar * 0.5))
            }
            92 => {
                q.check("initial positions from the board transport", !self.plan);
                let x = w - pane;
                let left = if x < 845. { 14. } else { (x - 348.) * 0.5 };
                q.click(pos2(left + 228., h - bar * 0.5))
            }
            93 => {
                q.check(
                    "one board control starts the run",
                    self.plan && self.anime.is_some(),
                );
                self.mode(Mode::Video);
                self.seek(shot);
                self.motion = true;
                self.choose(Tool::Ring);
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(900., 560.)));
            }
            94 => {
                q.click(a);
                q.click(b);
                q.click(c);
            }
            95 => {
                q.check(
                    &format!(
                        "compact console keeps the three player selection ({} x {}, {:?})",
                        w,
                        h,
                        self.circles.indices()
                    ),
                    self.circles.indices().len() == 3 && w <= 905. && h <= 565.,
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            96 => {
                q.click(still);
                q.actions.push_back(vec![]);
                q.click(c);
            }
            97 => {
                q.check(
                    "compact static mode keeps two selected players",
                    !self.dynamic_drawing() && self.circles.indices() == [0, 1],
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                q.click(act(0));
            }
            98 => {
                q.check(
                    "static link is ink on this frame only",
                    self.p.regions.is_empty()
                        && !self.circle_busy()
                        && self
                            .page()
                            .is_some_and(|p| p.ink.len() == 4 && p.ink[3].tool == Tool::Line),
                );
                q.click(act(0));
            }
            99 => {
                q.check(
                    "static line pen is on the left dock",
                    self.tool == Tool::Line,
                );
                q.drag(point(canvas, [0.21, 0.69]), point(canvas, [0.35, 0.81]));
            }
            100 => {
                q.check(
                    "dragging the static line pen draws directly",
                    self.page()
                        .is_some_and(|p| p.ink.len() == 5 && p.ink[4].tool == Tool::Line),
                );
                q.click(motion);
                q.actions.push_back(vec![]);
                q.click(a);
            }
            101 => {
                q.check(
                    "dynamic mode arms the circle tool and keeps both static lines",
                    self.dynamic_drawing()
                        && self.tool == Tool::Ring
                        && self.circles.indices() == [0]
                        && self.page().is_some_and(|p| p.ink.len() == 5),
                );
                q.click(act(1));
            }
            102 => {
                let lengths = [3 as Tick, 5, 10, 0]
                    .map(|sec| ctx.data(|d| d.get_temp::<Rect>(eg::Id::new(("qa-seconds", sec)))));
                q.check(
                    "dynamic timing offers Auto, 3, 5 and 10 seconds with 5 selected",
                    self.length == Length::Fixed(5) && lengths.iter().all(Option::is_some),
                );
                q.check(
                    "duration options fit on one line inside the compact dock",
                    lengths.iter().all(|opt| {
                        opt.is_some_and(|r| {
                            bounds.contains_rect(r) && r.height() <= 30. && r.width() >= 43.
                        })
                    }),
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                if let Some(row) = lengths[0] {
                    q.click(row.center());
                }
            }
            103 => {
                q.check(
                    "changing duration keeps the selected ring",
                    self.length == Length::Fixed(3) && self.circles.indices() == [0],
                );
                q.click(act(0));
                q.click(still);
            }
            104 => {
                q.check(
                    "switching to static cancels matching without consuming the selected ring",
                    !self.dynamic_drawing()
                        && !self.circle_busy()
                        && self.circles.indices() == [0]
                        && self.p.regions.is_empty()
                        && self.page().is_some_and(|p| p.ink.len() == 5),
                );
                // Two unselected rings make Select all the first action.
                q.click(act(1));
            }
            105 => {
                q.check(
                    "static single ring finishes without a tracking job",
                    !self.circle_busy()
                        && self.circles.indices().is_empty()
                        && self.p.regions.is_empty()
                        && self.page().is_some_and(|p| p.ink.len() == 5),
                );
                self.p = orig;
                self.mode(Mode::Video);
                self.seek(t);
                self.changed();
                self.show_settings();
            }
            106 => q.control(ctx, "lang-en"),
            107 => {
                q.check(
                    "language preview immediately changes the UI",
                    language::language() == Language::En && self.prefs.language == Language::Zh,
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            108 => q.control(ctx, "tab-match"),
            109 => {
                q.check("match options group", self.settings_tab == 1);
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            110 => q.control(ctx, "tab-clips"),
            111 => {
                q.check("clip options group", self.settings_tab == 2);
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            112 => q.control(ctx, "prefs-save"),
            113 => {
                let loaded = std::fs::read(root().join("settings.json"))
                    .ok()
                    .and_then(|p| serde_json::from_slice::<Prefs>(&p).ok());
                q.check(
                    "English survives settings reload and preserves event names",
                    loaded.is_some_and(|p| p.language == Language::En)
                        && self.sheet == Sheet::None
                        && self
                            .p
                            .actions
                            .iter()
                            .zip(orig.actions.iter())
                            .all(|(a, b)| a.name == b.name),
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            114 => q.click(pos2(210., top / 2.)),
            115 => {
                q.check(
                    "project launcher opens from title",
                    self.sheet == Sheet::Open,
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            116 => {
                self.sheet = Sheet::None;
                self.show_settings();
            }
            117 => q.control(ctx, "lang-tw"),
            118 => {
                q.check("traditional preview", language::language() == Language::Tw);
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            119 => q.key(Key::Escape),
            120 => {
                q.check(
                    "escape discards unsaved language",
                    self.sheet == Sheet::None && self.prefs.language == Language::En,
                );
                self.show_settings()
            }
            121 => q.control(ctx, "lang-zh"),
            122 => q.control(ctx, "prefs-save"),
            123 => {
                q.check(
                    "save restores simplified Chinese",
                    self.prefs.language == Language::Zh,
                );
                q.click(pos2(w - 123., top / 2.));
            }
            124 => {
                q.check(
                    "support heart opens a local dialog",
                    self.sheet == Sheet::Support,
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            125 => {
                self.sheet = Sheet::None;
                self.dialog(Sheet::Open);
            }
            126 => ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default())),
            127 => {
                self.sheet = Sheet::None;
                self.seek(6 * SEC);
                self.p.regions.clear();
                self.p.pages.remove(&(6 * SEC));
                self.motion = true;
                self.length = Length::Fixed(3);
                self.choose(Tool::Ring);
            }
            128 => {
                q.click(point(canvas, [0.630659, 0.647653]));
                q.actions.push_back(vec![]);
                q.click(act(0));
            }
            129 => {
                q.check(
                    "fixed 3 second layer on the timeline",
                    self.p.regions.last().is_some_and(|r| r.frames.len() == 75),
                );
                q.trim(ctx, 1, -47.);
            }
            130 => {
                q.check(
                    "right handle shortens measured samples",
                    self.p
                        .regions
                        .last()
                        .is_some_and(|r| r.end() < 8 * SEC + SEC / 2 && r.frames.len() == 75),
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            131 => q.trim(ctx, 0, 20.),
            132 => {
                q.check(
                    "left handle advances to a measured frame",
                    self.p
                        .regions
                        .last()
                        .is_some_and(|r| r.start() > 6 * SEC && self.t == r.start()),
                );
                self.undo(false);
                self.undo(false);
                q.check(
                    "two undo actions recover all samples",
                    self.p
                        .regions
                        .last()
                        .is_some_and(|r| r.window.is_none() && r.frames.len() == 75),
                );
            }
            133 => q.trim(ctx, 1, 55.),
            134 => {
                let frames = self.p.regions.last().map_or(0, |r| r.frames.len());
                q.check(
                    &format!("drag past measured end tracks new frames ({frames})"),
                    frames > 75 && self.p.validate().is_ok(),
                );
                self.undo(false);
                q.check(
                    "undo extension",
                    self.p.regions.last().is_some_and(|r| r.frames.len() == 75),
                );
                self.p = orig;
                self.mode(Mode::Video);
                self.seek(t);
                self.changed();
            }
            135 => self.show_settings(),
            136 => q.control(ctx, "tab-updates"),
            137 => {
                q.check(
                    "updates tab and safe defaults",
                    self.settings_tab == 3
                        && self.prefs.updates.check
                        && !self.prefs.updates.auto
                        && !self.prefs.updates.beta,
                );
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            138 => q.control(ctx, "updates-beta"),
            139 => {
                q.check(
                    "Beta remains a draft",
                    self.prefs_draft.updates.beta && !self.prefs.updates.beta,
                );
                q.control(ctx, "updates-check")
            }
            140 => {
                q.check(
                    "checking can be disabled",
                    !self.prefs_draft.updates.check && !self.prefs_draft.updates.auto,
                );
                q.control(ctx, "prefs-save");
            }
            141 => {
                let saved = std::fs::read(root().join("settings.json"))
                    .ok()
                    .and_then(|p| serde_json::from_slice::<Prefs>(&p).ok());
                q.check(
                    "saved update policy survives reload",
                    saved.is_some_and(|v| v.updates.beta && !v.updates.check && !v.updates.auto),
                );
                return true;
            }
            _ => return true,
        }
        q.test += 1;
        false
    }
}
