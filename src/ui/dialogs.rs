use super::*;
impl Coach {
    pub(super) fn show_settings(&mut self) {
        self.draft.name.clone_from(&self.p.name);
        self.draft.actions.clone_from(&self.p.actions);
        self.draft.teams.clone_from(&self.p.teams);
        self.draft.score = self.p.score;
        self.draft.show_score = self.p.show_score;
        self.draft.field = self.p.field;
        self.settings_tab = 0;
        self.prefs_draft = self.prefs.clone();
        if !tray::available() {
            self.prefs_draft.show_taskbar = true;
        }
        self.dialog(Sheet::Settings)
    }
    pub(super) fn dialogs(&mut self, ctx: &eg::Context) {
        if self.sheet == Sheet::None {
            return;
        }
        let initial = self.sheet.clone();
        let modal = eg::Modal::new(Id::new("dialog"))
            .frame(
                eg::Frame::new()
                    .fill(PANEL)
                    .inner_margin(18.)
                    .corner_radius(14.)
                    .stroke(Stroke::new(1_f32, EDGE)),
            )
            .backdrop_color(C::from_black_alpha(150))
            .show(ctx, |ui| {
                let width = match self.sheet {
                    Sheet::Settings | Sheet::Open => 564.,
                    Sheet::Support => 508.,
                    Sheet::Out => 480.,
                    _ => 425.,
                };
                ui.set_width(width);
                if self.sheet == Sheet::Support {
                    let anchor = ui.next_widget_position();
                    support::content(ui);
                    if glyph(
                        ui,
                        rect(anchor.x + width - 32., anchor.y + 9., 32., 32.),
                        '\u{e711}',
                        tr("关闭"),
                        false,
                    )
                    .clicked()
                    {
                        self.sheet = Sheet::None;
                    }
                    return;
                }
                let title = match self.sheet {
                    Sheet::Open => "录像与工程",
                    Sheet::Out => "导出",
                    Sheet::Settings => "设置",
                    Sheet::Edit => "编辑片段",
                    Sheet::NewGroup => "新建小组",
                    Sheet::NewTag => "自定义标记",
                    Sheet::Comment => self.note_title(),
                    Sheet::Player => "场上对象",
                    Sheet::Text => "画面文字",
                    Sheet::Keys => "快捷键",
                    Sheet::Tools => "画笔与颜色",
                    Sheet::Quit => "离开复盘台",
                    _ => "",
                };
                let (head, _) = ui.allocate_exact_size(vec2(width, 34.), Sense::hover());
                text(
                    ui.painter(),
                    head.left_center() + vec2(2., 0.),
                    Align2::LEFT_CENTER,
                    tr(title),
                    17.,
                    WHITE,
                );
                if self.sheet != Sheet::Quit
                    && glyph(
                        ui,
                        rect(head.right() - 32., head.top(), 32., 32.),
                        '\u{e711}',
                        tr("关闭"),
                        false,
                    )
                    .clicked()
                {
                    self.sheet = Sheet::None;
                }
                ui.add_space(4.);
                match self.sheet {
                    Sheet::Open => self.projects(ui, ctx),
                    Sheet::NewGroup | Sheet::NewTag | Sheet::Comment => self.coaching_dialog(ui),
                    Sheet::Out => {
                        if !self.board() {
                            ui.horizontal(|ui| {
                                ui.label(tr("其他图示停留"));
                                for sec in [0, 1, 2, 3, 5] {
                                    ui.selectable_value(
                                        &mut self.hold_seconds,
                                        sec,
                                        if sec == 0 {
                                            tr("无").into()
                                        } else {
                                            format!("{sec} {}", tr("秒"))
                                        },
                                    );
                                }
                            });
                        }
                        let list = if self.board() {
                            vec![
                                (4, "战术板 PNG　·　站位或跑位方案"),
                                (2, "工程备份　·　含定格，不含原片"),
                            ]
                        } else {
                            vec![
                                (
                                    0,
                                    if self.hide {
                                        "当前画面 PNG　·　未显示图示"
                                    } else {
                                        "当前画面 PNG　·　含图示"
                                    },
                                ),
                                (5, "讲评 MP4　·　图示与跟随"),
                                (3, "选段 MP4　·　原片，不含图示"),
                                (analysis::BATCH, "分类切片 MP4"),
                                (1, "事件表 CSV"),
                                (2, "工程备份　·　含定格，不含原片"),
                            ]
                        };
                        let batch = self.batch();
                        for (i, title) in list {
                            let enabled = match i {
                                3 | 5 | analysis::BATCH => {
                                    (if i == analysis::BATCH {
                                        !batch.is_empty()
                                    } else {
                                        self.output_bounds(i).is_some()
                                    }) && self.exporter.is_none()
                                        && !self.unlinked
                                        && self.binding.is_none()
                                        && self.follow.is_none()
                                }
                                0 => self.ready(),
                                _ => true,
                            };
                            let mut label = tr(title).to_string();
                            if i == analysis::BATCH {
                                let scope = if self.mode == Mode::Review {
                                    "讲评清单"
                                } else if !self.marked.is_empty() {
                                    "已选"
                                } else if self.clips.filter != ClipFilter::All
                                    || !self.coach.group.unassigned()
                                    || !self.filter.is_empty()
                                {
                                    "当前筛选"
                                } else {
                                    "全部"
                                };
                                let pending = batch
                                    .iter()
                                    .filter(|&&id| {
                                        self.p
                                            .event(id)
                                            .is_some_and(matchframe::spotting::is_pending)
                                    })
                                    .count();
                                label += &format!("　·　{scope} {} 段", batch.len());
                                if pending > 0 {
                                    label += &format!("（待确认 {pending}）");
                                }
                            }
                            if i == 3 || i == 5 {
                                if let Some((a, b)) = self.output_bounds(i) {
                                    let holds = if i == 5 {
                                        self.p
                                            .holds(a, b, self.hold_seconds * SEC)
                                            .iter()
                                            .map(|h| h.1)
                                            .sum::<Tick>()
                                    } else {
                                        0
                                    };
                                    label += &format!("　{:.2} 秒", seconds(b - a + holds))
                                } else {
                                    label += "　请先选段"
                                }
                            }
                            if ui
                                .add_enabled(
                                    enabled,
                                    Button::new(localize(&label).as_ref())
                                        .min_size(vec2(width, 42.)),
                                )
                                .clicked()
                            {
                                let r = self.export(i);
                                self.outcome(r);
                            }
                        }
                    }
                    Sheet::Settings => self.preferences(ui),
                    Sheet::Edit => {
                        let pending = matchframe::spotting::is_pending(&self.edit);
                        // Translate only the autogenerated title. Editing a title
                        // is the only way this display copy enters the project.
                        let automatic = self
                            .edit
                            .title
                            .strip_prefix("待确认 · ")
                            .unwrap_or(&self.edit.title)
                            == self.edit.action;
                        if automatic && language::language() != Language::Zh {
                            let mut title = localize(&self.edit.title).into_owned();
                            if edit_row(ui, "片段名称", &mut title) {
                                self.edit.title = title;
                            }
                        } else {
                            edit_row(ui, "片段名称", &mut self.edit.title);
                        }
                        self.group_picker(ui);
                        if let Some(mut s) = self.edit.freeze() {
                            ui.horizontal(|ui| {
                                ui.label(tr("定格时长"));
                                for v in [1, 2, 3, 5, 10] {
                                    ui.selectable_value(&mut s, v, format!("{v}s"));
                                }
                                ui.add(DragValue::new(&mut s).range(1..=MAX_FREEZE).suffix(" s"));
                            });
                            self.edit.freeze_seconds = Some(s);
                        } else {
                            ui.horizontal(|ui| {
                                ui.label(tr("动作　"));
                                ComboBox::from_id_salt("act")
                                    .selected_text(tr(&self.edit.action))
                                    .show_ui(ui, |ui| {
                                        for a in &self.p.actions {
                                            if ui
                                                .selectable_label(
                                                    a.key == self.edit.kind,
                                                    tr(&a.name),
                                                )
                                                .clicked()
                                            {
                                                analysis::set_action(
                                                    &mut self.edit,
                                                    &a.key,
                                                    &a.name,
                                                );
                                            }
                                        }
                                    });
                                for (i, label) in ["待定", "成功", "失败"].iter().enumerate()
                                {
                                    ui.selectable_value(&mut self.edit.result, i as u8, tr(label));
                                }
                            });
                        }
                        edit_row(ui, "球队　　", &mut self.edit.team);
                        edit_row(ui, "球员号码", &mut self.edit.player);
                        ui.label(
                            RichText::new(tr("起点（秒）　　　　关键时刻　　　　  终点（秒）"))
                                .color(DIM),
                        );
                        ui.horizontal(|ui| {
                            for t in [&mut self.edit.start, &mut self.edit.t, &mut self.edit.end] {
                                let mut v = seconds(*t);
                                if ui
                                    .add_sized(
                                        [121., 30.],
                                        DragValue::new(&mut v)
                                            .speed(0.04)
                                            .range(0.0..=seconds(self.p.info.dur))
                                            .max_decimals(5),
                                    )
                                    .changed()
                                {
                                    *t = (v * SEC as f64).round() as i64
                                }
                            }
                        });
                        ui.add(
                            TextEdit::multiline(&mut self.edit.note)
                                .desired_width(410.)
                                .desired_rows(2)
                                .hint_text(tr("片段点评")),
                        );
                        ui.horizontal(|ui| {
                            if ui
                                .button(RichText::new(tr("删除片段")).color(RED))
                                .clicked()
                            {
                                self.before();
                                analysis::remove_clips(&mut self.p, &[self.edit.id]);
                                self.marked.remove(&self.edit.id);
                                self.active = None;
                                self.sheet = Sheet::None
                            }
                            if ui.button(tr("使用当前选区")).clicked() {
                                if let [Some(a), Some(b)] = self.range {
                                    self.edit.start = a;
                                    self.edit.end = b;
                                    self.edit.t = self.edit.t.clamp(a, b - 1)
                                }
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if primary(ui, if pending { "确认并保存" } else { "保存" })
                                    .clicked()
                                {
                                    if !self.p.sport().validate(&self.edit)
                                        || self.edit.title.trim().is_empty()
                                    {
                                        self.say("请检查名称与起止时刻");
                                        return;
                                    }
                                    if pending {
                                        matchframe::spotting::confirm(&mut self.edit);
                                    }
                                    self.before();
                                    if let Some(e) =
                                        self.p.events.iter_mut().find(|e| e.id == self.edit.id)
                                    {
                                        *e = self.edit.clone()
                                    }
                                    if !self.clips.filter.matches(&self.edit, &self.filter) {
                                        self.filter.clear();
                                        self.set_clip_filter(ClipFilter::All);
                                    }
                                    if !self.coach.group.contains(&self.edit) {
                                        self.choose_group(self.edit.group.clone());
                                    }
                                    self.clips.reveal = Some(self.edit.id);
                                    self.jump(self.edit.id);
                                    self.sheet = Sheet::None;
                                }
                            });
                        });
                    }
                    Sheet::Player => {
                        if let Some((i, t)) = &mut self.player {
                            ui.horizontal(|ui| {
                                for (j, s) in ["蓝队", "红队", "球", "待确认"].iter().enumerate()
                                {
                                    ui.selectable_value(&mut t.team, j, tr(s));
                                }
                            });
                            edit_row(ui, "号码或名牌", &mut t.name);
                            let (i, t) = (*i, t.clone());
                            if primary(ui, "保存").clicked() {
                                self.before_draw();
                                if let Some(a) = self.page_mut().tokens.get_mut(i) {
                                    *a = t
                                }
                                self.sheet = Sheet::None
                            }
                        }
                    }
                    Sheet::Text => {
                        let resp = ui.add(
                            TextEdit::multiline(&mut self.text)
                                .desired_width(410.)
                                .desired_rows(3)
                                .char_limit(140),
                        );
                        resp.request_focus();
                        if primary(ui, "添加").clicked() && !self.text.trim().is_empty() {
                            let mut s =
                                Shape::new(Tool::Text, self.text_pt, self.text_pt, self.col);
                            s.text = self.text.clone();
                            self.push_line(s);
                            self.sheet = Sheet::None
                        }
                    }
                    Sheet::Tools => {
                        for row in [
                            [Tool::Line, Tool::Poly, Tool::Box],
                            [Tool::Lob, Tool::Dribble, Tool::Marker],
                            [Tool::Area, Tool::View, Tool::Text],
                        ] {
                            ui.horizontal(|ui| {
                                for t in row {
                                    let (r, _) =
                                        ui.allocate_exact_size(vec2(131., 46.), Sense::hover());
                                    let line = !self.board() && t == Tool::Line;
                                    let label = if line { "静态直线" } else { t.caption() };
                                    if icons::action_badge(ui, r, t, label).clicked() {
                                        if line {
                                            self.motion = false;
                                        }
                                        self.choose(t);
                                        self.sheet = Sheet::None;
                                    }
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            for i in 0..6 {
                                if ui.add(Button::new("　　 ").fill(color(i))).clicked() {
                                    self.col = i;
                                    self.recolor();
                                    self.sheet = Sheet::None
                                }
                            }
                        });
                    }
                    Sheet::Keys => {
                        for (title, key) in [
                            ("播放或暂停", "空格"),
                            ("前后帧", "，　。"),
                            ("短跳或切换讲评", "←　→"),
                            ("快捷标记", "1　2　3　4"),
                            ("自定义标记", "5"),
                            ("起点、终点、定格", "I　O　M"),
                            ("传球、跑位、圈人、识别", "A　D　C　P"),
                            ("区域、视野、文字", "R　S　T"),
                            ("移动、修正脚点", "V　拖动"),
                            ("擦除、删除", "E　Del"),
                            (
                                "撤销、重做",
                                if cfg!(target_os = "macos") {
                                    "⌘ Z　⇧ ⌘ Z"
                                } else {
                                    "Ctrl Z　Ctrl Y"
                                },
                            ),
                            ("复制、粘贴图形", "Ctrl C　Ctrl V"),
                            ("选择多段", "Ctrl ＋ 点击"),
                            ("缩放、平移、复位", "滚轮　中键拖　双击"),
                            ("完成多边形", "双击或回车"),
                            ("专注、退出", "F　Esc"),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(tr(title));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.colored_label(MINT, localize(key).into_owned());
                                });
                            });
                        }
                    }
                    Sheet::Quit => {
                        let jobs = self.exporter.is_some() || self.clips.scanning();
                        ui.label(tr(if jobs {
                            "退出会停止正在进行的分析或导出。"
                        } else {
                            "有未保存的操作。"
                        }));
                        if ui.button(tr("返回")).clicked() {
                            self.sheet = Sheet::None;
                            self.quitting = false
                        }
                        if ui
                            .button(tr(if jobs {
                                "停止任务并退出"
                            } else {
                                "不保存并退出"
                            }))
                            .clicked()
                        {
                            // An explicit discard/abort is not a clean update boundary.
                            self.updates.discard_on_abort();
                            self.clips.stop();
                            if let Some(job) = &self.exporter {
                                job.cancel.store(true, Ordering::Relaxed);
                                let _ = job.done.recv_timeout(Duration::from_secs(5));
                            }
                            self.exporter = None;
                            self.dirty = false;
                            self.sheet = Sheet::None;
                            self.quitting = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close)
                        }
                    }
                    _ => {}
                }
            });
        if modal.should_close() && self.sheet == initial {
            self.sheet = Sheet::None;
            self.quitting = false
        }
    }

    pub(super) fn status(&mut self, ctx: &eg::Context) {
        if self.load.is_some() || self.relinking.is_some() {
            eg::Modal::new(Id::new("loading")).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr(if self.relinking.is_some() {
                        "正在核对原片"
                    } else {
                        "正在打开比赛"
                    }));
                    if ui.button(tr("取消")).clicked() {
                        if let Some(stop) = self.load_stop.take() {
                            stop.store(true, Ordering::Relaxed)
                        }
                        self.load = None;
                        self.relinking = None;
                    }
                });
            });
        }
        if let Some(job) = &self.exporter {
            Area::new(Id::new("progress"))
                .order(Order::Tooltip)
                .anchor(Align2::CENTER_BOTTOM, [0., -9.])
                .show(ctx, |ui| {
                    eg::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "{}　{}%",
                                tr(job.label),
                                job.percent.load(Ordering::Relaxed)
                            ));
                            if ui.button(tr("取消")).clicked() {
                                job.cancel.store(true, Ordering::Relaxed)
                            }
                        });
                    });
                });
        }
        if let Some((s, at)) = &self.message {
            let resumed = self.last_file.is_none()
                && ctx.input(|i| {
                    i.pointer.any_pressed()
                        || i.events
                            .iter()
                            .any(|e| matches!(e, eg::Event::Key { pressed: true, .. }))
                });
            if at.elapsed().as_secs_f32() > 4.0 || resumed {
                self.message = None;
                self.last_file = None;
                return;
            }
            let screen = ctx.screen_rect();
            let layout = shell::Console::new(screen.width(), screen.height());
            let x = if self.focus || self.empty() {
                0.
            } else {
                0.5 * (layout.dock - layout.pane)
            };
            let inset = if self.focus || self.board() || self.empty() {
                layout.bar
            } else {
                layout.track + layout.bar
            };
            Area::new(Id::new("notify"))
                .interactable(self.last_file.is_some())
                .anchor(Align2::CENTER_BOTTOM, [x, -inset - 7.])
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    eg::Frame::popup(ui.style())
                        .fill(SEL)
                        .inner_margin(7.)
                        .show(ui, |ui| {
                            ui.set_max_width(510.);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(localize(s).as_ref());
                                if let Some(path) = &self.last_file {
                                    if ui
                                        .button(tr(if path.is_dir() {
                                            "打开文件夹"
                                        } else {
                                            "查看文件"
                                        }))
                                        .clicked()
                                    {
                                        reveal(path)
                                    }
                                }
                            });
                        });
                });
        }
    }
}
#[cfg(target_os = "macos")]
pub(super) fn reveal(path: &Path) {
    let mut command = std::process::Command::new("/usr/bin/open");
    if !path.is_dir() {
        command.arg("-R");
    }
    let _ = command.arg(path).spawn();
}
#[cfg(windows)]
pub(super) fn reveal(path: &Path) {
    let mut command = std::process::Command::new("explorer.exe");
    if path.is_dir() {
        command.arg(path);
    } else {
        command.arg(format!("/select,{}", path.display()));
    }
    let _ = command.spawn();
}
fn edit_row(ui: &mut Ui, title: &str, s: &mut String) -> bool {
    ui.horizontal(|ui| {
        ui.label(tr(title));
        ui.add(TextEdit::singleline(s).desired_width(300.).char_limit(80))
            .changed()
    })
    .inner
}
