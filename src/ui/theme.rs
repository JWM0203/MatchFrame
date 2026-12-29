use super::*;
pub const PANEL: C = C::from_rgb(28, 34, 38);
pub const RAIL: C = C::from_rgb(29, 36, 40);
pub const MID: C = C::from_rgb(40, 49, 54);
pub const BG: C = C::from_rgb(15, 19, 22);
pub const BASE: C = C::from_rgb(23, 29, 33);
pub const EDGE: C = C::from_rgb(51, 61, 67);
pub const DIM: C = C::from_rgb(165, 182, 193);
pub const SEL: C = C::from_rgb(34, 60, 59);
pub const RED: C = C::from_rgb(255, 135, 130);
pub const DOTS: [C; 5] = [
    MINT,
    C::from_rgb(255, 185, 112),
    C::from_rgb(137, 189, 254),
    C::from_rgb(192, 173, 251),
    C::from_rgb(134, 156, 170),
];
pub fn setup(ctx: &eg::Context) {
    let mut f = FontDefinitions::default();
    if let Ok(b) = std::fs::read(font_path()) {
        f.font_data.insert(
            "zh".into(),
            FontData::from_owned(b)
                .tweak(FontTweak {
                    scale: 1.08,
                    ..Default::default()
                })
                .into(),
        );
        for style in [FontFamily::Proportional, FontFamily::Monospace] {
            f.families.get_mut(&style).unwrap().insert(1, "zh".into());
        }
    }
    #[cfg(windows)]
    if let Ok(b) = std::fs::read(r"C:\Windows\Fonts\segmdl2.ttf") {
        f.font_data
            .insert("fluent".into(), FontData::from_owned(b).into());
        f.families
            .insert(FontFamily::Name("icons".into()), vec!["fluent".into()]);
    }
    #[cfg(target_os = "macos")]
    if let Ok(symbols) = std::fs::read("/System/Library/Fonts/Apple Symbols.ttf") {
        f.font_data
            .insert("symbols".into(), FontData::from_owned(symbols).into());
        f.families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .push("symbols".into());
    }
    ctx.set_fonts(f);
    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.09;
    let mut v = Visuals::dark();
    v.override_text_color = Some(WHITE);
    v.window_fill = PANEL;
    v.panel_fill = PANEL;
    v.extreme_bg_color = BG;
    v.selection.bg_fill = SEL;
    v.selection.stroke = Stroke::new(1_f32, MINT);
    v.widgets.active.bg_fill = SEL;
    v.widgets.inactive.weak_bg_fill = MID;
    v.widgets.hovered.weak_bg_fill = EDGE;
    v.window_stroke = Stroke::new(1_f32, EDGE);
    style.visuals = v;
    style.spacing.button_padding = vec2(10., 6.);
    style.spacing.item_spacing = vec2(7., 8.);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    style.spacing.interact_size.y = 31.;
    ctx.set_style(style);
}
pub fn raw_text(p: &Painter, at: Pos2, align: Align2, s: impl ToString, sz: f32, c: C) {
    p.text(at, align, s, FontId::proportional(sz), c);
}
pub fn text(p: &Painter, at: Pos2, align: Align2, s: impl ToString, sz: f32, c: C) {
    let s = s.to_string();
    let label = localize(&s);
    p.text(at, align, label.as_ref(), FontId::proportional(sz), c);
}
pub fn icon(p: &Painter, at: Pos2, glyph: char, size: f32, c: C) {
    let pts: &[(f32, f32)] = match glyph {
        '\u{e8a4}' => &[
            (-5., -7.),
            (5., -7.),
            (5., 7.),
            (0., 3.),
            (-5., 7.),
            (-5., -7.),
        ],
        '\u{e8b7}' => &[
            (-7., -5.),
            (-2., -5.),
            (0., -3.),
            (7., -3.),
            (7., 6.),
            (-7., 6.),
            (-7., -5.),
        ],
        _ => &[],
    };
    if !pts.is_empty() {
        p.add(eg::Shape::line(
            pts.iter()
                .map(|&(x, y)| at + vec2(x, y) * (size / 16.))
                .collect(),
            Stroke::new(size * 0.095, c),
        ));
        return;
    }
    #[cfg(target_os = "macos")]
    let (glyph, font) = (
        match glyph {
            '\u{e100}' => "|◀",
            '\u{e101}' => "▶|",
            '\u{e70d}' => "▼",
            '\u{e70e}' => "▲",
            '\u{e70f}' => "✎",
            '\u{e710}' => "+",
            '\u{e711}' => "×",
            '\u{e712}' => "…",
            '\u{e713}' => "⚙",
            '\u{e714}' | '\u{e8b2}' => "▶",
            '\u{e71c}' => "▽",
            '\u{e721}' => "⌕",
            '\u{e722}' => "▣",
            '\u{e740}' => "⛶",
            '\u{e74d}' => "−",
            '\u{e74f}' => "♪×",
            '\u{e765}' => "⌘",
            '\u{e767}' => "♪",
            '\u{e768}' => "▶",
            '\u{e769}' => "Ⅱ",
            '\u{e7a6}' => "↪",
            '\u{e7a7}' => "↩",
            '\u{e81c}' => "◷",
            '\u{e890}' => "◉",
            '\u{e892}' => "◀◀",
            '\u{e893}' => "▶▶",
            '\u{e896}' => "↑",
            '\u{e8a0}' => "⊞",
            '\u{e8c6}' => "☰",
            '\u{e8c8}' => "⧉",
            '\u{ed1a}' => "○",
            _ => "•",
        },
        FontId::proportional(size),
    );
    #[cfg(windows)]
    let font = FontId::new(size, FontFamily::Name("icons".into()));
    p.text(at, Align2::CENTER_CENTER, glyph, font, c);
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn bg(p: &Painter, r: Rect, radius: f32, c: C) {
    p.rect_filled(r, radius, c);
}
pub fn edge(p: &Painter, r: Rect, rad: f32, col: C) {
    p.rect_stroke(r, rad, Stroke::new(1_f32, col), StrokeKind::Inside);
}
pub fn rule(p: &Painter, a: Pos2, b: Pos2) {
    p.line_segment([a, b], Stroke::new(1_f32, EDGE));
}
pub fn hitbox(ui: &mut Ui, r: Rect, tag: &str) -> Response {
    let id = ui.id().with((r.min.x as i32, r.min.y as i32, tag));
    ui.interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
pub fn glyph(ui: &mut Ui, r: Rect, g: char, tip: &str, on: bool) -> Response {
    let resp = hitbox(ui, r, tip).on_hover_text(localize(tip).into_owned());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr(tip)));
    let h = resp.hovered();
    if on || h {
        bg(ui.painter(), r, 7., if on { SEL } else { MID })
    }
    icon(
        ui.painter(),
        r.center(),
        g,
        16.,
        if on {
            MINT
        } else if h {
            WHITE
        } else {
            DIM
        },
    );
    resp
}
pub fn button(ui: &mut Ui, r: Rect, label: &str, style: u8) -> Response {
    let resp = hitbox(ui, r, label);
    if !label.is_empty() {
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr(label)));
    }
    let h = resp.hovered();
    let (b, f) = match style {
        1 => (if h { C::from_rgb(177, 244, 222) } else { MINT }, INK),
        2 => (if h { C::from_rgb(48, 81, 77) } else { SEL }, MINT),
        3 => (if h { EDGE } else { MID }, WHITE),
        _ => (
            if h { MID } else { C::TRANSPARENT },
            if h { WHITE } else { DIM },
        ),
    };
    bg(ui.painter(), r, 6., b);
    text(
        ui.painter(),
        r.center(),
        Align2::CENTER_CENTER,
        label,
        if language::language() == Language::En && r.width() <= 66. {
            11.5
        } else {
            13.5
        },
        f,
    );
    resp
}
pub fn tex(ctx: &eg::Context, img: &image::RgbaImage) -> TextureHandle {
    ctx.load_texture(
        "preview",
        ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ),
        TextureOptions::LINEAR,
    )
}
pub fn primary(ui: &mut Ui, name: &str) -> Response {
    ui.add(
        Button::new(RichText::new(tr(name)).color(INK).strong())
            .fill(MINT)
            .min_size(vec2(78., 32.)),
    )
}
pub fn files() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter(tr("比赛录像"), &["mp4", "m4v", "mov"])
}
pub fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.into()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}
