use super::*;
impl Coach {
    pub(super) fn push_line(&mut self, s: Shape) {
        let is_circle = s.tool == Tool::Ring && !self.board();
        if is_circle && self.circles.indices().len() == MAX_PLAYERS {
            self.say("已选 8 人，按 Esc 结束选取后可另起一组");
            return;
        }
        self.before_draw();
        let board = self.board();
        let v = self.page_mut().lines_mut(board);
        v.push(s);
        let index = v.len() - 1;
        if is_circle {
            self.toggle_circle(index);
        } else {
            self.circles.clear();
            self.selected = Some(Pick::Line(index));
        }
        self.retain_still();
    }
    pub(super) fn finish_poly(&mut self) {
        if self.poly.len() >= 3 {
            let mut s = Shape::new(Tool::Poly, self.poly[0], self.poly[1], self.col);
            s.points = std::mem::take(&mut self.poly);
            self.push_line(s)
        }
    }
    pub(super) fn remove_pick(&mut self, item: Pick) {
        self.stop_follow();
        self.before_draw();
        let b = self.board();
        let page = self.page_mut();
        match item {
            Pick::Man(i) => {
                if i < page.tokens.len() {
                    page.tokens.remove(i);
                }
            }
            Pick::Line(i) => {
                let lines = page.lines_mut(b);
                if i < lines.len() {
                    lines.remove(i);
                    if !b {
                        self.circles.removed(i);
                    }
                }
            }
        }
        self.selected = None;
        self.restore_last_circle();
    }
    pub(super) fn recolor(&mut self) {
        if let Some(Pick::Line(i)) = self.selected {
            let (c, b) = (self.col, self.board());
            self.before_draw();
            if let Some(line) = self.page_mut().lines_mut(b).get_mut(i) {
                line.color = c;
            }
        }
    }
    pub(super) fn add_man(&mut self, team: usize) {
        self.before_draw();
        let v = &mut self.page_mut().tokens;
        let n = v.iter().filter(|t| t.team == team).count() + 1;
        let p = if team == 2 {
            [0.5, 0.5]
        } else {
            [
                if team == 0 { 0.35 } else { 0.65 },
                0.15 + 0.095 * ((n - 1) % 8) as f32,
            ]
        };
        v.push(Token::new(
            if team == 2 { "".into() } else { n.to_string() },
            team,
            p,
            None,
        ));
        let i = v.len() - 1;
        self.choose(Tool::Select);
        self.selected = Some(Pick::Man(i));
        self.plan = false
    }
    pub(super) fn formation(&mut self) {
        self.before_draw();
        let tokens = &mut self.page_mut().tokens;
        if !tokens.is_empty() {
            self.say("请在空白战术板摆阵，避免替换已有站位");
            return;
        }
        for team in 0..2 {
            for (i, (x, y)) in [
                (0.042, 0.5),
                (0.19, 0.12),
                (0.16, 0.37),
                (0.16, 0.63),
                (0.19, 0.88),
                (0.31, 0.26),
                (0.29, 0.5),
                (0.31, 0.74),
                (0.455, 0.16),
                (0.43, 0.50),
                (0.455, 0.84),
            ]
            .into_iter()
            .enumerate()
            {
                tokens.push(Token::new(
                    (i + 1).to_string(),
                    team,
                    [if team == 0 { x } else { 1. - x }, y],
                    None,
                ))
            }
        }
        tokens.push(Token::new("".into(), 2, [0.5, 0.5], None));
        self.plan = false;
    }
    fn player_dialog(&mut self, i: usize) {
        self.player = self
            .page()
            .and_then(|p| p.tokens.get(i).cloned())
            .map(|t| (i, t));
        if self.player.is_some() {
            self.dialog(Sheet::Player)
        }
    }
    fn token_pos(&self, token: &Token) -> Option<P> {
        if self.board() {
            Some(if self.plan { token.plan } else { token.home })
        } else {
            token.foot
        }
    }
    fn pick(&self, r: Rect, q: Pos2) -> Option<Pick> {
        let page = self.page()?;
        let board = self.board();
        if let Some((i, _)) = page.tokens.iter().enumerate().rev().find(|(_, t)| {
            self.token_pos(t)
                .is_some_and(|pos| point(r, pos).distance(q) < (r.width() * 0.024).max(13.))
                && (!board || page.visible(t))
        }) {
            return Some(Pick::Man(i));
        }
        page.lines(board)
            .iter()
            .rposition(|s| hit(r, s, q))
            .map(Pick::Line)
    }
    fn tapped(&mut self, r: Rect, q: Pos2, double: bool) {
        if self.circle_busy() {
            return;
        }
        let u = bound(unit(r, q));
        let board = self.board();
        if self.detect && !board {
            let loc = self
                .candidates
                .iter()
                .filter(|b| b.inside(u) || point(r, b.foot()).distance(q) < 17.)
                .min_by(|a, b| {
                    point(r, a.foot())
                        .distance_sq(q)
                        .total_cmp(&point(r, b.foot()).distance_sq(q))
                })
                .map(|v| v.foot())
                .unwrap_or(u);
            if let Some(i) = self.circle_hit(r, point(r, loc)) {
                self.toggle_circle(i);
            } else {
                let [x, y] = loc;
                self.push_line(Shape::new(
                    Tool::Ring,
                    [x - 0.018, y - 0.011],
                    [x + 0.018, y + 0.011],
                    self.col,
                ));
            }
            return;
        }
        let picked = self.pick(r, q);
        if !board
            && !self.hide
            && matches!(
                self.tool,
                Tool::Select | Tool::Ring | Tool::Pass | Tool::Run | Tool::Line
            )
        {
            if let Some(i) = self.circle_hit(r, q) {
                if !matches!(self.tool, Tool::Select | Tool::Ring) {
                    self.choose(Tool::Select);
                }
                self.toggle_circle(i);
                return;
            }
            if self.tool == Tool::Select {
                self.circles.clear();
            }
        }
        // Fast taps on different players can share egui's double-click interval.
        // Only the selection/edit tools should consume that gesture as a reset.
        if double && !matches!(self.tool, Tool::Poly | Tool::Ring) {
            if let Some(Pick::Man(i)) = picked {
                self.player_dialog(i);
                return;
            }
            if let Some(Pick::Line(i)) = picked {
                self.choose(Tool::Select);
                self.selected = Some(Pick::Line(i));
                return;
            }
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
            return;
        }
        match self.tool {
            Tool::Select => self.selected = picked,
            Tool::Erase => {
                if let Some(p) = picked {
                    self.remove_pick(p)
                }
            }
            Tool::Text => {
                self.text.clear();
                self.text_pt = u;
                self.dialog(Sheet::Text)
            }
            Tool::Marker => {
                self.before_draw();
                let idx = if board {
                    let page = self.page_mut();
                    let n = page.tokens.len();
                    page.tokens
                        .push(Token::new((n + 1).to_string(), 0, u, None));
                    n
                } else {
                    self.page_mut().add_foot(u, 0, String::new())
                };
                self.retain_still();
                self.selected = Some(Pick::Man(idx));
                self.player_dialog(idx)
            }
            Tool::Ring => self.push_line(Shape::new(
                Tool::Ring,
                [u[0] - 0.031, u[1] - 0.019],
                [u[0] + 0.031, u[1] + 0.019],
                self.col,
            )),
            Tool::Poly => {
                if double || self.poly.len() > 2 && dist(self.poly[0], u) < 0.019 {
                    self.finish_poly()
                } else {
                    self.poly.push(u)
                }
            }
            _ => {
                if let Some(p) = picked {
                    self.selected = Some(p)
                } else {
                    self.selected = None
                }
            }
        }
    }
    fn start_drag(&mut self, r: Rect, q: Pos2, middle: bool) {
        self.pause();
        if self.circle_busy() && !middle {
            return;
        }
        self.drag_start = q;
        if self.detect && !middle {
            return;
        }
        if middle {
            self.drag = Some(Drag::Pan(self.pan));
            return;
        }
        let u = bound(unit(r, q));
        if !self.board()
            && !self.hide
            && !self.detect
            && matches!(self.tool, Tool::Select | Tool::Ring)
        {
            if let Some(i) = self.circle_hit(r, q) {
                let s = self.page().unwrap().ink[i].clone();
                let handle = if q.distance(point(r, s.a)) < 9. {
                    1
                } else if q.distance(point(r, s.b)) < 9. {
                    2
                } else {
                    0
                };
                if !self.circles.indices().contains(&i) {
                    if self.circles.indices().len() == MAX_PLAYERS {
                        return;
                    }
                    self.toggle_circle(i);
                }
                self.selected = Some(Pick::Line(i));
                self.before_draw();
                self.drag = Some(Drag::Edit(i, handle, s));
                return;
            }
        }
        if self.tool == Tool::Select && self.dynamic_drawing() && !self.detect && !self.hide {
            if let Some(idx) = self.active_layer() {
                let layer = &self.p.regions[idx];
                if let Some(sample) = layer.sample(self.t) {
                    if let Some(player) = layer.frames[sample]
                        .1
                        .iter()
                        .position(|&v| point(r, v).distance(q) < 18.)
                    {
                        self.remember_change(Change::tracking(&self.p, self.t));
                        self.drag = Some(Drag::Anchor(idx, player));
                        return;
                    }
                }
            }
        }
        if let Some(Pick::Line(i)) = self.selected {
            if let Some(s) = self
                .page()
                .and_then(|p| p.lines(self.board()).get(i))
                .cloned()
            {
                let mut handle = 0;
                if q.distance(point(r, s.a)) < 11. {
                    handle = 1
                } else if q.distance(point(r, s.b)) < 11. {
                    handle = 2
                } else if is_curve(s.tool) && q.distance(control(r, &s)) < 12. {
                    handle = 3
                }
                if handle > 0 && s.tool != Tool::Poly {
                    self.before_draw();
                    self.drag = Some(Drag::Edit(i, handle, s));
                    return;
                }
            }
        }
        let picked = self.pick(r, q);
        if self.tool == Tool::Select
            || matches!(picked, Some(Pick::Man(_))) && self.board() && self.tool == Tool::Marker
        {
            self.circles.clear();
            self.selected = picked;
            if let Some(p) = picked {
                self.before_draw();
                self.drag = match p {
                    Pick::Man(i) => Some(Drag::Man(i)),
                    Pick::Line(i) => self
                        .page()
                        .and_then(|p| p.lines(self.board()).get(i))
                        .cloned()
                        .map(|s| Drag::Edit(i, 0, s)),
                }
            } else if self.zoom > 1. {
                self.drag = Some(Drag::Pan(self.pan))
            }
        } else if !matches!(
            self.tool,
            Tool::Text | Tool::Erase | Tool::Marker | Tool::Poly
        ) {
            self.detect = false;
            self.selected = None;
            self.drag = Some(Drag::New(Shape::new(self.tool, u, u, self.col)))
        }
    }
    fn dragging(&mut self, r: Rect, q: Pos2, stop: bool) {
        if let Some(Drag::New(s)) = &mut self.drag {
            s.b = bound(unit(r, q));
            if stop {
                if let Some(Drag::New(s)) = self.drag.take() {
                    if q.distance(self.drag_start) > 4. {
                        self.push_line(s);
                    }
                }
            }
            return;
        }
        let Some(d) = self.drag.clone() else { return };
        let u = bound(unit(r, q));
        let board = self.board();
        let plan = self.plan;
        match d {
            Drag::Pan(v) => self.pan = v + (q - self.drag_start),
            Drag::Anchor(idx, player) => {
                if let Some(r) = self.p.regions.get_mut(idx) {
                    Arc::make_mut(r).correct(self.t, player, u)
                }
            }
            Drag::Man(i) => {
                let page = self.page_mut();
                let h = Homography::fit(&page.pairs).ok();
                if let Some(t) = page.tokens.get_mut(i) {
                    if board && plan {
                        t.plan = u
                    } else if board {
                        if t.home == t.plan {
                            t.plan = u
                        }
                        t.home = u;
                        if t.foot.is_some() {
                            t.foot = if page.pairs.len() < 4 {
                                Some(u)
                            } else {
                                Homography::fit(
                                    &page.pairs.iter().map(|&(a, b)| (b, a)).collect::<Vec<_>>(),
                                )
                                .ok()
                                .and_then(|inv| inv.on_field(u))
                            }
                        }
                    } else {
                        t.foot = Some(u);
                        let q = h.and_then(|h| h.on_field(u)).unwrap_or(u);
                        if t.home == t.plan {
                            t.plan = q
                        }
                        t.home = q
                    }
                }
            }
            Drag::Edit(i, k, mut line) => {
                match k {
                    1 => line.a = u,
                    2 => line.b = u,
                    3 => set_bend(r, &mut line, q),
                    _ => {
                        let a = unit(r, self.drag_start);
                        line.shift([u[0] - a[0], u[1] - a[1]])
                    }
                }
                if let Some(dest) = self.page_mut().lines_mut(board).get_mut(i) {
                    *dest = line
                }
            }
            Drag::New(_) => unreachable!(),
        }
        if stop {
            self.drag = None;
            self.changed()
        }
    }
    pub(super) fn stage(&mut self, ui: &mut Ui, outer: Rect) {
        let board = self.board();
        let p = ui.painter().with_clip_rect(outer);
        bg(&p, outer, 0., BG);
        if self.cal.is_some() {
            self.calibration(ui, outer);
            return;
        }
        let f = board.then(|| self.p.field());
        let dims = self.p.info.size();
        let r = if board {
            fit(outer.shrink2(vec2(27., 24.)), {
                let f = f.as_ref().unwrap();
                f.dimensions[0] / f.dimensions[1]
            })
        } else {
            let base = fit(outer, dims[0] as f32 / dims[1].max(1) as f32);
            if let Some(at) = ui.ctx().pointer_hover_pos().filter(|a| outer.contains(*a)) {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.01 {
                    let z = (self.zoom * (scroll * 0.0028).exp()).clamp(1., 4.);
                    self.pan =
                        (at - base.center()) - (at - base.center() - self.pan) * (z / self.zoom);
                    self.zoom = z;
                }
            }
            let slack = ((base.size() * self.zoom - outer.size()) * 0.5).max(Vec2::ZERO);
            self.pan = self.pan.clamp(-slack, slack);
            Rect::from_center_size(base.center() + self.pan, base.size() * self.zoom)
        };
        let resp = ui
            .interact(
                outer.intersect(r.expand(if board { 24. } else { 0. })),
                ui.id().with("canvas"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(if self.tool == Tool::Select {
                CursorIcon::Grab
            } else {
                CursorIcon::Crosshair
            });
        if self.ready() || board && self.unlinked {
            if let Some(at) = resp.interact_pointer_pos() {
                if resp.drag_started() {
                    let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
                    self.start_drag(r, origin, resp.drag_started_by(PointerButton::Middle))
                }
                if resp.dragged() || resp.drag_stopped() {
                    self.dragging(r, at, resp.drag_stopped());
                }
                if resp.clicked() {
                    self.pause();
                    self.tapped(r, at, resp.double_clicked())
                }
                if resp.secondary_clicked() {
                    if self.tool == Tool::Poly {
                        self.finish_poly()
                    } else {
                        self.circles.clear();
                        self.choose(Tool::Select);
                        self.selected = self.pick(r, at);
                        if !board {
                            if let Some(i) = self.circle_hit(r, at) {
                                self.toggle_circle(i);
                            }
                        }
                    }
                }
            }
            if self.drag.is_some() && ui.input(|i| !i.pointer.any_down()) {
                if let Some(q) = ui.ctx().pointer_latest_pos() {
                    self.dragging(r, q, true)
                } else {
                    self.drag = None
                }
            }
        }
        self.last_view = r;
        if !board {
            if let Some(h) = &self.texture {
                p.image(h.id(), r, rect(0., 0., 1., 1.), WHITE);
            } else {
                text(
                    &p,
                    r.center(),
                    Align2::CENTER_CENTER,
                    if self.unlinked {
                        "原片未关联"
                    } else {
                        "读取录像…"
                    },
                    15.,
                    DIM,
                )
            }
        }
        let mut scene = Scene::new(r);
        if let Some(f) = &f {
            scene.pitch(f)
        }
        let amount = if let Some(a) = self.anime {
            let t = (a.elapsed().as_secs_f32() / 2.4).min(1.);
            t * t * (3. - 2. * t)
        } else {
            self.plan as u8 as f32
        };
        if !self.hide {
            if let Some(page) = self.p.pages.get(&self.t) {
                let lines = page.lines(board);
                let edit = match self.drag {
                    Some(Drag::Edit(i, _, _)) if i < lines.len() => Some(i),
                    _ => None,
                };
                if (3..=400).contains(&lines.len())
                    && self.run.is_none()
                    && !matches!(self.drag, Some(Drag::Pan(_)))
                    && !lines.iter().any(|s| s.tool == Tool::Text)
                {
                    scene.guides(page, board, amount);
                    scene.paint(&p);
                    self.ink.paint(&p, r, lines, edit);
                    scene = Scene::new(r);
                    scene.markers(page, board, amount);
                } else {
                    self.ink.clear();
                    scene.page(page, board, amount)
                }
            } else {
                self.ink.clear()
            }
        }
        if !self.hide && !board {
            let mut overlays = self.p.region_ink(self.t);
            if let Some(job) = self.follow.as_ref().filter(|j| j.live) {
                job.track.append_ink(self.t, &mut overlays);
            }
            for s in overlays {
                scene.shape(&s)
            }
        }
        if self.detect && !board {
            scene.candidates(&self.candidates);
        }
        if let Some(Drag::New(s)) = &self.drag {
            if let Some(probe) = self.qa.as_mut().and_then(|q| q.probe.as_mut()) {
                probe.endpoint = Some(point(r, s.b));
            }
            scene.shape(s)
        }
        scene.paint(&p);
        if !self.poly.is_empty() {
            let mut pts: Vec<_> = self.poly.iter().map(|v| point(r, *v)).collect();
            for v in &pts {
                p.circle_filled(*v, 4., MINT);
            }
            if let Some(pos) = ui.ctx().pointer_hover_pos() {
                pts.push(pos)
            }
            p.add(eg::Shape::line(pts, Stroke::new(2_f32, MINT)));
        }
        if self.focus {
            return;
        }
        if !board {
            let base = r.intersect(outer);
            let y = base.top() + 13.;
            if self.p.show_score {
                let s = format!(
                    "{}   {}    {}   {}",
                    self.p.teams[0], self.p.score[0], self.p.score[1], self.p.teams[1]
                );
                let sc = rect(base.left() + 14., y, 173., 31.);
                bg(&p, sc, 6., C::from_black_alpha(183));
                text(&p, sc.center(), Align2::CENTER_CENTER, s, 13., WHITE);
            }
        }
        if !self.hide && self.drag.is_none() {
            if !self.detect
                && (self.circles.indices().is_empty()
                    || self.circles.indices().len() == 1
                        && self.tool == Tool::Select
                        && !self.circle_busy())
            {
                self.handles(ui, r, outer)
            }
            if !board && !self.circles.indices().is_empty() && self.live_horizon().is_none() {
                self.circle_overlay(ui, r, outer);
            }
        }
    }

    fn handles(&mut self, ui: &mut Ui, r: Rect, outer: Rect) {
        let Some(pick) = self.selected else { return };
        let board = self.board();
        let Some(page) = self.page() else { return };
        let p = ui.painter().with_clip_rect(outer);
        let (anchor, n) = match pick {
            Pick::Man(i) => {
                let Some(v) = page.tokens.get(i).and_then(|t| self.token_pos(t)) else {
                    return;
                };
                let q = point(r, v);
                p.circle_stroke(q, (r.width() * 0.025).max(16.), Stroke::new(1.6_f32, MINT));
                (q, 3)
            }
            Pick::Line(i) => {
                let Some(s) = page.lines(board).get(i) else {
                    return;
                };
                let (a, b) = (point(r, s.a), point(r, s.b));
                for q in [a, b] {
                    p.circle_filled(q, 4.7, INK);
                    p.circle_filled(q, 3.3, WHITE);
                }
                if is_curve(s.tool) {
                    let c = control(r, s);
                    p.circle_filled(c, 5., GOLD);
                }
                (a + (b - a) * 0.5, if s.tool == Tool::View { 5 } else { 4 })
            }
        };
        let w = 32. * n as f32;
        let y = if anchor.y - 74. < outer.top() {
            anchor.y + 30.
        } else {
            anchor.y - 71.
        };
        let x = (anchor.x - w * 0.5).clamp(outer.left() + 5., outer.right() - w - 5.);
        bg(&p, rect(x - 4., y - 3., w + 8., 35.), 7., PANEL);
        let b = |i: f32| rect(x + i * 32., y, 31., 29.);
        match pick {
            Pick::Man(i) => {
                if glyph(ui, b(0.), '\u{e70f}', "队色与号码", false).clicked() {
                    self.player_dialog(i)
                }
                if glyph(ui, b(1.), '\u{e8c8}', "复制球员", false).clicked() {
                    self.before_draw();
                    let mut t = self.page_mut().tokens[i].clone();
                    t.foot = if board {
                        None
                    } else {
                        t.foot.map(|a| bound([a[0] + 0.04, a[1]]))
                    };
                    t.home = bound([t.home[0] + 0.05, t.home[1]]);
                    t.plan = t.home;
                    self.page_mut().tokens.push(t);
                }
            }
            Pick::Line(i) => {
                for (idx, (name, tip)) in
                    [("－", "减小线宽"), ("＋", "增加线宽"), ("◐", "调整透明度")]
                        .into_iter()
                        .enumerate()
                {
                    if button(ui, b(idx as f32), name, 0)
                        .on_hover_text(tr(tip))
                        .clicked()
                    {
                        self.before_draw();
                        let s = &mut self.page_mut().lines_mut(board)[i];
                        match idx {
                            0 => s.thick = (s.thick - 1.).max(1.),
                            1 => s.thick = (s.thick + 1.).min(18.),
                            _ => {
                                s.opacity = if s.opacity < 0.45 {
                                    1.
                                } else {
                                    s.opacity - 0.25
                                }
                            }
                        }
                    }
                }
                if n == 5
                    && button(ui, b(3.), "∠", 0)
                        .on_hover_text(tr("调整张角"))
                        .clicked()
                {
                    self.before_draw();
                    let s = &mut self.page_mut().lines_mut(board)[i];
                    s.angle = if s.angle > 130. { 26. } else { s.angle + 12. }
                }
            }
        }
        if glyph(ui, b(n as f32 - 1.), '\u{e74d}', "删除", false).clicked() {
            self.remove_pick(pick)
        }
    }
    fn calibration(&mut self, ui: &mut Ui, outer: Rect) {
        let mut c = self.cal.take().unwrap();
        let f = self.p.field();
        let dims = self.p.info.size();
        let stacked = outer.height() > outer.width() * 0.76;
        let half = outer.shrink2(vec2(13., 44.));
        let (a, b) = if stacked {
            (
                Rect::from_min_max(
                    half.min,
                    half.center_bottom() - vec2(-half.width() / 2., half.height() / 2. + 8.),
                ),
                Rect::from_min_max(half.left_center() + vec2(0., 8.), half.max),
            )
        } else {
            (
                Rect::from_min_max(half.min, half.center_bottom() - vec2(8., 0.)),
                Rect::from_min_max(half.center_top() + vec2(8., 0.), half.max),
            )
        };
        let left = fit(a, dims[0] as f32 / dims[1] as f32);
        let right = fit(b, f.dimensions[0] / f.dimensions[1]);
        let p = ui.painter().clone();
        if let Some(tex) = &self.texture {
            p.image(tex.id(), left, rect(0., 0., 1., 1.), WHITE);
        }
        let mut scene = Scene::new(right);
        scene.pitch(&f);
        scene.paint(&p);
        for &v in &f.landmarks {
            p.circle_filled(point(right, v), 3., C::from_white_alpha(132));
        }
        let badge = |q: Pos2, i: usize| {
            p.circle_filled(q, 10., MINT);
            text(&p, q, Align2::CENTER_CENTER, i + 1, 12., INK);
        };
        for (i, (l, r)) in c.pairs.iter().enumerate() {
            badge(point(left, *l), i);
            badge(point(right, *r), i)
        }
        if let Some(q) = c.pending {
            badge(point(left, q), c.pairs.len())
        }
        let title = if c.pairs.len() == 4 {
            "核对四组地面交点".into()
        } else {
            format!(
                "第 {} 对　{}",
                c.pairs.len() + 1,
                if c.pending.is_some() {
                    "点球场图上的对应位置"
                } else {
                    "点录像中的地面交点"
                }
            )
        };
        text(
            &p,
            outer.center_top() + vec2(0., 23.),
            Align2::CENTER_CENTER,
            title,
            15.,
            MINT,
        );
        if c.pairs.len() < 4 {
            let target = if c.pending.is_some() { right } else { left };
            edge(&p, target.expand(1.), 0., MINT);
            let z = ui
                .interact(target.expand(6.), ui.id().with("cal"), Sense::click())
                .on_hover_cursor(CursorIcon::Crosshair);
            if z.clicked() {
                let pos = z.interact_pointer_pos().unwrap();
                let mut u = bound(unit(target, pos));
                if let Some(first) = c.pending.take() {
                    if !ui.input(|i| i.modifiers.alt) {
                        if let Some(&v) = f
                            .landmarks
                            .iter()
                            .min_by(|a, b| dist(**a, u).total_cmp(&dist(**b, u)))
                            .filter(|v| point(target, **v).distance(pos) < 12.)
                        {
                            u = v
                        }
                    }
                    c.pairs.push((first, u))
                } else {
                    c.pending = Some(u)
                }
            }
        }
        let x = outer.center().x - 155.;
        let y = outer.bottom() - 39.;
        if button(ui, rect(x, y, 86., 30.), "取消", 0).clicked() {
            return;
        }
        if button(ui, rect(x + 92., y, 86., 30.), "上一步", 3).clicked()
            && c.pending.take().is_none()
        {
            c.pairs.pop();
        }
        if c.pairs.len() == 4 && button(ui, rect(x + 185., y, 129., 30.), "应用校准", 1).clicked()
        {
            self.before_draw();
            let result = self.page_mut().calibrate(c.pairs.clone());
            if let Some(n) = self.outcome(result) {
                self.plan = false;
                self.retain_still();
                self.say(format!("已投影 {n} 个场内脚点"));
                return;
            }
        }
        self.cal = Some(c);
    }
}
fn is_curve(t: Tool) -> bool {
    matches!(
        t,
        Tool::Pass | Tool::Run | Tool::Line | Tool::Lob | Tool::Dribble
    )
}
