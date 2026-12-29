//! App preferences live in the draft until the settings file commits.
use super::*;

pub(super) fn mark(ui: &Ui, enabled: bool, id: &'static str, r: Rect) {
    if enabled {
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(id), r.center()));
    }
}

fn group(p: &Painter, r: Rect, rows: usize) {
    bg(p, r, 10., BASE);
    edge(p, r, 10., EDGE);
    for i in 1..rows {
        let y = r.top() + r.height() * i as f32 / rows as f32;
        rule(p, pos2(r.left() + 16., y), pos2(r.right() - 16., y));
    }
}

fn label(p: &Painter, r: Rect, name: &'static str) {
    text(
        p,
        r.left_center() + vec2(16., 0.),
        Align2::LEFT_CENTER,
        tr(name),
        14.,
        WHITE,
    );
}

fn segments<T: Copy + PartialEq>(
    ui: &mut Ui,
    r: Rect,
    value: &mut T,
    items: &[(T, &'static str, &'static str)],
    qa: bool,
) {
    bg(ui.painter(), r, 8., BG);
    let track = r.shrink(3.);
    let w = track.width() / items.len() as f32;
    for (i, &(option, title, id)) in items.iter().enumerate() {
        let slot = rect(track.left() + i as f32 * w, track.top(), w, track.height());
        let hit = hitbox(ui, slot, id);
        mark(ui, qa, id, slot);
        if hit.clicked() {
            *value = option;
        }
        let active = *value == option;
        let name = tr(title);
        hit.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, active, name));
        let p = ui.painter();
        if active || hit.hovered() {
            bg(p, slot, 6., if active { SEL } else { MID });
        }
        if hit.has_focus() {
            edge(p, slot, 6., MINT);
        }
        text(
            p,
            slot.center(),
            Align2::CENTER_CENTER,
            name,
            if r.height() > 36. { 14. } else { 13. },
            if active {
                MINT
            } else if hit.hovered() {
                WHITE
            } else {
                DIM
            },
        );
    }
}

fn switch(ui: &mut Ui, r: Rect, title: &'static str, value: &mut bool, enabled: bool) {
    toggle(
        ui,
        r,
        title,
        value,
        None,
        (!enabled).then_some("系统托盘不可用，保留任务栏入口"),
    );
}

fn toggle(
    ui: &mut Ui,
    r: Rect,
    title: &'static str,
    value: &mut bool,
    hint: Option<&str>,
    disabled: Option<&str>,
) {
    let name = tr(title);
    let enabled = disabled.is_none();
    let hit = if let Some(why) = disabled {
        ui.interact(r, ui.id().with(title), Sense::hover())
            .on_hover_text(tr(why))
    } else {
        hitbox(ui, r, title)
    };
    if enabled && hit.clicked() {
        *value = !*value;
    }
    hit.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, *value, name));
    let p = ui.painter();
    text(
        p,
        r.left_center() + vec2(16., if hint.is_some() { -10. } else { 0. }),
        Align2::LEFT_CENTER,
        name,
        14.,
        if enabled { WHITE } else { DIM },
    );
    if let Some(hint) = hint {
        text(
            p,
            r.left_center() + vec2(16., 11.),
            Align2::LEFT_CENTER,
            hint,
            12.,
            DIM,
        );
    }
    let track = Rect::from_center_size(r.right_center() - vec2(34., 0.), vec2(36., 20.));
    let on = *value && enabled;
    bg(
        p,
        track,
        10.,
        if on {
            MINT
        } else if enabled && hit.hovered() {
            DIM
        } else {
            EDGE
        },
    );
    if hit.has_focus() {
        edge(p, track.expand(3.), 13., MINT);
    }
    p.circle_filled(
        track.center() + vec2(if on { 8. } else { -8. }, 0.),
        7.,
        if on {
            INK
        } else if enabled {
            WHITE
        } else {
            DIM
        },
    );
}

fn edit(ui: &mut Ui, r: Rect, value: &mut String, limit: usize) -> bool {
    ui.put(
        r,
        TextEdit::singleline(value)
            .char_limit(limit)
            .desired_width(r.width() - 20.)
            .margin(Margin::symmetric(9, 5))
            .vertical_align(Align::Center),
    )
    .changed()
}

// Translate only untouched built-ins. Viewing/saving another locale must not
// rewrite a coach's project or rename custom actions.
fn edit_name(ui: &mut Ui, r: Rect, name: &mut String, default: &str, limit: usize) {
    if *name == default {
        let mut shown = tr(default).to_owned();
        if edit(ui, r, &mut shown, limit) {
            *name = shown;
        }
    } else {
        edit(ui, r, name, limit);
    }
}

impl Coach {
    pub(super) fn preferences(&mut self, ui: &mut Ui) {
        let project = !self.empty();
        let top = 52.;
        let w = ui.available_width();
        let (body, _) = ui.allocate_exact_size(vec2(w, top + 352.), Sense::hover());
        let qa = self.qa.is_some();
        let general = (0, "常规", "tab-general");
        let updates = (3, "更新", "tab-updates");
        let all = [
            general,
            (1, "比赛", "tab-match"),
            (2, "片段", "tab-clips"),
            updates,
        ];
        let start = [general, updates];
        segments(
            ui,
            rect(body.left(), body.top(), w, 40.),
            &mut self.settings_tab,
            if project { &all } else { &start },
            qa,
        );
        let editor = rect(body.left(), body.top() + top, w, 288.);
        match self.settings_tab {
            1 if project => self.match_options(ui, editor),
            2 if project => self.clip_options(ui, editor),
            3 => self.update_options(ui, editor),
            _ => self.general_options(ui, editor),
        }
        let footer = rect(body.left(), editor.bottom() + 15., w, 49.);
        rule(ui.painter(), footer.left_top(), footer.right_top());
        let mid = footer.center().y + 5.;
        let p = ui.painter();
        text(
            p,
            pos2(footer.left() + 2., mid),
            Align2::LEFT_CENTER,
            concat!("MatchFrame ", env!("CARGO_PKG_VERSION")),
            12.,
            DIM,
        );
        let save = rect(footer.right() - 104., mid - 18., 104., 36.);
        mark(ui, qa, "prefs-save", save);
        if button(ui, save, tr("保存"), 1).clicked() {
            self.save_options();
        }
    }

    fn update_options(&mut self, ui: &mut Ui, r: Rect) {
        use crate::update::Status;
        let qa = self.qa.is_some();
        let eligible = self.updates.eligible();
        let options = &mut self.prefs_draft.updates;
        let row = |i| rect(r.left(), r.top() + i as f32 * 58., r.width(), 58.);
        group(ui.painter(), row(0).union(row(2)), 3);
        label(ui.painter(), row(0), "更新通道");
        segments(
            ui,
            rect(r.right() - 341., r.top() + 12., 328., 34.),
            &mut options.beta,
            &[
                (false, "正式版", "updates-stable"),
                (true, "正式版 ＋ Beta", "updates-beta"),
            ],
            qa,
        );
        mark(ui, qa, "updates-check", row(1));
        toggle(
            ui,
            row(1),
            "自动检查更新",
            &mut options.check,
            Some("启动时检查 GitHub，每 24 小时最多一次"),
            None,
        );
        if !options.check {
            options.auto = false;
        }
        let disabled = if !eligible {
            Some("请到 GitHub 发布页手动更新")
        } else if !options.check {
            Some("请先开启自动检查更新")
        } else {
            None
        };
        mark(ui, qa, "updates-auto", row(2));
        toggle(
            ui,
            row(2),
            "自动更新",
            &mut options.auto,
            disabled.or(Some("后台下载并校验，完全退出后安装")),
            disabled,
        );

        let panel = rect(r.left(), r.top() + 186., r.width(), 102.);
        group(ui.painter(), panel, 1);
        let status = self.updates.status(options.beta);
        let unsaved = *options != self.prefs.updates;
        let (title, color) = match &status {
            Status::Idle => (tr("版本检查").to_owned(), WHITE),
            Status::Checking => (tr("正在检查更新").to_owned(), DIM),
            Status::Current => (tr("已是最新版本").to_owned(), MINT),
            Status::Failed => (tr("更新检查或下载失败").to_owned(), RED),
            Status::InstallFailed => (tr("安装失败，请手动更新").to_owned(), RED),
            Status::Available(v) => (format!("{}  {}", tr("发现新版本"), cut(v, 24)), MINT),
            Status::Downloading(v, progress) => (
                format!("{}  {}  {progress}%", tr("正在下载"), cut(v, 24)),
                WHITE,
            ),
            Status::Ready(v) => (format!("{}  {}", tr("退出后安装"), cut(v, 24)), MINT),
        };
        let origin = panel.min + vec2(16., 30.);
        raw_text(ui.painter(), origin, Align2::LEFT_CENTER, title, 15., color);
        let link = rect(panel.left() + 10., panel.bottom() - 43., 126., 30.);
        mark(ui, qa, "updates-release", link);
        if button(ui, link, "GitHub 发布页", 0).clicked() {
            self.updates.open_release();
        }
        let action = rect(panel.right() - 154., panel.top() + 14., 138., 34.);
        let cancel = matches!(status, Status::Downloading(..) | Status::Ready(_));
        if cancel {
            mark(ui, qa, "updates-cancel", action);
            if button(ui, action, "取消更新", 3).clicked() {
                self.updates.cancel();
            }
        } else if !matches!(status, Status::Checking) {
            let available = matches!(status, Status::Available(_)) && eligible && !unsaved;
            let check = if available {
                action.translate(vec2(0., 39.))
            } else {
                action
            };
            mark(ui, qa, "updates-now", check);
            if button(ui, check, "检查更新", if available { 0 } else { 2 }).clicked() {
                self.updates.check(ui.ctx(), options.beta);
            }
            if available {
                mark(ui, qa, "updates-download", action);
                if button(ui, action, "下载更新", 2)
                    .on_hover_text(tr("后台下载并校验，完全退出后安装"))
                    .clicked()
                {
                    self.updates.download(ui.ctx());
                }
            }
        }
        if unsaved {
            text(
                ui.painter(),
                pos2(link.right() + 12., link.center().y),
                Align2::LEFT_CENTER,
                "保存后应用更新设置",
                12.,
                GOLD,
            );
        }
    }

    pub(super) fn update_reminder(&mut self, ctx: &eg::Context) {
        if self.focus
            || self.sheet != Sheet::None
            || self.load.is_some()
            || self.relinking.is_some()
        {
            return;
        }
        let Some(version) = self.updates.reminder(self.prefs.updates.beta) else {
            return;
        };
        let screen = ctx.screen_rect();
        let layout = shell::Console::new(screen.width(), screen.height());
        let inset = if self.empty() { 0. } else { layout.pane };
        let qa = self.qa.is_some();
        Area::new(Id::new("updates-reminder"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_TOP, [-inset - 12., layout.head + 10.])
            .movable(false)
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(276., 40.), Sense::hover());
                let open = rect(r.left(), r.top(), r.width() - 40., r.height());
                let close = rect(open.right() + 2., r.top() + 2., 36., 36.);
                mark(ui, qa, "updates-reminder", open);
                mark(ui, qa, "updates-dismiss", close);
                let hit = hitbox(ui, open, "open-updates").on_hover_text(tr("查看更新"));
                bg(ui.painter(), r, 9., if hit.hovered() { SEL } else { PANEL });
                edge(ui.painter(), r, 9., EDGE);
                ui.painter()
                    .circle_filled(r.left_center() + vec2(15., 0.), 3., MINT);
                raw_text(
                    ui.painter(),
                    r.left_center() + vec2(27., 0.),
                    Align2::LEFT_CENTER,
                    format!("{}  {}", tr("发现新版本"), cut(&version, 16)),
                    13.,
                    MINT,
                );
                if hit.clicked() {
                    self.show_settings();
                    self.settings_tab = 3;
                }
                if glyph(ui, close, '\u{e711}', "关闭提醒", false).clicked() {
                    self.updates.dismiss();
                }
            });
    }

    fn general_options(&mut self, ui: &mut Ui, r: Rect) {
        #[cfg(windows)]
        let tray_ok = self.tray && tray::available();
        let qa = self.qa.is_some();
        let prefs = &mut self.prefs_draft;
        let row = |i| {
            rect(
                r.left(),
                r.top() + i as f32 * 46. + if i >= 3 { 12. } else { 0. },
                r.width(),
                46.,
            )
        };
        let control = |i| rect(r.right() - 341., row(i).top() + 6., 328., 34.);
        group(ui.painter(), row(0).union(row(2)), 3);
        #[cfg(windows)]
        group(ui.painter(), row(3).union(row(5)), 3);
        #[cfg(target_os = "macos")]
        group(ui.painter(), row(3), 1);
        label(ui.painter(), row(0), "界面语言");
        segments(
            ui,
            control(0),
            &mut prefs.language,
            &[
                (Language::Zh, "简体中文", "lang-zh"),
                (Language::En, "English", "lang-en"),
                (Language::Tw, "繁體中文", "lang-tw"),
            ],
            qa,
        );
        label(ui.painter(), row(1), "识别模型等级");
        segments(
            ui,
            control(1),
            &mut prefs.detail,
            &[
                (false, "快速 · Nano", "model-nano"),
                (true, "高精度 · Medium", "model-medium"),
            ],
            qa,
        );
        label(ui.painter(), row(2), "球员筛选");
        let title = tr("优先草坪内");
        let filter_width = ui
            .painter()
            .layout_no_wrap(title.to_string(), FontId::proportional(14.), WHITE)
            .size()
            .x
            + 82.;
        let filter = rect(
            r.right() - filter_width,
            row(2).top(),
            filter_width,
            row(2).height(),
        );
        switch(ui, filter, "优先草坪内", &mut prefs.turf, true);
        switch(ui, row(3), "恢复上次工程", &mut prefs.auto, true);
        #[cfg(windows)]
        switch(ui, row(4), "在任务栏显示", &mut prefs.show_taskbar, tray_ok);
        #[cfg(windows)]
        switch(
            ui,
            row(5),
            "关闭窗口时保留在系统托盘",
            &mut prefs.close_tray,
            tray_ok,
        );
    }

    fn match_options(&mut self, ui: &mut Ui, r: Rect) {
        let row = |y, h| rect(r.left(), r.top() + y, r.width(), h);
        let project = row(0., 56.);
        group(ui.painter(), project, 1);
        label(ui.painter(), project, "项目名");
        edit(
            ui,
            rect(r.left() + 158., r.top() + 11., r.width() - 174., 34.),
            &mut self.draft.name,
            42,
        );
        group(ui.painter(), row(68., 150.), 3);
        switch(ui, row(68., 50.), "比分", &mut self.draft.show_score, true);
        for (i, team) in ["主队", "客队"].into_iter().enumerate() {
            let line = row(118. + i as f32 * 50., 50.);
            label(ui.painter(), line, team);
            let y = line.top() + 9.;
            edit_name(
                ui,
                rect(r.left() + 158., y, r.width() - 276., 32.),
                &mut self.draft.teams[i],
                team,
                5,
            );
            ui.put(
                rect(r.right() - 106., y, 90., 32.),
                DragValue::new(&mut self.draft.score[i]).range(0..=99),
            );
        }
        let pitch = row(230., 58.);
        group(ui.painter(), pitch, 1);
        let mut enabled = self.draft.field.is_some();
        switch(ui, pitch, "指定球场尺寸", &mut enabled, true);
        if enabled != self.draft.field.is_some() {
            self.draft.field = enabled.then_some([105., 68.]);
        }
        if let Some(d) = &mut self.draft.field {
            let y = pitch.center().y;
            ui.put(
                rect(pitch.right() - 328., y - 16., 112., 32.),
                DragValue::new(&mut d[0]).range(70.0..=130.0).suffix(" m"),
            );
            text(
                ui.painter(),
                pos2(pitch.right() - 201., y),
                Align2::CENTER_CENTER,
                "×",
                15.,
                DIM,
            );
            ui.put(
                rect(pitch.right() - 186., y - 16., 112., 32.),
                DragValue::new(&mut d[1]).range(45.0..=90.0).suffix(" m"),
            );
        }
    }

    fn clip_options(&mut self, ui: &mut Ui, r: Rect) {
        let lead = r.right() - 190.;
        let tail = r.right() - 68.;
        group(ui.painter(), r, 1);
        for (title, x, align) in [
            ("动作", r.left() + 61., Align2::LEFT_CENTER),
            ("前留（秒）", lead, Align2::CENTER_CENTER),
            ("后留（秒）", tail, Align2::CENTER_CENTER),
        ] {
            text(
                ui.painter(),
                pos2(x, r.top() + 20.),
                align,
                tr(title),
                13.,
                DIM,
            );
        }
        rule(
            ui.painter(),
            r.min + vec2(16., 39.),
            r.right_top() + vec2(-16., 39.),
        );
        let defaults = self.p.sport().vocabulary();
        let actions = self
            .draft
            .actions
            .iter_mut()
            .enumerate()
            .filter(|(i, a)| *i < 4 || a.key == "goal");
        for (row, (i, a)) in actions.enumerate() {
            let y = r.top() + 64. + row as f32 * 48.;
            let p = ui.painter();
            p.circle_filled(pos2(r.left() + 22., y), 4., DOTS[i.min(4)]);
            if i < 4 {
                text(
                    p,
                    pos2(r.left() + 41., y),
                    Align2::CENTER_CENTER,
                    i + 1,
                    13.,
                    DIM,
                );
            }
            let default = defaults
                .iter()
                .find(|(id, _)| *id == a.key)
                .map_or("", |(_, name)| *name);
            edit_name(
                ui,
                rect(r.left() + 60., y - 16., r.width() - 319., 32.),
                &mut a.name,
                default,
                8,
            );
            ui.put(
                rect(lead - 53., y - 16., 106., 32.),
                DragValue::new(&mut a.lead).range(0..=120),
            );
            ui.put(
                rect(tail - 53., y - 16., 106., 32.),
                DragValue::new(&mut a.tail).range(1..=120),
            );
        }
    }

    fn save_options(&mut self) {
        if self.draft.name.trim().is_empty()
            || self.draft.actions.iter().any(|a| a.name.trim().is_empty())
        {
            self.settings_tab = if self.draft.name.trim().is_empty() {
                1
            } else {
                2
            };
            self.say(tr("请填写名称"));
            return;
        }
        let taskbar_changed = self.prefs_draft.show_taskbar != self.prefs.show_taskbar;
        if taskbar_changed && !tray::set_taskbar(self.prefs_draft.show_taskbar) {
            self.say(tr("无法更新任务栏，请确认系统托盘可用后重试"));
            return;
        }
        let r = atomic(
            &root().join("settings.json"),
            &serde_json::to_vec_pretty(&self.prefs_draft).unwrap(),
            true,
        );
        if self.outcome(r).is_none() {
            if taskbar_changed {
                tray::set_taskbar(self.prefs.show_taskbar);
            }
            return;
        }
        self.prefs = self.prefs_draft.clone();
        self.turf = self.prefs.turf;
        self.set_quality(self.prefs.detail);
        if self.detect {
            self.refresh_candidates()
        }
        let changed = self.draft.name != self.p.name
            || self.draft.teams != self.p.teams
            || self.draft.score != self.p.score
            || self.draft.show_score != self.p.show_score
            || self.draft.field != self.p.field
            || self.draft.actions.len() != self.p.actions.len()
            || self
                .draft
                .actions
                .iter()
                .zip(&self.p.actions)
                .any(|(a, b)| a.name != b.name || a.lead != b.lead || a.tail != b.tail);
        if !self.empty() && changed {
            self.before();
            self.p.name = self.draft.name.clone();
            self.p.teams = self.draft.teams.clone();
            self.p.score = self.draft.score;
            self.p.show_score = self.draft.show_score;
            self.p.actions = self.draft.actions.clone();
            if self.draft.field != self.p.field {
                self.p.field = self.draft.field;
                for page in self.p.pages.values_mut() {
                    page.pairs.clear();
                }
                self.say(tr("球场尺寸已更改，原站位保留为示意，请重新校准"));
            }
        }
        self.sheet = Sheet::None;
    }
}
