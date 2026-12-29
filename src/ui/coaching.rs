use super::*;

pub(super) struct Panel {
    pub(super) group: Group,
    pub(super) all_clips: bool,
    pub(super) freeze: u8,
    name: String,
    lead: i32,
    tail: i32,
    draft_note: String,
    error: String,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            group: Group::default(),
            all_clips: false,
            freeze: DEFAULT_FREEZE,
            name: String::new(),
            lead: 6,
            tail: 4,
            draft_note: String::new(),
            error: String::new(),
        }
    }
}

pub(super) fn group_label(g: &Group) -> String {
    let Some(phase) = g.phase else {
        return tr("未分组").into();
    };
    if g.subgroup.is_empty() {
        tr(phase.name()).into()
    } else {
        format!("{} · {}", tr(phase.name()), g.subgroup)
    }
}

fn group_menu(ui: &mut Ui, p: &Project, group: &mut Group) -> bool {
    let mut changed = ui
        .selectable_value(group, Group::default(), tr("未分组"))
        .clicked();
    for phase in Phase::ALL {
        changed |= ui
            .selectable_value(group, Group::phase(phase), tr(phase.name()))
            .clicked();
        for name in p.coaching.subgroups(phase) {
            changed |= ui
                .selectable_value(
                    group,
                    Group {
                        phase: Some(phase),
                        subgroup: name.clone(),
                    },
                    format!("    {name}"),
                )
                .clicked();
        }
    }
    changed
}

impl Coach {
    pub(super) fn custom_index(&self) -> Option<usize> {
        self.p
            .actions
            .iter()
            .rposition(|a| a.key.starts_with("custom_"))
    }
    pub(super) fn new_tag(&mut self) {
        self.coach.name.clear();
        self.coach.error.clear();
        self.dialog(Sheet::NewTag);
    }
    pub(super) fn tag_row(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) {
        let mut left = x;
        if let Some(i) = self.custom_index() {
            let a = rect(x, y, w - 96., 28.);
            let name = &self.p.actions[i].name;
            let z = hitbox(ui, a, "custom").on_hover_text(name);
            bg(ui.painter(), a, 6., if z.hovered() { EDGE } else { MID });
            raw_text(
                ui.painter(),
                a.left_center() + vec2(11., 0.),
                Align2::LEFT_CENTER,
                cut(name, ((a.width() - 46.) / 13.) as usize),
                13.,
                WHITE,
            );
            text(
                ui.painter(),
                a.right_center() - vec2(13., 0.),
                Align2::CENTER_CENTER,
                "5",
                12.,
                DIM,
            );
            if z.clicked() {
                self.mark(i);
            }
            left = a.right() + 6.;
        }
        if button(ui, rect(left, y, x + w - left, 28.), "＋ 自定义标记", 0).clicked() {
            self.new_tag()
        }
    }

    pub(super) fn review_ids(&self) -> Vec<u64> {
        self.p.review_ids(&self.coach.group, self.bookmarked())
    }
    pub(super) fn bookmarked(&self) -> bool {
        !self.coach.all_clips && !self.p.queue.is_empty()
    }
    pub(super) fn open_review_group(&mut self) {
        self.pause();
        self.active = self.review_ids().first().copied();
        if let Some(id) = self.active {
            self.jump(id);
            self.clips.reveal = Some(id);
        }
    }
    pub(super) fn choose_group(&mut self, g: Group) {
        self.coach.group = g;
        self.marked.clear();
        if self.mode == Mode::Review {
            self.open_review_group();
        } else {
            if self.clips.preview.is_some() {
                self.pause();
            }
            if self
                .current()
                .is_some_and(|e| !self.coach.group.contains(e))
            {
                self.active = None;
            }
            self.clips.reveal = self.visible_clips().first().copied();
        }
    }

    pub(super) fn clip_scope(&self) -> Option<&Group> {
        (!self.board() && self.p.sport_id == "football" && self.coach.group.phase.is_some())
            .then_some(&self.coach.group)
    }

    pub(super) fn visible_clips(&self) -> Vec<u64> {
        self.clips
            .filter
            .ids(&self.p, &self.filter, self.clip_scope())
    }

    pub(super) fn group_rows(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        if self.p.sport_id != "football" || self.board() {
            return 0.;
        }
        let mut dy = 0.;
        bg(ui.painter(), rect(x, y, w, 30.), 7., BASE);
        let step = w / 4.;
        for (i, phase) in std::iter::once(None)
            .chain(Phase::ALL.map(Some))
            .enumerate()
        {
            let a = rect(x + i as f32 * step + 1., y + 1., step - 2., 28.);
            let label = phase.map_or("全部", Phase::name);
            let selected = self.coach.group.phase == phase;
            if i == 1 {
                preferences::mark(ui, self.qa.is_some(), "phase-attack", a);
            }
            if button(ui, a, label, if selected { 2 } else { 0 }).clicked() {
                self.choose_group(phase.map_or_else(Group::default, Group::phase))
            }
        }
        dy += 36.;
        if let Some(phase) = self.coach.group.phase {
            let name = &self.coach.group.subgroup;
            let label = if name.is_empty() {
                tr("全部小组").to_string()
            } else {
                cut(name, ((w - 115.) / 14.) as usize)
            };
            let picker = button(ui, rect(x, y + dy, w - 88., 28.), &format!("{label}  ▾"), 3);
            let popup = ui.id().with("subgroups");
            if picker.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup))
            }
            eg::popup_below_widget(
                ui,
                popup,
                &picker,
                eg::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    let mut group = self.coach.group.clone();
                    let mut change = ui
                        .selectable_value(&mut group.subgroup, String::new(), tr("全部小组"))
                        .clicked();
                    ScrollArea::vertical().max_height(180.).show(ui, |ui| {
                        for name in self.p.coaching.subgroups(phase) {
                            change |= ui
                                .selectable_value(&mut group.subgroup, name.clone(), name)
                                .clicked();
                        }
                    });
                    if change {
                        self.choose_group(group)
                    }
                },
            );
            let add = rect(x + w - 82., y + dy, 82., 28.);
            preferences::mark(ui, self.qa.is_some(), "add-group", add);
            if button(ui, add, "＋ 小组", 0).clicked() {
                self.coach.name.clear();
                self.coach.error.clear();
                self.dialog(Sheet::NewGroup);
            }
            dy += 34.;
        }
        if self.mode == Mode::Review {
            let note = self.p.coaching.note(&self.coach.group);
            let title = tr(self.note_title());
            let a = rect(x, y + dy, w, 32.);
            preferences::mark(ui, self.qa.is_some(), "open-note", a);
            let z = hitbox(ui, a, "review-note").on_hover_text(if note.is_empty() {
                title
            } else {
                note
            });
            bg(ui.painter(), a, 6., if z.hovered() { EDGE } else { MID });
            raw_text(
                ui.painter(),
                a.left_center() + vec2(9., 0.),
                Align2::LEFT_CENTER,
                title,
                12.,
                MINT,
            );
            let len = if language::language() == Language::En {
                75.
            } else {
                64.
            };
            raw_text(
                ui.painter(),
                a.left_center() + vec2(len, 0.),
                Align2::LEFT_CENTER,
                cut(
                    note.lines().next().unwrap_or(""),
                    ((w - len - 38.) / 13.) as usize,
                ),
                12.,
                WHITE,
            );
            raw_text(
                ui.painter(),
                a.right_center() - vec2(14., 0.),
                Align2::CENTER_CENTER,
                if note.is_empty() { "＋" } else { "›" },
                15.,
                MINT,
            );
            if z.clicked() {
                self.coach.draft_note = note.to_owned();
                self.dialog(Sheet::Comment);
            }
            dy += 39.;
        }
        dy
    }

    pub(super) fn note_title(&self) -> &'static str {
        if self.coach.group.phase.is_none() {
            "总评"
        } else if self.coach.group.subgroup.is_empty() {
            "大组点评"
        } else {
            "小组点评"
        }
    }

    pub(super) fn group_picker(&mut self, ui: &mut Ui) {
        if self.p.sport_id != "football" {
            return;
        }
        ui.horizontal(|ui| {
            ui.label(tr("战术分组"));
            ComboBox::from_id_salt("event-group")
                .width(226.)
                .selected_text(group_label(&self.edit.group))
                .show_ui(ui, |ui| {
                    group_menu(ui, &self.p, &mut self.edit.group);
                });
        });
    }

    pub(super) fn move_marked(&mut self, ui: &mut Ui, a: Rect) {
        let z = button(ui, a, "分组", 3);
        let popup = ui.id().with("assign-group");
        if z.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup))
        }
        eg::popup_below_widget(ui, popup, &z, eg::PopupCloseBehavior::CloseOnClick, |ui| {
            let mut group = Group::default();
            if group_menu(ui, &self.p, &mut group) {
                self.before();
                for e in self
                    .p
                    .events
                    .iter_mut()
                    .filter(|e| self.marked.contains(&e.id))
                {
                    e.group = group.clone();
                }
                self.choose_group(group);
            }
        });
    }

    pub(super) fn coaching_dialog(&mut self, ui: &mut Ui) {
        if self.sheet == Sheet::Comment {
            if !self.coach.group.unassigned() {
                ui.label(group_label(&self.coach.group));
            }
            let edit = ui.add(
                TextEdit::multiline(&mut self.coach.draft_note)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY)
                    .hint_text(tr("写下讲评要点")),
            );
            preferences::mark(ui, self.qa.is_some(), "note-edit", edit.rect);
            let save = primary(ui, "保存");
            preferences::mark(ui, self.qa.is_some(), "note-save", save.rect);
            if save.clicked() {
                self.before();
                self.p
                    .coaching
                    .set_note(&self.coach.group, self.coach.draft_note.trim().into());
                self.sheet = Sheet::None;
            }
            return;
        }
        let tag = self.sheet == Sheet::NewTag;
        if !tag {
            if let Some(phase) = self.coach.group.phase {
                ui.label(tr(phase.name()));
            }
        }
        let response = ui.add_sized(
            [ui.available_width(), 32.],
            TextEdit::singleline(&mut self.coach.name)
                .char_limit(24)
                .hint_text(tr(if tag { "标记名称" } else { "小组名称" })),
        );
        preferences::mark(ui, self.qa.is_some(), "name-edit", response.rect);
        if response.changed() {
            self.coach.error.clear();
        }
        if tag {
            ui.horizontal(|ui| {
                ui.label(tr("前留"));
                ui.add(
                    DragValue::new(&mut self.coach.lead)
                        .range(0..=120)
                        .suffix(" s"),
                );
                ui.label(tr("后留"));
                ui.add(
                    DragValue::new(&mut self.coach.tail)
                        .range(1..=120)
                        .suffix(" s"),
                );
            });
        }
        if !self.coach.error.is_empty() {
            ui.colored_label(RED, tr(&self.coach.error));
        }
        if primary(
            ui,
            if tag {
                "创建并标记"
            } else {
                "创建小组"
            },
        )
        .clicked()
            || response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
        {
            let name = self.coach.name.trim();
            if tag {
                if !self.ready() {
                    self.coach.error = "请等待当前帧加载".into();
                    return;
                }
                // Capture the edit and its first clip in one undo step.
                match self.p.custom_action(name, self.coach.lead, self.coach.tail) {
                    Ok(action) => {
                        self.sheet = Sheet::None;
                        self.mark_inner(self.p.actions.len(), Some(action));
                    }
                    Err(e) => self.coach.error = e.to_string(),
                }
            } else if let Some(phase) = self.coach.group.phase {
                let mut coaching = self.p.coaching.clone();
                match coaching.add_group(phase, name) {
                    Ok(group) => {
                        self.before();
                        self.p.coaching = coaching;
                        self.sheet = Sheet::None;
                        self.choose_group(group);
                    }
                    Err(e) => self.coach.error = e.to_string(),
                }
            }
        }
    }
}
