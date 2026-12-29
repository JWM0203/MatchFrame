//! Build one vector display list for the viewport and lossless image export.
use crate::{domain::*, geo::*, sport::Field, vision::Candidate};
use anyhow::{Context, Result};
use egui::{pos2, vec2, Color32 as C, Pos2, Rect, Stroke, Vec2};
use image::RgbaImage;
pub const MINT: C = C::from_rgb(140, 239, 208);
pub const GOLD: C = C::from_rgb(255, 211, 102);
pub const INK: C = C::from_rgb(16, 28, 32);
pub const WHITE: C = C::from_rgb(246, 249, 248);
pub const TEAM: [C; 4] = [
    C::from_rgb(40, 115, 211),
    C::from_rgb(224, 75, 82),
    C::from_rgb(221, 168, 61),
    C::from_rgb(109, 121, 134),
];
pub fn color(index: usize) -> C {
    let [r, g, b] = PALETTE[index.min(5)];
    C::from_rgb(r, g, b)
}
fn opacity(c: C, v: f32) -> C {
    C::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (v.clamp(0., 1.) * 255.) as u8)
}
pub fn point(rect: Rect, [x, y]: P) -> Pos2 {
    rect.min + vec2(x * rect.width(), y * rect.height())
}
pub fn unit(rect: Rect, p: Pos2) -> P {
    [
        (p.x - rect.left()) / rect.width(),
        (p.y - rect.top()) / rect.height(),
    ]
}
pub fn fit(rect: Rect, ratio: f32) -> Rect {
    let w = rect.width().min(rect.height() * ratio);
    Rect::from_center_size(rect.center(), vec2(w, w / ratio))
}
pub fn control(r: Rect, s: &Shape) -> Pos2 {
    let (a, b) = (point(r, s.a), point(r, s.b));
    a + (b - a) * 0.5 + (b - a).rot90() * s.bend
}
pub fn set_bend(r: Rect, s: &mut Shape, p: Pos2) {
    let (a, b) = (point(r, s.a), point(r, s.b));
    let d = b - a;
    s.bend = ((p - a).dot(d.rot90()) / d.length_sq().max(1.)).clamp(-2., 2.)
}
pub fn path(r: Rect, s: &Shape) -> Vec<Pos2> {
    let (a, b, c) = (point(r, s.a), point(r, s.b), control(r, s));
    if s.bend == 0.0 && s.tool != Tool::Dribble {
        return vec![a, b];
    }
    (0..=40)
        .map(|i| {
            let t = i as f32 / 40.;
            let mut p = a + (c - a) * (2. * t * (1. - t)) + (b - a) * (t * t);
            if s.tool == Tool::Dribble {
                p += (b - a).normalized().rot90() * (t * 31.416).sin() * r.width() * 0.004
            }
            p
        })
        .collect()
}
pub fn hit(r: Rect, s: &Shape, p: Pos2) -> bool {
    let a = point(r, s.a);
    let b = point(r, s.b);
    let tol = 10f32.max(r.width() * 0.008);
    if a.distance(p) < tol || b.distance(p) < tol {
        return true;
    }
    let near = |a: Pos2, b: Pos2| {
        let d = b - a;
        (a + d * ((p - a).dot(d) / d.length_sq().max(0.1)).clamp(0., 1.)).distance(p) < tol
    };
    match s.tool {
        Tool::Ring | Tool::Area | Tool::Box => Rect::from_two_pos(a, b).expand(6.).contains(p),
        Tool::Text => p.distance(a) < 35.,
        Tool::View => near(a, b),
        Tool::Poly => s
            .points
            .iter()
            .zip(s.points.iter().cycle().skip(1))
            .any(|(x, y)| near(point(r, *x), point(r, *y))),
        _ => path(r, s).windows(2).any(|w| near(w[0], w[1])),
    }
}
enum Cmd {
    Trace(Vec<Pos2>, f32, C),
    Fill(Vec<Pos2>, C),
    Text(Pos2, String, f32, C),
}
pub struct Scene {
    cmd: Vec<Cmd>,
    pub rect: Rect,
}
fn ellipse(p: Pos2, d: Vec2) -> Vec<Pos2> {
    static UNIT: std::sync::LazyLock<[Vec2; 65]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|i| {
            let a = i as f32 * std::f32::consts::TAU / 64.;
            vec2(a.cos(), a.sin())
        })
    });
    UNIT.iter().map(|&v| p + v * d).collect()
}
impl Scene {
    pub fn new(r: Rect) -> Self {
        Self {
            cmd: vec![],
            rect: r,
        }
    }
    fn mul(&self) -> f32 {
        (self.rect.width() / 1500.).clamp(0.32, 4.)
    }
    fn trace(&mut self, p: Vec<Pos2>, w: f32, c: C) {
        if p.len() >= 2 {
            self.cmd.push(Cmd::Trace(p, w, c))
        }
    }
    fn poly(&mut self, p: Vec<Pos2>, c: C) {
        if p.len() >= 3 {
            self.cmd.push(Cmd::Fill(p, c))
        }
    }
    fn line(&mut self, a: Pos2, b: Pos2, w: f32, c: C) {
        self.trace(vec![a, b], w, c)
    }
    fn label(&mut self, p: Pos2, s: &str, sz: f32, c: C) {
        self.cmd.push(Cmd::Text(p, s.to_string(), sz, c))
    }
    fn dot(&mut self, p: Pos2, r: f32, c: C) {
        self.poly(ellipse(p, Vec2::splat(r)), c)
    }
    fn rectangle(&mut self, r: Rect, c: C) {
        self.poly(
            vec![
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ],
            c,
        )
    }
    fn arrow(&mut self, points: Vec<Pos2>, width: f32, c: C, dashed: bool, head: bool) {
        let m = self.mul();
        let last = points.len() - 1;
        let b = points[last];
        let d = (b - points[last - 1]).normalized();
        let mut path = points;
        let len = (width * 4.9).min((b - path[0]).length() * 0.4);
        if head {
            while path.len() > 1 && (b - *path.last().unwrap()).length() < len * 0.70 {
                path.pop();
            }
            path.push(b - d * len * 0.70)
        }
        for (offset, w, col) in [
            (vec2(1., 2.) * m, width + 2. * m, C::from_black_alpha(91)),
            (Vec2::ZERO, width, c),
        ] {
            let v: Vec<_> = path.iter().map(|p| *p + offset).collect();
            if dashed {
                let mut rem = 0f32;
                let mut on = true;
                for xy in v.windows(2) {
                    let delta = xy[1] - xy[0];
                    let l = delta.length();
                    let mut i = 0.;
                    while i < l {
                        if rem < 0.0001 {
                            rem = if on { 15. * m } else { 12. * m }
                        }
                        let k = (l - i).min(rem);
                        if i + k <= i {
                            break;
                        }
                        if on {
                            self.line(
                                xy[0] + delta * (i / l),
                                xy[0] + delta * ((i + k) / l),
                                w,
                                col,
                            )
                        }
                        i += k;
                        rem -= k;
                        if rem < 0.0001 {
                            on = !on
                        }
                    }
                }
            } else {
                self.trace(v, w, col)
            }
            if head {
                let base = b + offset - d * len;
                self.poly(
                    vec![
                        b + offset,
                        base + d.rot90() * len * 0.48,
                        base + d * len * 0.17,
                        base - d.rot90() * len * 0.48,
                    ],
                    col,
                )
            }
        }
    }
    pub fn shape(&mut self, s: &Shape) {
        let r = self.rect;
        let m = self.mul();
        let c = opacity(color(s.color), s.opacity);
        let w = m * s.thick;
        let (a, b) = (point(r, s.a), point(r, s.b));
        let bb = Rect::from_two_pos(a, b);
        match s.tool {
            Tool::Target => {
                let radius = (r.width() * 0.0168).max(10.);
                let radius_y = radius * 0.325;
                let lens = vec2(radius, radius_y);
                let ring = ellipse(a, lens);
                self.trace(
                    ellipse(a + vec2(0., m * 1.8), lens),
                    m * 6.2,
                    C::from_black_alpha(140),
                );
                self.trace(ring, m * 3.4, c);
                self.trace(ellipse(a, lens * 0.81), m * 1.6, opacity(WHITE, 0.87));
                // A pair of short travelling marks is legible even when the feet are still.
                for offset in [0., std::f32::consts::PI] {
                    let arc = (0..=14)
                        .map(|i| {
                            let k = s.angle + offset + 0.059 * i as f32;
                            a + vec2(k.cos() * radius, k.sin() * radius_y) * 1.24
                        })
                        .collect();
                    self.trace(arc, m * 3.4, WHITE)
                }
                for side in [-1., 1.] {
                    let tip = a + vec2(radius * side * 1.14, 0.);
                    self.poly(
                        vec![
                            tip,
                            tip + vec2(8. * side * m, -4. * m),
                            tip + vec2(8. * side * m, 4. * m),
                        ],
                        c,
                    )
                }
            }
            Tool::Spotlight => {
                let half = (r.width() * 0.016).max(9.);
                let height = r.height() * 0.168;
                let trail: Vec<_> = s.points.iter().map(|&pt| point(r, pt)).collect();
                for (i, seg) in trail.windows(2).enumerate() {
                    let fade = 1. - i as f32 / trail.len() as f32;
                    self.line(seg[0], seg[1], w * fade + 1., opacity(c, fade * 0.84));
                }
                for k in 0..24 {
                    let y = k as f32 / 24.;
                    let a0 = a - vec2(0., height * y);
                    let b0 = a - vec2(0., height * (y + 1. / 24.));
                    let l = vec2(half * (0.86 + y * 0.4), 0.);
                    let l2 = vec2(half * (0.86 + (y + 1. / 24.) * 0.4), 0.);
                    self.poly(
                        vec![a0 - l, a0 + l, b0 + l2, b0 - l2],
                        opacity(c, 0.27 * (1. - y)),
                    );
                }
                let ring = ellipse(a, vec2(half, half * 0.29));
                self.poly(ring.clone(), opacity(c, 0.23));
                self.trace(ring.clone(), w + 2. * m, C::from_black_alpha(95));
                self.trace(ring, w, c);
                self.trace(
                    ellipse(a, vec2(half * 1.22, half * 0.39)),
                    m * 1.8,
                    opacity(c, 0.65),
                );
            }
            Tool::Ring => {
                let p = ellipse(bb.center(), bb.size() * 0.5);
                self.trace(p.clone(), w + 3. * m, C::from_black_alpha(96));
                self.trace(p, w, c)
            }
            Tool::Area | Tool::Box | Tool::Poly => {
                let mut p = if s.tool == Tool::Poly {
                    s.points.iter().map(|&x| point(r, x)).collect()
                } else {
                    vec![a, pos2(b.x, a.y), b, pos2(a.x, b.y)]
                };
                if s.tool != Tool::Box {
                    self.poly(p.clone(), opacity(color(s.color), s.opacity * 0.25))
                }
                if let Some(&first) = p.first() {
                    p.push(first)
                }
                self.trace(p, w, c)
            }
            Tool::View => {
                let v = b - a;
                let mut p = vec![a];
                for i in -24..=24 {
                    let t = i as f32 / 48. * s.angle.to_radians();
                    p.push(a + v * t.cos() + v.rot90() * t.sin())
                }
                p.push(a);
                self.poly(p.clone(), opacity(color(s.color), s.opacity * 0.22));
                self.trace(p, w * 0.8, c)
            }
            Tool::Text => {
                let mut y = 0.;
                let size = m * (15. + s.thick * 3.);
                for line in s.text.lines() {
                    let p = a + vec2(0., y);
                    let width = line
                        .chars()
                        .map(|v| if v.is_ascii() { 0.6 } else { 1.0 })
                        .sum::<f32>()
                        * size;
                    self.rectangle(
                        Rect::from_center_size(p, vec2(width + size * 0.74, size * 1.36)),
                        C::from_black_alpha(168),
                    );
                    self.label(p, line, size, c);
                    y += size * 1.36;
                }
            }
            _ => self.arrow(path(r, s), w, c, s.tool == Tool::Run, s.tool != Tool::Line),
        }
    }
    pub fn pitch(&mut self, f: &Field) {
        let r = self.rect;
        let m = self.mul();
        let white = C::from_rgba_unmultiplied(188, 226, 216, 168);
        self.rectangle(r.expand(0.5), C::from_rgb(29, 72, 62));
        for k in (0..12).step_by(2) {
            self.rectangle(
                Rect::from_min_size(
                    point(r, [k as f32 / 12., 0.]),
                    vec2(r.width() / 12., r.height()),
                ),
                C::from_white_alpha(6),
            )
        }
        for (a, b) in &f.lines {
            self.line(point(r, *a), point(r, *b), m * 2.5, white)
        }
        for &(p, d) in &f.circles {
            self.trace(
                ellipse(point(r, p), vec2(d[0] * r.width(), d[1] * r.height())),
                m * 2.5,
                white,
            )
        }
    }
    pub fn page(&mut self, page: &Page, board: bool, amount: f32) {
        self.guides(page, board, amount);
        for s in page.lines(board) {
            self.shape(s)
        }
        self.markers(page, board, amount);
    }
    pub fn guides(&mut self, page: &Page, board: bool, amount: f32) {
        let r = self.rect;
        let m = self.mul();
        if board {
            for t in &page.tokens {
                if !page.visible(t) {
                    continue;
                }
                if t.home != t.plan && amount > 0. {
                    let a = point(r, t.home);
                    let b = point(r, t.plan);
                    self.trace(
                        ellipse(a, Vec2::splat(23. * m)),
                        2.2 * m,
                        C::from_white_alpha(128),
                    );
                    if a.distance(b) > m * 45. {
                        self.arrow(
                            vec![a, b - (b - a).normalized() * 34. * m],
                            5. * m,
                            GOLD,
                            true,
                            true,
                        )
                    }
                }
            }
        }
    }
    pub fn markers(&mut self, page: &Page, board: bool, amount: f32) {
        let r = self.rect;
        let m = self.mul();
        for t in &page.tokens {
            let col = TEAM[t.team];
            if board {
                if !page.visible(t) {
                    continue;
                }
                let p = point(r, mix(t.home, t.plan, amount));
                let radius = if t.team == 2 { 14. * m } else { 31. * m };
                self.dot(
                    p + vec2(0., 5.) * m,
                    radius + 4. * m,
                    C::from_black_alpha(85),
                );
                self.dot(p, radius + 2.9 * m, WHITE);
                self.dot(p, radius, if t.team == 2 { INK } else { col });
                if t.team == 2 {
                    self.dot(p, 6.5 * m, WHITE)
                } else {
                    self.label(
                        p,
                        &t.name,
                        if t.name.chars().count() > 2 {
                            17. * m
                        } else {
                            28. * m
                        },
                        WHITE,
                    )
                }
            } else if let Some(foot) = t.foot {
                let p = point(r, foot);
                let ring = ellipse(p, vec2(32., 9.) * m);
                self.trace(ring.clone(), 7.2 * m, C::from_black_alpha(111));
                self.trace(
                    ring,
                    4.6 * m,
                    match t.team {
                        0 => MINT,
                        1 => GOLD,
                        2 => WHITE,
                        _ => WHITE,
                    },
                );
                if !t.name.is_empty() {
                    let pos = p + vec2(0., 24.) * m;
                    let dx = 24f32.max(t.name.chars().count() as f32 * 11.);
                    self.rectangle(Rect::from_center_size(pos, vec2(dx + 8., 22.) * m), col);
                    self.label(pos, &t.name, 16. * m, WHITE)
                }
            }
        }
    }
    pub fn candidates(&mut self, boxes: &[Candidate]) {
        let r = self.rect;
        for b in boxes {
            let bb = Rect::from_center_size(
                point(r, [b.x, b.y]),
                vec2(r.width() * b.w, r.height() * b.h),
            )
            .expand(2.);
            for flip in [-1., 1.] {
                for fy in [-1., 1.] {
                    let pt = bb.center() + vec2(flip * bb.width() / 2., fy * bb.height() / 2.);
                    let q = vec![
                        pt - vec2(flip * bb.width().min(16.) * 0.42, 0.),
                        pt,
                        pt - vec2(0., fy * bb.height().min(24.) * 0.36),
                    ];
                    self.trace(q.clone(), 3.8 * self.mul(), INK);
                    self.trace(q, 2.3 * self.mul(), MINT)
                }
            }
        }
    }
    pub fn into_shapes(self, p: &egui::Painter) -> impl Iterator<Item = egui::Shape> + '_ {
        self.cmd.into_iter().map(move |cmd| match cmd {
            Cmd::Trace(v, w, c) => egui::Shape::line(v, Stroke::new(w, c)),
            Cmd::Fill(v, c) => egui::Shape::convex_polygon(v, c, Stroke::NONE),
            Cmd::Text(pt, t, s, c) => {
                let galley = p.layout_no_wrap(t, egui::FontId::proportional(s), c);
                let pos = egui::Align2::CENTER_CENTER
                    .anchor_size(pt, galley.size())
                    .min;
                egui::Shape::galley(pos, galley, c)
            }
        })
    }
    pub fn paint(self, p: &egui::Painter) {
        if !self.cmd.is_empty() {
            // Painter::extend holds the egui context lock while consuming the
            // iterator. Resolve labels first because font layout takes it too.
            if self.cmd.iter().any(|c| matches!(c, Cmd::Text(..))) {
                let shapes: Vec<_> = self.into_shapes(p).collect();
                p.extend(shapes);
            } else {
                p.extend(self.into_shapes(p));
            }
        }
    }
    pub fn raster(&self, img: &mut RgbaImage) -> Result<()> {
        use tiny_skia as sk;
        let (w, h) = img.dimensions();
        let mut px = sk::PixmapMut::from_bytes(img.as_mut(), w, h).context("图像尺寸异常")?;
        let paint = |c: C| {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            let mut p = sk::Paint::default();
            p.set_color_rgba8(r, g, b, a);
            p.anti_alias = true;
            p
        };
        for cmd in &self.cmd {
            match cmd {
                Cmd::Trace(v, _, _) | Cmd::Fill(v, _) => {
                    let mut b = sk::PathBuilder::new();
                    b.move_to(v[0].x, v[0].y);
                    for p in &v[1..] {
                        b.line_to(p.x, p.y)
                    }
                    match cmd {
                        Cmd::Trace(_, w, c) => {
                            if let Some(path) = b.finish() {
                                px.stroke_path(
                                    &path,
                                    &paint(*c),
                                    &sk::Stroke {
                                        width: *w,
                                        line_cap: sk::LineCap::Round,
                                        line_join: sk::LineJoin::Round,
                                        ..Default::default()
                                    },
                                    sk::Transform::identity(),
                                    None,
                                )
                            }
                        }
                        Cmd::Fill(_, c) => {
                            b.close();
                            if let Some(path) = b.finish() {
                                px.fill_path(
                                    &path,
                                    &paint(*c),
                                    sk::FillRule::Winding,
                                    sk::Transform::identity(),
                                    None,
                                )
                            }
                        }
                        _ => {}
                    }
                }
                Cmd::Text(pos, t, size, c) => {
                    use ab_glyph::{Font, FontArc, ScaleFont};
                    static F: std::sync::OnceLock<Option<FontArc>> = std::sync::OnceLock::new();
                    let face = F
                        .get_or_init(|| {
                            std::fs::read(font_path())
                                .ok()
                                .and_then(|b| FontArc::try_from_vec(b).ok())
                        })
                        .as_ref()
                        .context("系统字体无法加载")?;
                    let scaled = face.as_scaled(size * 1.22);
                    let width = t
                        .chars()
                        .map(|k| scaled.h_advance(scaled.glyph_id(k)))
                        .sum::<f32>();
                    let mut x = pos.x - width * 0.5;
                    for k in t.chars() {
                        let id = scaled.glyph_id(k);
                        let g = id.with_scale_and_position(
                            scaled.scale(),
                            ab_glyph::point(x, pos.y + (scaled.ascent() + scaled.descent()) * 0.5),
                        );
                        if let Some(out) = face.outline_glyph(g) {
                            let bb = out.px_bounds();
                            out.draw(|dx, dy, cov| {
                                let ix = dx as i32 + bb.min.x as i32;
                                let iy = dy as i32 + bb.min.y as i32;
                                if ix >= 0 && iy >= 0 && ix < w as i32 && iy < h as i32 {
                                    let p = (iy as usize * w as usize + ix as usize) * 4;
                                    let a = cov * c.a() as f32 / 255.;
                                    let src = c.to_srgba_unmultiplied();
                                    let dest = px.data_mut();
                                    for j in 0..3 {
                                        dest[p + j] = (src[j] as f32 * a
                                            + dest[p + j] as f32 * (1. - a))
                                            .round()
                                            as u8
                                    }
                                }
                            })
                        }
                        x += scaled.h_advance(id);
                    }
                }
            }
        }
        Ok(())
    }
}
#[cfg(target_os = "macos")]
pub fn font_path() -> std::path::PathBuf {
    "/System/Library/Fonts/Hiragino Sans GB.ttc".into()
}
#[cfg(windows)]
pub fn font_path() -> std::path::PathBuf {
    let d = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");
    ["msyh.ttc", "msyh.ttf", "simhei.ttf", "segoeui.ttf"]
        .iter()
        .map(|n| d.join(n))
        .find(|p| p.is_file())
        .unwrap_or_default()
}
/// Burn only saved annotations into the original pixels. Selection handles and detector boxes are UI only.
pub fn annotate(project: &Project, t: crate::media::Tick, img: &mut RgbaImage) -> Result<()> {
    let mut scene = Scene::new(Rect::from_min_size(
        Pos2::ZERO,
        vec2(img.width() as f32, img.height() as f32),
    ));
    if let Some(page) = project.pages.get(&t) {
        scene.page(page, false, 0.)
    }
    for shape in project.region_ink(t) {
        scene.shape(&shape)
    }
    if scene.cmd.is_empty() {
        return Ok(());
    }
    scene.raster(img)
}
pub fn still(im: &RgbaImage, page: &Page) -> Result<RgbaImage> {
    let mut img = im.clone();
    let mut scene = Scene::new(Rect::from_min_size(
        Pos2::ZERO,
        vec2(im.width() as f32, im.height() as f32),
    ));
    scene.page(page, false, 0.);
    scene.raster(&mut img)?;
    Ok(img)
}

pub fn tactics(f: &Field, page: &Page, plan: bool) -> Result<RgbaImage> {
    let w = 1800;
    let h = (w as f32 * f.dimensions[1] / f.dimensions[0]) as u32;
    let mut img = RgbaImage::from_pixel(w + 140, h + 140, image::Rgba([17, 45, 41, 255]));
    let mut scene = Scene::new(Rect::from_min_size(
        pos2(70., 70.),
        vec2(w as f32, h as f32),
    ));
    scene.pitch(f);
    scene.page(page, true, plan as u8 as f32);
    scene.label(
        pos2(158., 33.),
        if plan {
            "跑位推演"
        } else if page.pairs.is_empty() {
            "站位示意"
        } else {
            "定格投影"
        },
        25.,
        MINT,
    );
    scene.raster(&mut img)?;
    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_with_both_text_and_strokes_finishes_in_one_frame() {
        let (send, recv) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ctx = egui::Context::default();
            let output = ctx.run(Default::default(), |ctx| {
                let p = ctx.layer_painter(egui::LayerId::background());
                let mut scene = Scene::new(Rect::from_min_size(Pos2::ZERO, vec2(600., 400.)));
                scene.line(pos2(12., 20.), pos2(90., 26.), 2., WHITE);
                scene.label(pos2(90., 36.), "10", 14., WHITE);
                scene.paint(&p);
            });
            let _ = send.send(output.shapes.len());
        });
        let count = recv
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("font layout inside a locked paint list");
        assert!(count >= 2);
    }
}
