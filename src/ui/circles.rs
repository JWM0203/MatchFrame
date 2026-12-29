//! Context actions for circles on the video. The source drawings stay editable
//! until the tracker has produced a valid layer on the original frame.
use super::*;
use matchframe::circles::center;
use matchframe::tracking::StopReason;

fn preview_links(p: &Painter, points: &[(Pos2, Pos2)], line: bool) {
    if points.len() < 2 {
        return;
    }
    let pts: Vec<_> = points.iter().map(|&(v, _)| v).collect();
    if line {
        p.add(eg::Shape::line(pts, Stroke::new(2.5_f32, WHITE)));
    } else if pts.len() == 3 {
        p.add(eg::Shape::convex_polygon(
            pts,
            MINT.gamma_multiply(0.23),
            Stroke::new(2_f32, MINT),
        ));
    }
}

pub(super) struct Binding {
    group: CircleGroup,
    time: Tick,
    line: bool,
    detail: bool,
}

impl Coach {
    pub(super) fn dynamic_drawing(&self) -> bool {
        self.motion && !self.board() && !self.unlinked && self.decoder.is_some()
    }

    pub(super) fn circle_busy(&self) -> bool {
        self.binding.is_some() || self.follow.is_some()
    }

    pub(super) fn restore_last_circle(&mut self) {
        if let Some(&i) = self.circles.indices().last() {
            self.selected = Some(Pick::Line(i))
        }
    }
    pub(super) fn finish_circles(&mut self) {
        self.detect = false;
        self.stop_follow();
        self.circles.clear();
        self.selected = None;
    }
    pub(super) fn toggle_circle(&mut self, i: usize) {
        self.stop_follow();
        let result = self.circles.toggle(i);
        self.outcome(result);
        self.selected = None;
        self.restore_last_circle();
    }
    pub(super) fn circle_hit(&self, r: Rect, q: Pos2) -> Option<usize> {
        let page = self.page()?;
        page.ink
            .iter()
            .enumerate()
            .filter(|(_, s)| s.tool == Tool::Ring)
            .filter(|(_, s)| {
                let box_rect = Rect::from_two_pos(point(r, s.a), point(r, s.b));
                let d = (q - box_rect.center()).abs();
                let radius = box_rect.size() * 0.5 + vec2(3., 4.);
                (d.x / radius.x).hypot(d.y / radius.y) <= 1.
                    || (self.tool == Tool::Select && hit(r, s, q))
            })
            .min_by(|(_, a), (_, b)| {
                point(r, center(a))
                    .distance_sq(q)
                    .total_cmp(&point(r, center(b)).distance_sq(q))
            })
            .map(|(i, _)| i)
    }
    fn circle_action(&mut self, line: bool) {
        self.pause();
        let Some(page) = self.page() else { return };
        let count = self.circles.indices().len();
        let group = CircleGroup::capture(page, self.circles.indices());
        let Some(group) = self.outcome(group) else {
            return;
        };
        if !self.dynamic_drawing() {
            if count < 2 {
                return;
            }
            if let Some(ink) = self.outcome(group.still(line)) {
                self.before_draw();
                self.page_mut().ink.extend(ink);
                self.finish_circles();
                self.choose(Tool::Select);
                self.retain_still();
            }
            return;
        }
        self.stop_follow();
        let binding = Binding {
            group,
            time: self.t,
            line,
            detail: self.detail,
        };
        if self.detect {
            self.detect = false;
            self.match_circles(binding, Ok(self.raw.clone()));
        } else {
            self.request_circles(binding)
        }
    }
    fn request_circles(&mut self, binding: Binding) {
        let Some(frame) = self.frame.as_ref().filter(|f| f.t == binding.time) else {
            self.say("请等待当前帧加载");
            return;
        };
        self.vision_id += 1;
        if self
            .vision
            .send
            .send(Some((self.vision_id, frame.img.clone(), binding.detail)))
            .is_err()
        {
            self.say("识别服务不可用，已保留圈选");
            return;
        }
        self.thinking = true;
        self.binding = Some(binding);
    }
    pub(super) fn match_circles(&mut self, mut binding: Binding, result: Result<Vec<Candidate>>) {
        if self.t != binding.time
            || self.run.is_some()
            || !self.dynamic_drawing()
            || !self.ready()
            || !self
                .page()
                .is_some_and(|page| binding.group.unchanged(page))
        {
            return;
        }
        let Some(detections) = self.outcome(result) else {
            return;
        };
        // Deliberate circles are also valid near touchlines. Do not filter
        // them out based on the turf colour underneath a player's boots.
        match binding.group.players(&detections) {
            Ok(players) => self.start_players(players, binding.line, binding.group),
            Err(_) if !binding.detail => {
                binding.detail = true;
                self.request_circles(binding)
            }
            Err(e) => self.say(e.to_string()),
        }
    }

    pub(super) fn circle_overlay(&mut self, ui: &mut Ui, r: Rect, outer: Rect) {
        let area = r.intersect(outer);
        let ids = self.circles.indices();
        let n = ids.len();
        let Some(page) = self.page() else { return };
        let points: Vec<_> = ids
            .iter()
            .filter_map(|&i| page.ink.get(i).filter(|s| s.tool == Tool::Ring))
            .map(|s| {
                let b = Rect::from_two_pos(point(r, s.a), point(r, s.b));
                (b.center(), b.left_top() + vec2(1., -3.))
            })
            .collect();
        if points.len() != n || n == 0 {
            self.finish_circles();
            return;
        }
        let p = ui.painter().with_clip_rect(area);
        if let Some(line) = self
            .binding
            .as_ref()
            .map(|b| b.line)
            .or_else(|| self.follow.as_ref().map(|j| j.track.line))
            .or(self.link_preview)
        {
            preview_links(&p, &points, line);
        }
        let multiple = n > 1
            || !self.detect
                && page
                    .ink
                    .iter()
                    .filter(|s| s.tool == Tool::Ring)
                    .nth(1)
                    .is_some();
        for (i, (_, anchor)) in points.iter().enumerate().filter(|_| multiple) {
            let pos = *anchor;
            p.circle_filled(pos, 10., INK);
            p.circle_stroke(pos, 9., Stroke::new(1.3_f32, MINT));
            text(&p, pos, Align2::CENTER_CENTER, i + 1, 12., MINT);
        }
    }

    pub(super) fn can_select_all(&self) -> bool {
        let count = self.page().map_or(0, |page| {
            page.ink
                .iter()
                .filter(|s| s.tool == Tool::Ring)
                .take(MAX_PLAYERS + 1)
                .count()
        });
        count > self.circles.indices().len() && count <= MAX_PLAYERS
    }
    pub(super) fn circle_actions(&mut self, ui: &mut Ui, rail: Rail, all: bool) {
        if self.circle_busy() {
            let label = self
                .follow
                .as_ref()
                .map(|job| job.status(self.t, self.p.info.dt()))
                .unwrap_or_else(|| "匹配".into());
            text(
                ui.painter(),
                rail.action(0).center(),
                Align2::CENTER_CENTER,
                label,
                13.,
                MINT,
            );
            let can_stop = self
                .follow
                .as_ref()
                .is_some_and(|j| j.track.frames.len() >= 2 && (!j.live || self.t > j.start));
            if button(
                ui,
                rail.action(1),
                if can_stop { "停止" } else { "取消" },
                if can_stop { 1 } else { 3 },
            )
            .on_hover_text(tr(if can_stop {
                "保留已跟随的部分，Esc 放弃"
            } else {
                "取消跟随，保留圈选"
            }))
            .clicked()
            {
                if can_stop {
                    self.finish_follow(StopReason::Manual)
                } else {
                    self.cancel_follow()
                }
            }
            return;
        }
        let n = self.circles.indices().len();
        if n == 0 {
            return;
        }
        let dynamic = self.dynamic_drawing();
        let mut i = 0;
        for (line, label, hint, offer) in [
            (false, "跟随", "让脚环跟随这名球员", dynamic && n == 1),
            (
                true,
                "连线",
                if dynamic {
                    "按选人顺序连线，跟随球员移动"
                } else {
                    "在当前帧按选人顺序连线"
                },
                n >= 2,
            ),
            (
                false,
                "三角",
                if dynamic {
                    "三角区域随三人站位变化"
                } else {
                    "在当前帧画三角区域"
                },
                n == 3,
            ),
        ] {
            if offer {
                let b = button(
                    ui,
                    rail.action(i),
                    label,
                    if n == 3 && line { 2 } else { 1 },
                )
                .on_hover_text(tr(hint));
                if b.hovered() {
                    self.link_preview = Some(line)
                }
                if b.clicked() {
                    self.circle_action(line);
                    return;
                }
                i += 1;
            }
        }
        if dynamic {
            self.circle_timing(ui, rail.action(i));
            i += 1;
        }
        if all {
            if button(ui, rail.action(i), "全选", 3)
                .on_hover_text(tr("按绘制顺序选中这一帧的所有圈"))
                .clicked()
            {
                let ids = self
                    .page()
                    .map(|page| {
                        page.ink
                            .iter()
                            .enumerate()
                            .filter_map(|(j, s)| (s.tool == Tool::Ring).then_some(j))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                self.circles.clear();
                for j in ids {
                    let _ = self.circles.toggle(j);
                }
                self.restore_last_circle();
            }
            i += 1;
        }
        if button(
            ui,
            rail.action(i),
            if dynamic { "只画圈" } else { "完成" },
            0,
        )
        .on_hover_text(tr("保留画圈，结束选取　Esc"))
        .clicked()
        {
            self.finish_circles();
        }
    }

    pub(super) fn circle_timing(&mut self, ui: &mut Ui, r: Rect) {
        let id = ui.id().with("circle-timing");
        let current = self.effective_length();
        let response = hitbox(ui, r, "timing").on_hover_text(tr("跟随时长"));
        if response.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        let p = ui.painter();
        bg(p, r, 5., if response.hovered() { SEL } else { MID });
        let compact = !self.circles.indices().is_empty() || self.detect || self.thinking;
        if compact {
            let at = r.left_center() + vec2(8.5, 0.);
            let stroke = Stroke::new(1.2_f32, DIM);
            p.circle_stroke(at, 4.9, stroke);
            p.add(eg::Shape::line(
                vec![at - vec2(0., 3.), at, at + vec2(2., 1.)],
                stroke,
            ));
        }
        text(
            p,
            r.center() - vec2(if compact { 0. } else { 5. }, 0.),
            Align2::CENTER_CENTER,
            current.label(),
            12.,
            MINT,
        );
        let v = r.right_center() - vec2(7., 1.);
        p.add(eg::Shape::line(
            vec![v - vec2(3., 1.), v + vec2(0., 2.), v + vec2(3., -1.)],
            Stroke::new(1.5_f32, MINT),
        ));
        eg::popup_above_or_below_widget(
            ui,
            id,
            &response,
            eg::AboveOrBelow::Below,
            eg::PopupCloseBehavior::CloseOnClick,
            |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                // Reuse the dock's single-line buttons so the popup stays
                // within the rail even with the larger CJK fallback font.
                let options = [
                    Length::Auto,
                    Length::Fixed(3),
                    Length::Fixed(5),
                    Length::Fixed(10),
                    Length::Range,
                ];
                for length in options {
                    if length == Length::Range && self.range_end().is_none() {
                        continue;
                    }
                    let (row, _) =
                        ui.allocate_exact_size(vec2(r.width() - 14., 28.), Sense::hover());
                    let option = button(
                        ui,
                        row,
                        &length.label(),
                        if length == current { 2 } else { 0 },
                    );
                    if self.qa.is_some() {
                        let sec: Tick = match length {
                            Length::Auto => 0,
                            Length::Fixed(n) => n,
                            Length::Range => -1,
                        };
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(eg::Id::new(("qa-seconds", sec)), option.rect)
                        });
                    }
                    if option.clicked() {
                        self.length = length;
                    }
                }
            },
        );
    }
}
