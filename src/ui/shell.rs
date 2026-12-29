use super::*;
pub(super) struct Console {
    pub(super) head: f32,
    pub(super) dock: f32,
    pub(super) pane: f32,
    pub(super) bar: f32,
    pub(super) track: f32,
}
impl Console {
    pub(super) fn new(w: f32, h: f32) -> Self {
        let small = h < 800.;
        Self {
            head: if small { 48. } else { 54. },
            dock: if small { 70. } else { 76. },
            pane: if w < 1110. {
                254.
            } else {
                (w * 0.214).clamp(275., 320.)
            },
            bar: if small { 44. } else { 50. },
            track: if small { 102. } else { 116. },
        }
    }
}

impl Coach {
    pub(super) fn workspace(&mut self, ctx: &eg::Context) {
        CentralPanel::default()
            .frame(eg::Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let w = r.width();
                let h = r.height();
                let Console {
                    head,
                    dock,
                    pane,
                    bar,
                    track,
                } = Console::new(w, h);
                if self.focus {
                    self.stage(ui, rect(0., 0., w, h - bar));
                    self.transport(ui, rect(0., h - bar, w, bar));
                    return;
                }
                self.header(ui, rect(0., 0., w, head));
                if self.empty() {
                    self.landing(ui, rect(0., head, w, h - head));
                    return;
                }
                let track = if self.board() { 0. } else { track };
                let body = h - head - bar - track;
                let dw = if self.cal.is_some() { 0. } else { dock };
                if dw > 0. {
                    self.dock(ui, rect(0., head, dock, body))
                }
                self.stage(ui, rect(dw, head, w - pane - dw, body));
                self.transport(ui, rect(0., h - track - bar, w - pane, bar));
                if track > 0. {
                    self.timeline(ui, rect(0., h - track, w - pane, track));
                }
                self.rail(ui, rect(w - pane, head, pane, h - head));
            });
    }
    fn header(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        bg(&p, r, 0., PANEL);
        rule(&p, r.left_bottom(), r.right_bottom());
        let w = r.width();
        let y = r.center().y;
        let top = y - 17.;
        let compact = w < 1140.;
        for (x0, x1, y0, y1) in [(21., 30., -2., -11.), (44., 36., 2., 11.)] {
            p.add(eg::Shape::line(
                vec![pos2(x0, y + y0), pos2(x0, y + y1), pos2(x1, y + y1)],
                Stroke::new(2_f32, MINT),
            ));
        }
        p.add(eg::Shape::line(
            vec![
                pos2(23., y + 8.),
                pos2(31., y - 2.),
                pos2(36., y + 2.),
                pos2(43., y - 7.),
            ],
            Stroke::new(2.1_f32, MINT),
        ));
        p.circle_filled(pos2(23., y + 8.), 2.7, MINT);
        p.circle_filled(pos2(43., y - 7.), 2.7, MINT);
        text(
            &p,
            pos2(55., y),
            Align2::LEFT_CENTER,
            "MatchFrame",
            18.5,
            WHITE,
        );
        let menu = if self.empty() {
            tr("打开录像").to_string()
        } else {
            cut(&self.p.name, if compact { 5 } else { 11 })
        };
        let mw = if compact { 118. } else { 204. };
        let r1 = rect(165., top, mw, 34.);
        let name = hitbox(ui, r1, "project")
            .on_hover_text(localize("打开录像或工程　Ctrl O").into_owned());
        if name.hovered() {
            bg(&p, r1, 5., MID)
        }
        icon(&p, r1.left_center() + vec2(12., 0.), '\u{e8b7}', 14., DIM);
        raw_text(
            &p,
            r1.left_center() + vec2(26., 0.),
            Align2::LEFT_CENTER,
            menu,
            13.,
            WHITE,
        );
        icon(&p, r1.right_center() - vec2(12., 0.), '\u{e70d}', 10., DIM);
        if name.clicked() {
            self.dialog(Sheet::Open)
        }
        let tw = if compact { 94. } else { 109. };
        for (i, (mode, s, g)) in [
            (Mode::Video, "复盘台", '\u{e8b2}'),
            (Mode::Board, "战术板", '\u{e8a0}'),
            (Mode::Review, "讲评", '\u{e714}'),
        ]
        .into_iter()
        .enumerate()
        {
            let x = w / 2. + (i as f32 - 1.) * tw;
            let a = rect(x - tw / 2., 0., tw, r.height());
            let resp = hitbox(ui, a, s);
            let on = self.mode == mode;
            let c = if on {
                MINT
            } else if resp.hovered() {
                WHITE
            } else {
                DIM
            };
            let caption = tr(s);
            let fs = if compact { 13. } else { 14. };
            let width = p
                .layout_no_wrap(caption.to_string(), FontId::proportional(fs), c)
                .size()
                .x;
            let badge = i == 2 && !self.p.queue.is_empty();
            let left = x - (width + 20. + if badge { 25. } else { 0. }) / 2.;
            icon(&p, pos2(left + 7., y), g, 14., c);
            text(&p, pos2(left + 20., y), Align2::LEFT_CENTER, caption, fs, c);
            if badge {
                let profile = left + width + 25.;
                bg(&p, rect(profile, y - 9., 20., 18.), 5., MID);
                text(
                    &p,
                    pos2(profile + 10., y),
                    Align2::CENTER_CENTER,
                    self.p.queue.len(),
                    11.,
                    DIM,
                )
            }
            if on {
                bg(&p, rect(x - 37., r.bottom() - 3., 74., 3.), 1., MINT)
            }
            if resp.clicked() {
                if self.empty() {
                    if mode == Mode::Board {
                        self.board_only(ui.ctx())
                    } else {
                        self.dialog(Sheet::Open)
                    }
                } else {
                    self.mode(mode)
                }
            }
        }
        if !compact && !self.empty() {
            let t = if self.unlinked {
                "待关联"
            } else if self.dirty {
                "保存中"
            } else {
                "已保存"
            };
            p.circle_filled(
                pos2(w - 268., y),
                3.,
                if self.unlinked || self.dirty {
                    GOLD
                } else {
                    MINT
                },
            );
            text(
                &p,
                pos2(w - 235., y),
                Align2::CENTER_CENTER,
                t,
                11.5,
                if self.unlinked { GOLD } else { DIM },
            )
        }
        if support::heart(
            ui,
            rect(w - 141., top, 36., 34.),
            self.sheet == Sheet::Support,
        )
        .clicked()
        {
            self.dialog(Sheet::Support);
        }
        if glyph(
            ui,
            rect(w - 184., top, 32., 34.),
            '\u{e765}',
            "快捷键　F1",
            false,
        )
        .clicked()
        {
            self.dialog(Sheet::Keys)
        }
        if self.empty()
            && glyph(
                ui,
                rect(w - 94., top, 28., 34.),
                '\u{e713}',
                "比赛设置",
                false,
            )
            .clicked()
        {
            self.show_settings()
        }
        if self.empty() {
            return;
        }
        let export = button(ui, rect(w - 93., top, 78., 34.), "", 1);
        export.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr("导出")));
        if export.clicked() {
            self.dialog(Sheet::Out)
        }
        icon(&p, pos2(w - 76., y), '\u{e896}', 14., INK);
        text(
            &p,
            pos2(w - 46., y),
            Align2::CENTER_CENTER,
            "导出",
            12.5,
            INK,
        );
    }
    fn landing(&mut self, ui: &mut Ui, r: Rect) {
        let c = r.center();
        let p = ui.painter().clone();
        let x = c.x;
        let y = c.y - 72.;
        icon(&p, pos2(x, y - 60.), '\u{e8b7}', 49., MINT);
        if button(ui, rect(x - 91., y, 182., 44.), "打开比赛录像", 1).clicked() {
            if let Some(f) = files().pick_file() {
                self.open(ui.ctx(), f)
            }
        }
        text(
            &p,
            pos2(x, y + 68.),
            Align2::CENTER_CENTER,
            "拖入录像或工程",
            14.,
            DIM,
        );
        if button(ui, rect(x - 132., y + 98., 125., 34.), "空白战术板", 3).clicked() {
            self.board_only(ui.ctx())
        }
        if button(
            ui,
            rect(x + 6., y + 98., 125., 34.),
            if resource("fixtures/coach.mfcase").exists() {
                "示例比赛"
            } else {
                "打开工程"
            },
            3,
        )
        .clicked()
        {
            if resource("fixtures/coach.mfcase").exists() {
                self.demo(ui.ctx())
            } else {
                self.dialog(Sheet::Open)
            }
        }
        for (i, rec) in self.recent.clone().into_iter().take(3).enumerate() {
            if button(
                ui,
                rect(x - 162., y + 153. + i as f32 * 32., 324., 31.),
                &format!("{}　{}", cut(&rec.title, 16), stamp(rec.t)),
                0,
            )
            .clicked()
            {
                self.open(ui.ctx(), rec.path)
            }
        }
    }
    fn transport(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        bg(&p, r, 0., PANEL);
        rule(&p, r.left_top(), r.right_top());
        let y = r.center().y;
        let x = r.right();
        let small = r.width() < 845.;
        let cell = |a: f32| rect(a - 16., y - 16., 32., 32.);
        if self.board() {
            let left = if small { 14. } else { (x - 348.) * 0.5 };
            if !small {
                text(
                    &p,
                    pos2(22., y),
                    Align2::LEFT_CENTER,
                    if self.page().is_some_and(|p| p.pairs.len() == 4) {
                        "定格投影"
                    } else {
                        "站位示意"
                    },
                    13.,
                    DIM,
                );
            }
            bg(&p, rect(left, y - 18., 174., 36.), 7., BG);
            for (i, label) in ["初始站位", "跑位方案"].into_iter().enumerate() {
                let plan = i == 1;
                if button(
                    ui,
                    rect(left + 2. + i as f32 * 86., y - 16., 84., 32.),
                    label,
                    if self.plan == plan { 2 } else { 0 },
                )
                .clicked()
                {
                    self.anime = None;
                    self.plan = plan;
                }
            }
            if button(
                ui,
                rect(left + 187., y - 16., 82., 32.),
                if self.anime.is_some() {
                    "停止"
                } else {
                    "　推演"
                },
                1,
            )
            .on_hover_text(tr("推演跑位　空格"))
            .clicked()
            {
                self.play()
            }
            if self.anime.is_none() {
                icon(&p, pos2(left + 204., y), '\u{e768}', 12., INK);
            }
            if button(ui, rect(left + 275., y - 16., 64., 32.), "复位", 0)
                .on_hover_text(tr("还原初始站位，可撤销"))
                .clicked()
                && self
                    .page()
                    .is_some_and(|p| p.tokens.iter().any(|t| t.plan != t.home))
            {
                self.before_draw();
                self.anime = None;
                for t in &mut self.page_mut().tokens {
                    t.plan = t.home
                }
            }
            if glyph(ui, cell(x - 106.), '\u{e7a7}', "撤销　Ctrl Z", false).clicked() {
                self.undo(false)
            }
            if glyph(ui, cell(x - 70.), '\u{e7a6}', "重做　Ctrl Y", false).clicked() {
                self.undo(true)
            }
            if glyph(ui, cell(x - 26.), '\u{e740}', "专注　F", self.focus).clicked() {
                self.focus = !self.focus;
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::Fullscreen(self.focus))
            }
            return;
        }
        if !small
            && glyph(
                ui,
                cell(28.),
                '\u{e892}',
                if self.mode == Mode::Review {
                    "上一段　←"
                } else {
                    "后退五秒　←"
                },
                false,
            )
            .clicked()
        {
            self.skip(-1)
        }
        let center = if small { 63. } else { 109. };
        if glyph(ui, cell(center - 39.), '\u{e100}', "上一帧　，", false).clicked() {
            self.step(-1)
        }
        if glyph(ui, cell(center + 39.), '\u{e101}', "下一帧　。", false).clicked() {
            self.step(1)
        }
        if !small
            && glyph(
                ui,
                cell(189.),
                '\u{e893}',
                if self.mode == Mode::Review {
                    "下一段　→"
                } else {
                    "前进五秒　→"
                },
                false,
            )
            .clicked()
        {
            self.skip(1)
        }
        let pos = pos2(center, y);
        p.circle_filled(pos, 18., MINT);
        if self.run.is_some() || self.anime.is_some() {
            icon(&p, pos, '\u{e769}', 15., INK)
        } else {
            p.add(eg::Shape::convex_polygon(
                vec![
                    pos + vec2(-4.5, -7.),
                    pos + vec2(7., 0.),
                    pos + vec2(-4.5, 7.),
                ],
                INK,
                Stroke::NONE,
            ));
        }
        if hitbox(ui, cell(center), "play")
            .on_hover_text(tr("播放／暂停　空格"))
            .clicked()
        {
            self.play()
        }
        let clock = if small {
            precise(self.t)
        } else {
            format!("{}  /  {}", precise(self.t), stamp(self.p.info.dur))
        };
        p.text(
            pos2(center + if small { 65. } else { 108. }, y),
            Align2::LEFT_CENTER,
            clock,
            FontId::monospace(14.),
            MINT,
        );
        for x0 in [x - 309., x - 222.] {
            rule(&p, pos2(x0, y - 10.), pos2(x0, y + 10.));
        }
        if glyph(ui, cell(x - 277.), '\u{e7a7}', "撤销　Ctrl Z", false).clicked() {
            self.undo(false)
        }
        if glyph(ui, cell(x - 243.), '\u{e7a6}', "重做　Ctrl Y", false).clicked() {
            self.undo(true)
        }
        if button(
            ui,
            rect(
                x - if self.p.info.audio { 219. } else { 185. },
                y - 16.,
                52.,
                32.,
            ),
            &format!("{}×", self.rate),
            0,
        )
        .clicked()
        {
            self.speed()
        }
        if self.p.info.audio
            && glyph(
                ui,
                cell(x - 146.),
                if self.mute { '\u{e74f}' } else { '\u{e767}' },
                "静音",
                false,
            )
            .clicked()
        {
            self.volume()
        }
        self.freeze_button(ui, x, y);
        if glyph(ui, cell(x - 26.), '\u{e740}', "专注　F", self.focus).clicked() {
            self.focus = !self.focus;
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Fullscreen(self.focus))
        }
    }

    fn timeline(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        bg(&p, r, 0., BASE);
        rule(&p, r.left_top(), r.right_top());
        let y = r.top() + 18.;
        let right = r.right();
        icon(&p, pos2(25., y), '\u{e8c6}', 14., DIM);
        let mut x = 40.;
        for i in 0..2 {
            let s = self.range[i].map(precise).unwrap_or_else(|| {
                if i == 0 {
                    "I　起点".into()
                } else {
                    "O　终点".into()
                }
            });
            let w = if self.range[i].is_some() { 103. } else { 72. };
            if button(
                ui,
                rect(x, y - 13., w, 27.),
                &s,
                if self.range[i].is_some() { 2 } else { 3 },
            )
            .on_hover_text(tr(if i == 0 {
                "将当前画面设为片段开头"
            } else {
                "将当前画面设为片段结尾"
            }))
            .clicked()
            {
                self.cut(i)
            }
            x += w + 4.;
        }
        if self.range[0].is_some() && self.range[1].is_some() {
            if button(ui, rect(x, y - 13., 76., 27.), "存片段", 2).clicked() {
                self.mark(SELECTION)
            }
            x += 82.;
        }
        if self.range != [None, None]
            && glyph(ui, rect(x, y - 12., 26., 25.), '\u{e711}', "重选", false).clicked()
        {
            self.range = [None, None]
        }
        bg(&p, rect(right - 114., y - 15., 104., 31.), 7., BG);
        if button(
            ui,
            rect(right - 111., y - 13., 47., 27.),
            "全场",
            if self.short { 0 } else { 2 },
        )
        .clicked()
        {
            self.short = false
        }
        if button(
            ui,
            rect(right - 60., y - 13., 47., 27.),
            "片段",
            if self.short { 2 } else { 0 },
        )
        .clicked()
        {
            self.short = true
        }
        self.duration_lane(
            ui,
            rect(
                x + if self.range == [None, None] { 8. } else { 38. },
                y - 14.,
                right - 132. - x - if self.range == [None, None] { 8. } else { 38. },
                28.,
            ),
        );
        let track = rect(16., r.top() + 40., r.width() - 32., r.height() - 48.);
        let dur = self.p.info.dur;
        let span = if self.short {
            (self.bounds().map(|(a, b)| (b - a) * 2).unwrap_or(24 * SEC)).min(dur)
        } else {
            dur
        };
        let mid = self.bounds().map(|(a, b)| (a + b) / 2).unwrap_or(self.t);
        let base = if self.short {
            (mid - span / 2).clamp(0, dur - span)
        } else {
            0
        };
        let pos = |t: Tick| track.left() + ((t - base) as f32 / span as f32) * track.width();
        let time = |x: f32| {
            (base
                + (((x - track.left()) / track.width()).clamp(0., 1.) as f64 * span as f64) as i64)
                .clamp(0, dur - 1)
        };
        let step = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200, 1800, 3600]
            .into_iter()
            .find(|i| pos(base + *i * SEC) - pos(base) > 74.)
            .unwrap_or(3600)
            * SEC;
        let y = track.top();
        let mut i = (base * 5 / step) * step / 5;
        while i <= base + span {
            let a = pos(i);
            if track.x_range().contains(a) {
                if i % step == 0 {
                    p.text(
                        pos2(a.min(right - 54.), y),
                        Align2::LEFT_TOP,
                        stamp(i),
                        FontId::monospace(10.5),
                        DIM,
                    );
                }
                rule(
                    &p,
                    pos2(a, y + 14.),
                    pos2(a, y + if i % step == 0 { 21. } else { 17. }),
                )
            }
            i += step / 5
        }
        let bar = rect(
            track.left(),
            track.bottom() - (track.height() - 40.).clamp(12., 19.),
            track.width(),
            (track.height() - 40.).clamp(12., 19.),
        );
        bg(&p, bar, 4., MID);
        let mut spans = Vec::new();
        for e in &self.p.events {
            if self.mode == Mode::Video && !self.clips.filter.matches(e, &self.filter) {
                continue;
            }
            let c = self.accent(&e.kind);
            let seg = Rect::from_min_max(
                pos2(pos(e.start), bar.top()),
                pos2(pos(e.end), bar.bottom()),
            )
            .intersect(bar);
            if seg.is_positive() {
                bg(
                    &p,
                    seg,
                    2.,
                    c.gamma_multiply(if self.active == Some(e.id) {
                        0.40
                    } else {
                        0.14
                    }),
                )
            }
            let x = pos(e.t);
            if x >= track.left() && x <= track.right() {
                spans.push((x, e.id, c, e.action.as_str()))
            }
        }
        for region in &self.p.regions {
            let start = region.start();
            let left = pos(start).max(bar.left());
            let right = pos(region.end()).min(bar.right());
            if left < right {
                bg(
                    &p,
                    rect(left, bar.bottom() - 4., right - left, 3.),
                    1.,
                    MINT,
                )
            }
        }
        for (&t, page) in &self.p.pages {
            if page.ink.is_empty() && page.tokens.is_empty() && page.board.is_empty() {
                continue;
            }
            let x = pos(t);
            if track.x_range().contains(x) {
                p.circle_filled(pos2(x, bar.center().y), 3., GOLD);
            }
        }
        let resp = ui
            .interact(track, ui.id().with("scrub"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::PointingHand);
        let centers: Vec<_> = spans.iter().map(|s| s.0).collect();
        let boxes = timeline_labels(
            &centers,
            spans.iter().position(|s| Some(s.1) == self.active),
            track,
            bar.top(),
        );
        let mut jump = None;
        for (k, b, wide) in boxes {
            let (_, id, c, s) = spans[k];
            let on = self.active == Some(id);
            if wide {
                bg(&p, b, 4., if on { c } else { MID });
                if !on {
                    bg(&p, rect(b.left(), b.top() + 2., 3., b.height() - 4.), 1., c);
                }
                text(
                    &p,
                    b.center(),
                    Align2::CENTER_CENTER,
                    cut(s, 4),
                    11.,
                    if on { INK } else { WHITE },
                );
            } else {
                bg(&p, b.shrink2(vec2(1., 2.)), 1., c);
            }
            if hitbox(ui, b, &format!("t{id}"))
                .on_hover_text(tr(s))
                .clicked()
            {
                jump = Some(id);
            }
        }
        if jump.is_none() && (resp.clicked() || resp.dragged()) && self.cal.is_none() {
            if let Some(at) = resp.interact_pointer_pos() {
                let t = time(at.x);
                if resp.clicked() && at.y >= bar.top() {
                    if let Some((&t0, _)) = self
                        .p
                        .pages
                        .iter()
                        .min_by_key(|(tt, _)| (**tt - t).abs())
                        .filter(|(tt, _)| (pos(**tt) - at.x).abs() < 8.)
                    {
                        self.seek(t0)
                    } else {
                        self.seek(t)
                    }
                } else {
                    self.seek(t)
                }
                self.active = None;
            }
        }
        if let Some(id) = jump {
            self.jump(id)
        }
        let (a, b) = match self.range {
            [Some(a), Some(b)] => (Some(a), Some(b)),
            [None, None] => self
                .bounds()
                .map(|(a, b)| (Some(a), Some(b)))
                .unwrap_or((None, None)),
            _ => (self.range[0], self.range[1]),
        };
        for (i, v) in [a, b].into_iter().enumerate() {
            if let Some(t) = v {
                let x = pos(t);
                if !track.x_range().contains(x) {
                    continue;
                }
                bg(&p, rect(x - 1.5, bar.top(), 3., bar.height()), 1., GOLD);
                let g = ui
                    .interact(
                        rect(x - 5., bar.top(), 10., bar.height()),
                        ui.id().with(("trim", i)),
                        Sense::drag(),
                    )
                    .on_hover_cursor(CursorIcon::ResizeHorizontal);
                if g.dragged() {
                    if let Some(pt) = g.interact_pointer_pos() {
                        self.range = [a, b];
                        self.range[i] = Some(if i == 0 {
                            time(pt.x).min(b.unwrap_or(dur) - 1).max(0)
                        } else {
                            time(pt.x).max(a.unwrap_or(0) + 1).min(dur)
                        });
                    }
                }
            }
        }
        let x = pos(self.t);
        if track.x_range().contains(x) {
            p.line_segment(
                [pos2(x, y + 13.), pos2(x, bar.bottom())],
                Stroke::new(1.7_f32, WHITE),
            );
            bg(&p, rect(x - 5., y + 11., 10., 6.), 2., WHITE)
        }
    }
    fn accent(&self, kind: &str) -> C {
        if kind == "goal" {
            return GOLD;
        }
        DOTS[self
            .p
            .actions
            .iter()
            .position(|a| a.key == kind)
            .unwrap_or(4)
            .min(4)]
    }
    fn rail(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        bg(&p, r, 0., RAIL);
        rule(&p, r.left_top(), r.left_bottom());
        let area = r.shrink2(vec2(14., 0.));
        let x = area.left();
        let w = area.width();
        let mut y = r.top() + 13.;
        let show = self.mode == Mode::Review;
        let board = self.board();
        if !show && !board {
            text(
                &p,
                pos2(x + 2., y + 14.),
                Align2::LEFT_CENTER,
                "快捷标记",
                15.,
                WHITE,
            );
            self.scan_button(ui, area.right() - 33., y);
            let more = glyph(
                ui,
                rect(area.right() - 27., y, 26., 27.),
                '\u{e710}',
                "标记其他事件",
                false,
            );
            let popup = ui.id().with("event-tags");
            if more.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup));
            }
            eg::popup_below_widget(
                ui,
                popup,
                &more,
                eg::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    ui.set_min_width(105.);
                    for i in 4..self.p.actions.len() {
                        if ui
                            .selectable_label(false, tr(&self.p.actions[i].name))
                            .clicked()
                        {
                            self.mark(i)
                        }
                    }
                },
            );
            y += 36.;
            let bw = (w - 8.) / 2.;
            let bh = if r.height() < 720. { 34. } else { 39. };
            for (i, &dot) in DOTS.iter().take(4).enumerate() {
                let a = rect(
                    x + (i % 2) as f32 * (bw + 8.),
                    y + (i / 2) as f32 * (bh + 7.),
                    bw,
                    bh,
                );
                let z = hitbox(ui, a, "tag");
                bg(&p, a, 6., if z.hovered() { EDGE } else { MID });
                p.circle_filled(a.left_center() + vec2(13., 0.), 3.8, dot);
                text(
                    &p,
                    a.left_center() + vec2(24., 0.),
                    Align2::LEFT_CENTER,
                    cut(&self.p.actions[i].name, 4),
                    13.,
                    WHITE,
                );
                text(
                    &p,
                    a.right_center() - vec2(14., 0.),
                    Align2::CENTER_CENTER,
                    i + 1,
                    12.,
                    DIM,
                );
                if z.clicked() {
                    self.mark(i)
                }
            }
            y += 2. * bh + 14.;
            self.tag_row(ui, x, y, w);
            y += 36.;
            rule(&p, pos2(r.left(), y), pos2(r.right(), y));
            y += 10.;
        } else if board {
            text(
                &p,
                pos2(x, y + 11.),
                Align2::LEFT_CENTER,
                "场上对象",
                15.,
                WHITE,
            );
            let calibrated = self.page().is_some_and(|p| p.pairs.len() == 4);
            if button(
                ui,
                rect(area.right() - 85., y - 3., 85., 28.),
                if calibrated {
                    "重新校准"
                } else {
                    "四点校准"
                },
                if calibrated { 2 } else { 3 },
            )
            .clicked()
            {
                if self.frame.is_some() && self.ready() {
                    self.cal = Some(Calibration {
                        pairs: vec![],
                        pending: None,
                    });
                    self.pause()
                } else {
                    self.say("请先打开录像并停在目标帧")
                }
            }
            y += 35.;
            for i in 0..3 {
                let a = rect(x + i as f32 * (w + 5.) / 3., y, (w - 10.) / 3., 32.);
                if button(ui, a, ["＋ 蓝队", "＋ 红队", "＋ 球"][i], 3).clicked() {
                    self.add_man(i)
                }
            }
            y += 41.;
            let count = self.page().map(|p| p.tokens.len()).unwrap_or(0);
            text(
                &p,
                pos2(x, y + 12.),
                Align2::LEFT_CENTER,
                format!("{count} 个对象"),
                12.,
                DIM,
            );
            if button(ui, rect(area.right() - 105., y, 105., 26.), "摆放阵型", 0).clicked() {
                self.formation()
            }
            y += 38.;
            rule(&p, pos2(x, y), pos2(x + w, y));
            y += 9.;
        }
        if self.clips.filter == ClipFilter::Pending
            && !self.p.events.iter().any(matchframe::spotting::is_pending)
        {
            self.set_clip_filter(ClipFilter::All);
        }
        let ids = if show {
            self.review_ids()
        } else {
            self.visible_clips()
        };
        let ordered = show && self.bookmarked() && self.coach.group.unassigned();
        text(
            &p,
            pos2(x, y + 15.),
            Align2::LEFT_CENTER,
            format!(
                "{}  {}",
                if show { "讲评顺序" } else { "比赛片段" },
                ids.len()
            ),
            15.,
            WHITE,
        );
        if show && !self.p.queue.is_empty() {
            for (i, label) in ["全部", "书签"].iter().enumerate() {
                let on = self.bookmarked() == (i == 1);
                if button(
                    ui,
                    rect(area.right() - 104. + 52. * i as f32, y, 50., 29.),
                    label,
                    if on { 2 } else { 0 },
                )
                .clicked()
                {
                    self.coach.all_clips = i == 0;
                    self.open_review_group();
                }
            }
        }
        if !show {
            if glyph(
                ui,
                rect(area.right() - 60., y, 29., 29.),
                '\u{e721}',
                "搜索　Ctrl F",
                self.search,
            )
            .clicked()
            {
                self.search = !self.search;
                self.filter.clear();
            }
            let a = rect(area.right() - 29., y, 29., 29.);
            let f = glyph(
                ui,
                a,
                '\u{e71c}',
                "按动作筛选",
                self.clips.filter != ClipFilter::All,
            );
            let id = ui.id().with("filter");
            if f.clicked() {
                ui.memory_mut(|m| m.toggle_popup(id))
            }
            eg::popup_below_widget(ui, id, &f, eg::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_min_width(110.);
                let mut selected = None;
                if ui
                    .selectable_label(self.clips.filter == ClipFilter::All, tr("全部动作"))
                    .clicked()
                {
                    selected = Some(ClipFilter::All)
                }
                for a in &self.p.actions {
                    if ui
                        .selectable_label(self.clips.filter.action(&a.key), tr(&a.name))
                        .clicked()
                    {
                        selected = Some(ClipFilter::Action(a.key.clone()))
                    }
                }
                for (a, b) in [("freeze", "定格"), ("clip", "片段")] {
                    if ui
                        .selectable_label(self.clips.filter.action(a), tr(b))
                        .clicked()
                    {
                        selected = Some(ClipFilter::Action(a.into()))
                    }
                }
                if let Some(filter) = selected {
                    self.set_clip_filter(filter);
                }
            });
        }
        y += 38.;
        y += self.group_rows(ui, x, y, w);
        y += self.category_row(ui, x, y, w);
        if self.search && !show {
            if ui
                .put(
                    rect(x, y, w, 31.),
                    TextEdit::singleline(&mut self.filter).hint_text(tr("动作、球队、号码或备注")),
                )
                .changed()
            {
                self.marked.clear();
            }
            y += 37.;
        }
        if !self.marked.is_empty() && !show {
            let actions = if self.p.sport_id == "football" {
                3.
            } else {
                2.
            };
            let part = w / actions;
            if actions == 3. {
                self.move_marked(ui, rect(x + part, y, part - 3., 29.));
            }
            if button(ui, rect(x, y, part - 3., 29.), "批量加入", 2).clicked() {
                self.before();
                for i in &ids {
                    if self.marked.contains(i) && !self.p.queue.contains(i) {
                        self.p.queue.push(*i)
                    }
                }
                self.marked.clear()
            }
            if button(ui, rect(x + w - part, y, part, 29.), "删除所选", 3).clicked() {
                self.before();
                analysis::remove_clips(
                    &mut self.p,
                    &self.marked.iter().copied().collect::<Vec<_>>(),
                );
                self.marked.clear();
                self.active = None
            }
            y += 37.;
        }
        let top = y;
        let decision = !show
            && !board
            && self
                .current()
                .is_some_and(|e| matchframe::spotting::is_pending(e) && ids.contains(&e.id));
        let footer = board
            || decision
            || if show {
                !ids.is_empty()
            } else {
                !self.p.queue.is_empty()
            };
        let bott = r.bottom() - if footer { 66. } else { 4. };
        if ids.is_empty() {
            text(
                &p,
                pos2(r.center().x, top + 39.),
                Align2::CENTER_CENTER,
                if show && self.p.events.is_empty() {
                    "先在复盘台标记片段"
                } else if self.p.events.is_empty() {
                    "尚未标记片段"
                } else {
                    "没有匹配的片段"
                },
                13.,
                DIM,
            )
        }
        let bounds = rect(x - 6., top, w + 12., (bott - top - 4.).max(1.));
        ui.scope_builder(UiBuilder::new().max_rect(bounds), |ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt(if show { "order" } else { "clips" })
                .show(ui, |ui| {
                    for (idx, &id) in ids.iter().enumerate() {
                        let (a, _) = ui.allocate_exact_size(
                            vec2(
                                ui.available_width(),
                                if r.height() > 710. { 76. } else { 66. },
                            ),
                            Sense::hover(),
                        );
                        if self.clips.reveal == Some(id) {
                            ui.scroll_to_rect(a, Some(Align::Center));
                            self.clips.reveal = None;
                        }
                        if !ui.is_rect_visible(a) {
                            continue;
                        }
                        let Some(e) = self.p.event(id).cloned() else {
                            continue;
                        };
                        let p = ui.painter().clone();
                        let on = self.active == Some(id);
                        let chosen = self.marked.contains(&id);
                        let right = if ordered { 63. } else { 35. };
                        let slot = Rect::from_min_max(a.min, a.max - vec2(right, 0.));
                        let b = ui
                            .interact(
                                slot,
                                ui.id().with(("event", id)),
                                if ordered {
                                    Sense::click_and_drag()
                                } else {
                                    Sense::click()
                                },
                            )
                            .on_hover_cursor(if ordered {
                                CursorIcon::Grab
                            } else {
                                CursorIcon::PointingHand
                            })
                            .on_hover_text(
                                localize(if ordered {
                                    "点击回看，拖动排序"
                                } else if show {
                                    "点击回看，再次点击编辑"
                                } else {
                                    "点击回看，再次点击编辑　·　Ctrl 多选"
                                })
                                .into_owned(),
                            );
                        if ordered && (b.dragged() || b.drag_stopped()) {
                            let stride = a.height() + ui.spacing().item_spacing.y;
                            let delta = ui
                                .ctx()
                                .pointer_latest_pos()
                                .map(|p| ((p.y - a.center().y) / stride).round() as isize)
                                .unwrap_or(0);
                            let to =
                                (idx as isize + delta).clamp(0, ids.len() as isize - 1) as usize;
                            if b.drag_stopped() && idx != to {
                                self.before();
                                let picked = self.p.queue.remove(idx);
                                self.p.queue.insert(to, picked);
                            } else if b.dragged() {
                                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                let y = if to > idx { a.bottom() } else { a.top() }
                                    + (to as f32 - idx as f32) * stride;
                                ui.ctx()
                                    .layer_painter(LayerId::new(
                                        Order::Tooltip,
                                        ui.id().with("drop"),
                                    ))
                                    .with_clip_rect(bounds)
                                    .line_segment(
                                        [pos2(a.left(), y), pos2(a.right(), y)],
                                        Stroke::new(2_f32, MINT),
                                    );
                            }
                        }
                        bg(
                            &p,
                            a,
                            7.,
                            if on || chosen {
                                SEL
                            } else if b.hovered() {
                                MID
                            } else {
                                RAIL
                            },
                        );
                        if on {
                            bg(
                                &p,
                                rect(a.left(), a.top() + 9., 3., a.height() - 18.),
                                1.,
                                MINT,
                            )
                        }
                        if chosen {
                            edge(&p, a, 6., MINT)
                        }
                        let tw = (a.width() * 0.285).clamp(52., 89.);
                        let pic = Rect::from_center_size(
                            pos2(a.left() + 9. + tw * 0.5, a.center().y),
                            vec2(tw, tw * 0.625),
                        );
                        self.card_thumbnail(ui.ctx(), &e);
                        if let Some(im) = self.thumbs.get(&e.t) {
                            p.image(im.id(), pic, rect(0., 0., 1., 1.), WHITE);
                        } else {
                            bg(&p, pic, 4., MID)
                        }
                        let (media, color) = if let Some(s) = e.freeze() {
                            (format!("{} {s}s", tr("定格")), MINT)
                        } else {
                            (tr("视频").to_owned(), WHITE)
                        };
                        let badge = rect(
                            pic.left(),
                            pic.top(),
                            if media.is_ascii() {
                                (media.len() as f32 * 5.7 + 8.).min(tw)
                            } else if e.freeze().is_some() {
                                51.
                            } else {
                                31.
                            },
                            15.,
                        );
                        bg(&p, badge, 2., C::from_black_alpha(205));
                        raw_text(&p, badge.center(), Align2::CENTER_CENTER, media, 10., color);
                        let t = stamp(e.t);
                        let size = 6.3 * t.len() as f32 + 5.;
                        bg(
                            &p,
                            rect(pic.right() - size - 1., pic.bottom() - 15., size, 14.),
                            2.,
                            C::from_black_alpha(208),
                        );
                        p.text(
                            pic.right_bottom() - vec2(3., 2.),
                            Align2::RIGHT_BOTTOM,
                            t,
                            FontId::monospace(10.5),
                            WHITE,
                        );
                        let dx = pic.right() + 10.;
                        let tx = (slot.right() - dx).max(20.);
                        let label = p.with_clip_rect(
                            Rect::from_min_max(pos2(dx - 1., a.top()), slot.max)
                                .intersect(p.clip_rect()),
                        );
                        let pending = matchframe::spotting::is_pending(&e);
                        let title = if pending {
                            e.title.strip_prefix("待确认 · ").unwrap_or(&e.title)
                        } else {
                            &e.title
                        };
                        let title = if title == e.action && !e.kind.starts_with("custom_") {
                            tr(title)
                        } else {
                            title
                        };
                        let note = e.note.trim();
                        let offset = if note.is_empty() { 0. } else { 8. };
                        let description =
                            if let Some(d) = e.detection.as_ref().filter(|d| d.pending) {
                                format!(
                                    "{} · {}",
                                    tr(if d.source.scoreboard {
                                        "比分变化"
                                    } else {
                                        "画面识别"
                                    }),
                                    tr("待确认")
                                )
                            } else {
                                let mut parts = Vec::new();
                                if !e.group.unassigned() {
                                    parts.push(coaching::group_label(&e.group))
                                }
                                if (parts.is_empty() && e.team.is_empty() && e.player.is_empty())
                                    || e.action != e.title
                                {
                                    if e.action == e.title {
                                        parts.push(format!("{:.1} s", seconds(e.end - e.start)))
                                    } else {
                                        parts.push(tr(&e.action).to_string())
                                    }
                                }
                                if !e.team.is_empty() {
                                    parts.push(e.team.clone())
                                }
                                if !e.player.is_empty() {
                                    parts.push(e.player.clone())
                                }
                                parts.join(" · ")
                            };
                        let b = b.on_hover_text(format!(
                            "{title}\n{description}{}",
                            if note.is_empty() {
                                String::new()
                            } else {
                                format!("\n{note}")
                            }
                        ));
                        if !note.is_empty() {
                            raw_text(
                                &label,
                                pos2(dx, a.center().y + 20.),
                                Align2::LEFT_CENTER,
                                cut(
                                    note.lines().next().unwrap_or(""),
                                    (tx / if note.is_ascii() { 6.5 } else { 12. }) as usize,
                                ),
                                11.5,
                                WHITE,
                            );
                        }
                        raw_text(
                            &label,
                            pos2(dx, a.center().y - 11. - offset),
                            Align2::LEFT_CENTER,
                            cut(
                                title,
                                (tx / if title.is_ascii() { 7.8 } else { 14. }) as usize,
                            ),
                            13.5,
                            WHITE,
                        );
                        label.circle_filled(
                            pos2(dx + 3., a.center().y + 12. - offset * 1.4),
                            3.,
                            self.accent(&e.kind),
                        );
                        raw_text(
                            &label,
                            pos2(dx + 12., a.center().y + 12. - offset * 1.4),
                            Align2::LEFT_CENTER,
                            cut(
                                &description,
                                ((tx - 13.) / if description.is_ascii() { 6. } else { 12. })
                                    as usize,
                            ),
                            if pending { 11. } else { 11.5 },
                            if pending { GOLD } else { DIM },
                        );
                        if b.clicked() {
                            if ui.input(|i| i.modifiers.command) && !show {
                                if !self.marked.remove(&id) {
                                    self.marked.insert(id);
                                }
                            } else if on || b.double_clicked() {
                                self.edit = e;
                                self.dialog(Sheet::Edit)
                            } else {
                                self.jump(id)
                            }
                        }
                        if ordered {
                            for (j, (g, tip)) in [('\u{e70e}', "前移"), ('\u{e70d}', "后移")]
                                .into_iter()
                                .enumerate()
                            {
                                if glyph(
                                    ui,
                                    rect(
                                        a.right() - 61.,
                                        a.center().y - 25. + j as f32 * 25.,
                                        26.,
                                        25.,
                                    ),
                                    g,
                                    tip,
                                    false,
                                )
                                .clicked()
                                {
                                    let to = idx as isize + if j == 0 { -1 } else { 1 };
                                    if to >= 0 && to < ids.len() as isize {
                                        self.before();
                                        self.p.queue.swap(idx, to as usize);
                                    }
                                }
                            }
                        }
                        let saved = self.p.queue.contains(&id);
                        if glyph(
                            ui,
                            rect(a.right() - 33., a.center().y - 16., 30., 32.),
                            if show && self.bookmarked() {
                                '\u{e711}'
                            } else {
                                '\u{e8a4}'
                            },
                            if saved {
                                "移出讲评"
                            } else {
                                "加入讲评"
                            },
                            saved && !(show && self.bookmarked()),
                        )
                        .clicked()
                        {
                            self.toggle_queue(id)
                        }
                    }
                });
        });
        if !footer {
            return;
        }
        rule(&p, pos2(r.left(), bott), pos2(r.right(), bott));
        if !show && !board && self.decision_bar(ui, &ids, x, bott + 13., w) {
            return;
        }
        let title = if show {
            "开始讲评".into()
        } else if board {
            "导出战术图".into()
        } else {
            format!("播放讲评　{}", self.p.queue.len())
        };
        if button(ui, rect(x, bott + 13., w, 39.), &title, 2).clicked() {
            if show {
                self.present()
            } else if board {
                let result = self.export(4);
                self.outcome(result);
            } else {
                self.coach.group = Group::default();
                self.mode(Mode::Review);
                self.present()
            }
        }
    }
}

// Reserve the active label first. Dense neighboring events retain their
// exact time on the scrub bar, with narrow ticks where space permits.
fn timeline_labels(
    xs: &[f32],
    active: Option<usize>,
    track: Rect,
    bar_y: f32,
) -> Vec<(usize, Rect, bool)> {
    let mut indices: Vec<_> = (0..xs.len()).collect();
    indices.sort_unstable_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    let box_at = |i: usize, w: f32| {
        rect(
            (xs[i] - w * 0.5).clamp(track.left(), track.right() - w),
            track.top() + 20.,
            w,
            (bar_y - track.top() - 22.).clamp(14., 23.),
        )
    };
    let selection = active.map(|i| (i, box_at(i, 58.), true));
    let mut placed = Vec::with_capacity(xs.len());
    let mut left = track.left();
    for i in indices {
        if Some(i) == active {
            continue;
        }
        for (w, wide) in [(58., true), (6., false)] {
            let r = box_at(i, w);
            if r.left() >= left && selection.is_none_or(|(_, a, _)| !a.expand(2.).intersects(r)) {
                left = r.right() + 2.;
                placed.push((i, r, wide));
                break;
            }
        }
    }
    placed.extend(selection);
    placed
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_event_keeps_priority_even_at_the_edges_or_in_a_cluster() {
        let track = rect(16., 40., 310., 54.);
        let xs = [153., 16., 30., 86., 149., 150., 318., 326.];
        for active in 0..xs.len() {
            let labels = timeline_labels(&xs, Some(active), track, 80.);
            assert!(labels.iter().any(|(i, _, wide)| *i == active && *wide));
            for (i, (_, r, _)) in labels.iter().enumerate() {
                assert!(track.contains_rect(*r) && r.bottom() < 80.);
                assert!(labels[..i].iter().all(|(_, a, _)| !a.intersects(*r)));
            }
        }
    }
}
