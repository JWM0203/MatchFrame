//! Open a recording, a saved project or a blank board.
use super::*;

fn start_card(ui: &mut Ui, r: Rect, title: &'static str, glyph: char, main: bool) -> bool {
    let name = tr(title);
    let tap = hitbox(ui, r, title);
    tap.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    let hot = tap.hovered() || tap.has_focus();
    let p = ui.painter();
    let color = if main {
        MINT
    } else if hot {
        WHITE
    } else {
        DIM
    };
    bg(
        p,
        r,
        10.,
        match (main, hot) {
            (true, true) => C::from_rgb(48, 81, 77),
            (true, false) => SEL,
            (false, true) => MID,
            (false, false) => BASE,
        },
    );
    edge(
        p,
        r,
        10.,
        if main || hot {
            color.gamma_multiply(0.75)
        } else {
            EDGE
        },
    );
    let at = r.center_top() + vec2(0., 27.);
    icon(p, at, glyph, 22., color);
    text(
        p,
        r.center_bottom() - vec2(0., 22.),
        Align2::CENTER_CENTER,
        name,
        14.,
        if main { MINT } else { WHITE },
    );
    tap.clicked()
}

impl Coach {
    pub(super) fn projects(&mut self, ui: &mut Ui, ctx: &eg::Context) {
        let w = ui.available_width();
        let (cards, _) = ui.allocate_exact_size(vec2(w, 82.), Sense::hover());
        let card_width = (w - 20.) / 3.;
        let card = |i| {
            rect(
                cards.left() + i as f32 * (card_width + 10.),
                cards.top(),
                card_width,
                cards.height(),
            )
        };
        if start_card(ui, card(0), "打开录像", '\u{e714}', true) {
            if let Some(path) = files().pick_file() {
                self.open(ctx, path);
            }
        }
        if start_card(ui, card(1), "打开工程", '\u{e8b7}', false) {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(tr("MatchFrame 工程"), &["mfcase"])
                .pick_file()
            {
                self.open(ctx, path);
            }
        }
        if start_card(ui, card(2), "空白战术板", '\u{e8a0}', false) {
            self.board_only(ctx);
        }

        if !self.empty() {
            let (tools, _) = ui.allocate_exact_size(vec2(w, 36.), Sense::hover());
            let linked = !self.p.source.as_os_str().is_empty();
            let slot = tools.width() / if linked { 3. } else { 2. };
            let tool = |i| {
                rect(
                    tools.left() + i as f32 * slot,
                    tools.top(),
                    slot,
                    tools.height(),
                )
            };
            bg(ui.painter(), tools, 7., BASE);
            for i in 1..if linked { 3 } else { 2 } {
                let x = tool(i).left();
                rule(
                    ui.painter(),
                    pos2(x, tools.top() + 9.),
                    pos2(x, tools.bottom() - 9.),
                );
            }
            if button(ui, tool(0), tr("工程位置"), 0).clicked() {
                if let Some(db) = &self.db {
                    dialogs::reveal(&db.path);
                }
            }
            if linked && button(ui, tool(1), tr("重新关联原片"), 0).clicked() {
                if let Some(path) = files().pick_file() {
                    let result = self.relink(ctx, path);
                    self.outcome(result);
                }
            }
            if button(ui, tool(if linked { 2 } else { 1 }), tr("备份工程"), 0).clicked() {
                let result = self.export(2);
                self.outcome(result);
            }
        }

        let (heading, _) = ui.allocate_exact_size(vec2(w, 38.), Sense::hover());
        text(
            ui.painter(),
            heading.left_center() + vec2(2., 0.),
            Align2::LEFT_CENTER,
            tr("最近打开"),
            14.,
            DIM,
        );
        if resource("fixtures/coach.mfcase").is_file() {
            let demo = rect(heading.right() - 80., heading.top() + 4., 80., 30.);
            if button(ui, demo, tr("示例"), 2).clicked() {
                self.demo(ctx);
            }
        }
        if self.recent.is_empty() {
            let (blank, _) = ui.allocate_exact_size(vec2(w, 116.), Sense::hover());
            let p = ui.painter();
            bg(p, blank, 9., BASE);
            icon(p, blank.center() - vec2(0., 15.), '\u{e81c}', 23., DIM);
            text(
                p,
                blank.center() + vec2(0., 18.),
                Align2::CENTER_CENTER,
                tr("暂无最近工程"),
                13.,
                DIM,
            );
            return;
        }
        let max_height = if self.empty() { 264. } else { 220. };
        ScrollArea::vertical()
            .id_salt("recent-projects")
            .max_height(max_height)
            .show(ui, |ui| {
                let mut selected = None;
                let mut remove = None;
                ui.spacing_mut().item_spacing.y = 4.;
                for (i, rec) in self.recent.iter().enumerate() {
                    ui.push_id(&rec.path, |ui| {
                        let (row, _) = ui.allocate_exact_size(
                            vec2(ui.available_width() - 8., 40.),
                            Sense::hover(),
                        );
                        if !ui.is_rect_visible(row) {
                            return;
                        }
                        let main = rect(row.left(), row.top(), row.width() - 40., row.height());
                        let hit = hitbox(ui, main, "recent-project")
                            .on_hover_text(rec.path.display().to_string());
                        hit.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Button, true, &rec.title)
                        });
                        let p = ui.painter();
                        let current = self.db.as_ref().is_some_and(|db| db.path == rec.path);
                        bg(
                            p,
                            row,
                            7.,
                            if hit.hovered() || hit.has_focus() {
                                MID
                            } else {
                                BASE
                            },
                        );
                        let fg = if current { MINT } else { WHITE };
                        icon(
                            p,
                            main.left_center() + vec2(21., 0.),
                            if rec.source.as_os_str().is_empty() {
                                '\u{e8a0}'
                            } else {
                                '\u{e714}'
                            },
                            16.,
                            if current { MINT } else { DIM },
                        );
                        let title = rect(
                            main.left() + 42.,
                            main.top(),
                            main.width() - 150.,
                            main.height(),
                        );
                        p.with_clip_rect(title.intersect(p.clip_rect())).text(
                            title.left_center(),
                            Align2::LEFT_CENTER,
                            cut(&rec.title, 23),
                            FontId::proportional(14.),
                            fg,
                        );
                        text(
                            p,
                            main.right_center() - vec2(12., 0.),
                            Align2::RIGHT_CENTER,
                            stamp(rec.t),
                            12.5,
                            DIM,
                        );
                        if hit.clicked() {
                            selected = Some(i);
                        }
                        let x = Rect::from_center_size(
                            row.right_center() - vec2(20., 0.),
                            vec2(30., 30.),
                        );
                        if glyph(ui, x, '\u{e711}', tr("从最近列表移除，保留文件"), false).clicked()
                        {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    let path = self.recent[i].path.clone();
                    let mut recent = self.recent.clone();
                    recent.retain(|r| r.path != path);
                    if self.outcome(record(&recent)).is_some() {
                        self.recent = recent;
                    }
                } else if let Some(i) = selected {
                    self.open(ctx, self.recent[i].path.clone());
                }
            });
    }
}
