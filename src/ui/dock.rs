//! The left rail has fixed pick tools, selection actions, and then drawing tools.
//! It never changes the video rectangle when a player is selected.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Rail {
    pub(super) r: Rect,
    first: f32,
    extra: f32,
    step: f32,
    count: usize,
    compact: bool,
    paired: bool,
}
impl Rail {
    fn switch(r: Rect) -> Rect {
        rect(r.left() + 4., r.top() + 6., r.width() - 8., 30.)
    }
    pub(super) fn tab(r: Rect, motion: bool) -> Rect {
        let area = Self::switch(r).shrink(2.);
        let x = if motion {
            area.center().x + 0.5
        } else {
            area.left()
        };
        rect(x, area.top(), area.width() / 2. - 0.5, area.height())
    }
    pub(super) fn new(mut r: Rect, count: usize, video: bool) -> Self {
        if video {
            r.min.y = Self::switch(r).bottom();
        }
        // Reserve five context actions and four rows of paired tools even
        // at the minimum window height. Top tools never jump on selection.
        let row = (r.height() - 26.) / 14.;
        let extra = row.clamp(24., 36.);
        let first = row
            .clamp(34., 50.)
            .min((r.height() - 26. - 5. * extra - 4. * 23.) / 3.);
        let available = r.height() - 26. - 3. * first - count as f32 * extra;
        let compact = available < 11. * 24.;
        let paired = available < 8. * 24.;
        let step = (available
            / if paired {
                4.
            } else if compact {
                8.
            } else {
                11.
            })
        .min(44.);
        Self {
            r,
            first,
            extra,
            step,
            count,
            compact,
            paired,
        }
    }
    pub(super) fn motion(mut self) -> Self {
        self.paired = false;
        self.step = if self.r.height() < 410. { 29. } else { 40. };
        self.extra =
            ((self.r.height() - 3. * self.first - 2. * self.step - 19.) / 5.).clamp(25., 44.);
        self
    }
    fn cell(self, top: f32, h: f32) -> Rect {
        rect(self.r.left() + 6., top + 1.5, self.r.width() - 12., h - 3.)
    }
    pub(super) fn top(self, i: usize) -> Rect {
        self.cell(self.r.top() + 5. + self.first * i as f32, self.first)
    }
    pub(super) fn action(self, i: usize) -> Rect {
        self.cell(
            self.r.top() + 3. * self.first + 6. + self.extra * i as f32,
            self.extra,
        )
    }
    fn slot(self, y: f32, i: usize) -> Rect {
        if self.paired {
            let w = (self.r.width() - 10.) / 2.;
            rect(
                self.r.left() + 4. + (w + 2.) * (i % 2) as f32,
                y + (i / 2) as f32 * self.step + 1.5,
                w,
                self.step - 3.,
            )
        } else {
            self.cell(y + self.step * i as f32, self.step)
        }
    }
    fn pen(self, i: usize) -> Rect {
        self.slot(self.action(self.count).top() + 5., i)
    }
    pub(super) fn bottom(self, i: usize) -> Rect {
        self.slot(
            self.r.bottom() - 5. - self.step * if self.paired { 2. } else { 4. },
            i,
        )
    }
    pub(super) fn more(self) -> Rect {
        self.pen(if self.compact { 3 } else { 6 })
    }
}

impl Coach {
    fn dock_icon(
        &self,
        ui: &mut Ui,
        r: Rect,
        tool: Tool,
        on: bool,
        label: &str,
        tip: &str,
    ) -> Response {
        let b = hitbox(ui, r, tip).on_hover_text(tr(tip));
        let p = ui.painter();
        if on || b.hovered() {
            bg(p, r, 6., if on { SEL } else { MID });
        }
        if on && r.width() > 26. {
            bg(p, rect(r.left() - 6., r.center().y - 9., 3., 18.), 1., MINT);
        }
        let title = !label.is_empty() && r.height() >= 31.;
        let side = if title {
            (r.height() - 15.).min(22.)
        } else {
            (r.height() - 1.).clamp(15., 26.)
        };
        let ctr = r.center() - vec2(0., if title { 7. } else { 0. });
        icons::badge(
            p,
            Rect::from_center_size(ctr, Vec2::splat(side.min(r.width()))),
            tool,
            on || b.hovered(),
        );
        if title {
            text(
                p,
                r.center_bottom() - vec2(0., 1.5),
                Align2::CENTER_BOTTOM,
                label,
                10.5,
                if on { MINT } else { DIM },
            );
        }
        b
    }

    fn drawing_switch(&mut self, ui: &mut Ui, r: Rect) {
        bg(ui.painter(), Rail::switch(r), 7., BG);
        let tabs = [
            (false, "静态", "在当前帧圈人、画线"),
            (true, "动态", "圈选球员，让脚环、连线或三角跟随移动"),
        ]
        .map(|(motion, label, tip)| {
            let tab = Rail::tab(r, motion);
            let response = hitbox(ui, tab, label).on_hover_text(tr(tip));
            if response.clicked() && self.motion != motion {
                ui.memory_mut(|m| m.close_popup());
                self.cancel_follow();
                self.motion = motion;
                // Keep detection results and ordered picks. Switching alone
                // must not submit another frame or commit any drawing.
                if !self.detect && !self.thinking && self.tool != Tool::Ring {
                    self.choose(Tool::Ring);
                }
            }
            (motion, label, tab, response.hovered())
        });
        for (motion, label, tab, hovered) in tabs {
            let on = motion == self.motion;
            if on || hovered {
                bg(ui.painter(), tab, 5., if on { MINT } else { MID });
            }
            text(
                ui.painter(),
                tab.center(),
                Align2::CENTER_CENTER,
                label,
                if language::language() == Language::En {
                    9.5
                } else if r.width() < 74. {
                    10.5
                } else {
                    11.5
                },
                if on { INK } else { DIM },
            );
        }
    }

    fn model_choice(&self, ui: &mut Ui, r: Rect) -> bool {
        let label = match (self.dynamic_drawing(), self.detail) {
            (true, true) => "Medium",
            (true, false) => "Nano",
            (false, true) => "精细识别",
            (false, false) => "快速识别",
        };
        let response = hitbox(ui, r, "player-model")
            .on_hover_text(tr("球员识别模型 · 快速 Nano / 高精度 Medium"));
        bg(
            ui.painter(),
            r,
            6.,
            if response.hovered() { MID } else { SEL },
        );
        text(
            ui.painter(),
            r.center(),
            Align2::CENTER_CENTER,
            label,
            12.,
            MINT,
        );
        response.clicked()
    }
    pub(super) fn dock(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        bg(&p, r, 0., PANEL);
        rule(&p, r.right_top(), r.right_bottom());
        self.link_preview = None;
        let board = self.board();
        let auto = !board && !self.unlinked && self.decoder.is_some();
        if auto {
            self.drawing_switch(ui, r);
        }
        let dynamic = self.dynamic_drawing();
        let selecting = auto && (self.detect || self.thinking && self.binding.is_none());
        let n = if board || self.hide || self.run.is_some() {
            0
        } else {
            self.circles.indices().len()
        };
        let all = n > 0 && self.can_select_all();
        let layer = if dynamic
            && !selecting
            && n == 0
            && !self.hide
            && self.run.is_none()
            && self.tool == Tool::Select
        {
            self.active_layer()
        } else {
            None
        };
        let count = if self.circle_busy() {
            2
        } else if n > 0 {
            1 + usize::from(n > 1 || dynamic)
                + usize::from(n == 3)
                + usize::from(dynamic)
                + usize::from(all)
        } else if selecting {
            if self.detect && !dynamic {
                3
            } else {
                2
            }
        } else if let Some(i) = layer {
            2 + usize::from(self.p.regions[i].frames[0].1.len() == 1)
                + usize::from(
                    self.p
                        .regions
                        .iter()
                        .filter(|l| l.sample(self.t).is_some())
                        .nth(1)
                        .is_some(),
                )
        } else {
            usize::from(!board && !dynamic)
        };
        let rail = Rail::new(r, count, auto);
        let rail = if dynamic { rail.motion() } else { rail };
        for (i, (tool, label, tip)) in [
            (Tool::Select, "选择", "选择与编辑　V"),
            (
                Tool::Ring,
                if board {
                    "画圈"
                } else if dynamic {
                    "选人"
                } else {
                    "圈人"
                },
                if board {
                    "画圈　C"
                } else if dynamic {
                    "选一人跟随，选多人动态连线　C"
                } else {
                    "点选或拖圈，选多人静态连线　C"
                },
            ),
            (
                Tool::Marker,
                if auto { "识别" } else { "球员" },
                if auto {
                    if selecting {
                        "结束识别　P"
                    } else {
                        "识别球员，点框圈选　P"
                    }
                } else {
                    "添加球员"
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let active = if auto && i == 2 {
                selecting
            } else {
                !selecting && self.tool == tool
            };
            let icon = if dynamic && tool == Tool::Ring {
                Tool::Target
            } else {
                tool
            };
            let hit = self.dock_icon(ui, rail.top(i), icon, active, label, tip);
            if hit.clicked() && !self.circle_busy() {
                if auto && i == 2 {
                    self.detect()
                } else {
                    self.choose(tool)
                }
            }
        }
        if n > 0 {
            let at = rail.top(if selecting { 2 } else { 1 }).right_top() + vec2(-5., 6.);
            p.circle_filled(at, 7.5, MINT);
            text(&p, at, Align2::CENTER_CENTER, n, 10.5, INK);
        }
        if self.circle_busy() || n > 0 {
            self.circle_actions(ui, rail, all);
        } else if selecting {
            if !dynamic && self.model_choice(ui, rail.action(0)) {
                self.set_quality(!self.detail);
            }
            if dynamic {
                self.circle_timing(ui, rail.action(0));
            }
            if self.thinking {
                let busy = rail.action(1);
                if button(ui, busy, "取消", 3)
                    .on_hover_text(tr("正在识别，点击取消"))
                    .clicked()
                {
                    self.detect()
                }
                let a = ui.input(|v| v.time) as f32 * 3.;
                let x = busy.center().x + a.sin() * busy.width() * 0.32;
                bg(&p, rect(x - 4., busy.bottom() - 2., 8., 2.), 1., MINT);
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            } else {
                if button(
                    ui,
                    rail.action(1),
                    if self.turf { "场内" } else { "全部" },
                    3,
                )
                .on_hover_text(tr("切换草坪内球员和全部人物"))
                .clicked()
                {
                    self.turf = !self.turf;
                    self.refresh_candidates();
                }
                if !dynamic
                    && button(ui, rail.action(2), "上板", 3)
                        .on_hover_text(
                            localize(&format!("将 {} 人放入战术板", self.candidates.len()))
                                .as_ref(),
                        )
                        .clicked()
                    && !self.candidates.is_empty()
                {
                    self.before_draw();
                    for b in self.candidates.clone() {
                        self.page_mut().add_foot(b.foot(), 3, String::new());
                    }
                    self.retain_still();
                    self.mode(Mode::Board);
                }
            }
        } else if let Some(i) = layer {
            self.layer_actions(ui, rail, i);
        } else if !board
            && !dynamic
            && self
                .dock_icon(
                    ui,
                    rail.action(0),
                    Tool::Line,
                    self.tool == Tool::Line,
                    "画线",
                    "拖动画一条静态直线",
                )
                .clicked()
        {
            self.choose(Tool::Line);
        }
        let sep = |y| rule(&p, pos2(r.left() + 11., y), pos2(r.right() - 11., y));
        if dynamic {
            let idle = !self.circle_busy() && n == 0 && layer.is_none() && !selecting;
            let mut y = rail.action(if idle { 0 } else { count }).top() + 3.;
            let footer = rail.bottom(2);
            if idle {
                sep(y);
                y += 6.;
                text(
                    &p,
                    pos2(r.center().x, y + 8.),
                    Align2::CENTER_CENTER,
                    "跟随时长",
                    10.5,
                    DIM,
                );
                y += 19.;
                self.circle_timing(ui, rect(r.left() + 6., y, r.width() - 12., 31.));
                y += 39.;
            }
            if !self.circle_busy() && n == 0 && layer.is_none() && y + 55. < footer.top() {
                text(
                    &p,
                    pos2(r.center().x, y + 8.),
                    Align2::CENTER_CENTER,
                    "识别模型",
                    10.5,
                    DIM,
                );
                y += 19.;
                if self.model_choice(ui, rect(r.left() + 6., y, r.width() - 12., 31.)) {
                    self.set_quality(!self.detail);
                }
            }
            sep(footer.top() - 4.);
            if glyph(
                ui,
                footer,
                if self.hide { '\u{ed1a}' } else { '\u{e890}' },
                if self.hide {
                    "显示图示"
                } else {
                    "隐藏图示"
                },
                self.hide,
            )
            .clicked()
                && !self.circle_busy()
            {
                self.hide = !self.hide;
                if self.hide && self.detect {
                    self.detect()
                }
            }
            if glyph(ui, rail.bottom(3), '\u{e713}', "设置", false).clicked() {
                self.show_settings()
            }
            return;
        }
        sep(rail.pen(0).top() - 4.);
        let tools: &[Tool] = if rail.compact {
            &[Tool::Pass, Tool::Run, Tool::Erase]
        } else {
            &[
                Tool::Pass,
                Tool::Run,
                Tool::Area,
                Tool::View,
                Tool::Text,
                Tool::Erase,
            ]
        };
        for (i, &tool) in tools.iter().enumerate() {
            if self
                .dock_icon(
                    ui,
                    rail.pen(i),
                    tool,
                    !selecting && self.tool == tool,
                    "",
                    tool.caption(),
                )
                .clicked()
            {
                self.choose(tool);
            }
        }
        if glyph(
            ui,
            rail.more(),
            '\u{e712}',
            "更多画笔与颜色",
            !selecting
                && !tools.contains(&self.tool)
                && !matches!(self.tool, Tool::Ring | Tool::Select)
                && (self.tool != Tool::Line || board)
                && (self.tool != Tool::Marker || auto),
        )
        .clicked()
        {
            self.dialog(Sheet::Tools)
        }
        sep(rail.bottom(0).top() - 4.);
        let cr = rail.bottom(0);
        let radius = (cr.height().min(cr.width()) / 2. - 1.).min(10.);
        p.circle_stroke(cr.center(), radius, Stroke::new(1_f32, DIM));
        p.circle_filled(cr.center(), radius - 2., color(self.col));
        let palette = hitbox(ui, cr, "color").on_hover_text(tr("切换颜色，右键选择"));
        if palette.clicked() {
            self.col = (self.col + 1) % PALETTE.len();
            self.recolor()
        }
        if palette.secondary_clicked() {
            self.dialog(Sheet::Tools)
        }
        if glyph(
            ui,
            rail.bottom(1),
            if self.hide { '\u{ed1a}' } else { '\u{e890}' },
            if self.hide {
                "显示图示"
            } else {
                "隐藏图示"
            },
            self.hide,
        )
        .clicked()
        {
            self.hide = !self.hide;
            if self.hide && self.detect {
                self.detect()
            }
        }
        if glyph(
            ui,
            rail.bottom(2),
            '\u{e74d}',
            "清除当前画面绘图，可撤销",
            false,
        )
        .clicked()
            && self
                .page()
                .is_some_and(|page| !page.lines(board).is_empty())
        {
            self.before_draw();
            self.page_mut().lines_mut(board).clear();
            self.stop_follow();
            self.circles.clear();
            self.selected = None;
        }
        if glyph(ui, rail.bottom(3), '\u{e713}', "设置", false).clicked() {
            self.show_settings()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dynamic_actions_leave_room_for_visibility_and_settings() {
        for h in 353..=950 {
            for n in 0..=5 {
                let bounds = rect(0., 55., 70., h as f32);
                let grid = Rail::new(bounds, n, true).motion();
                let mut boxes = vec![
                    Rail::tab(bounds, true),
                    Rail::tab(bounds, false),
                    grid.bottom(2),
                    grid.bottom(3),
                ];
                boxes.extend((0..3).map(|i| grid.top(i)));
                boxes.extend((0..n).map(|i| grid.action(i)));
                for (i, r) in boxes.iter().enumerate() {
                    assert!(bounds.contains_rect(*r) && r.height() >= 20.);
                    assert!(boxes[..i].iter().all(|other| !other.intersects(*r)));
                }
                assert!(grid.action(0).top() + 3. + 64. + 50. < grid.bottom(2).top());
            }
        }
    }
    #[test]
    fn context_tools_fit_without_covering_video_or_other_buttons() {
        for h in 353..=950 {
            let height = h as f32;
            for (width, video) in [(70., true), (76., true), (56., false)] {
                for n in 0..=5 {
                    let bounds = rect(0., 55., width, height);
                    let grid = Rail::new(bounds, n, video);
                    let mut boxes: Vec<_> = (0..3).map(|i| grid.top(i)).collect();
                    if video {
                        boxes.push(Rail::tab(bounds, false));
                        boxes.push(Rail::tab(bounds, true));
                    }
                    boxes.extend((0..n).map(|i| grid.action(i)));
                    boxes.extend((0..if grid.compact { 4 } else { 7 }).map(|i| grid.pen(i)));
                    boxes.extend((0..4).map(|i| grid.bottom(i)));
                    assert!(boxes.iter().all(|r| bounds.contains_rect(*r)
                        && r.height() >= 20.
                        && r.width() >= 22.));
                    for (i, r) in boxes.iter().enumerate() {
                        assert!(boxes[..i].iter().all(|other| !other.intersects(*r)));
                    }
                }
            }
        }
    }
}
