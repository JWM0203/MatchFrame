//! Local, opt-in support. The original JPEGs are embedded without a network request.
use super::*;

pub(super) fn heart(ui: &mut Ui, r: Rect, open: bool) -> Response {
    let title = tr("支持作者");
    let response = hitbox(ui, r, "support").on_hover_text(title);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), title));
    let hot = open || response.hovered() || response.has_focus();
    let p = ui.painter();
    let rose = C::from_rgb(255, 119, 158);
    bg(
        p,
        r,
        9.,
        if hot {
            C::from_rgb(90, 46, 65)
        } else {
            C::from_rgb(61, 40, 51)
        },
    );
    if open || response.has_focus() {
        edge(p, r, 9., rose);
    }

    // Mirror a curved half outline. A triangle fan preserves the notch at the top.
    let center = r.center();
    let scale = r.width().min(r.height()).min(36.) / 32.
        * if response.is_pointer_button_down_on() {
            0.91
        } else if hot {
            1.07
        } else {
            1.
        };
    let half = [
        (0., -5.2),
        (1.6, -7.),
        (3.3, -7.8),
        (5.2, -7.8),
        (7.2, -7.2),
        (8.8, -5.8),
        (9.8, -3.8),
        (9.9, -1.8),
        (9.3, 0.3),
        (8.1, 2.1),
        (6.1, 4.1),
        (3.3, 6.4),
        (0., 8.8),
    ];
    let mut path = Vec::with_capacity(2 * half.len() - 2);
    path.extend(half.iter().map(|&(x, y)| center + vec2(x, y) * scale));
    path.extend(
        half[1..half.len() - 1]
            .iter()
            .rev()
            .map(|&(x, y)| center + vec2(-x, y) * scale),
    );
    let mut mesh = Mesh::default();
    let light = C::from_rgb(255, 168, 194);
    mesh.colored_vertex(center, if hot { light } else { rose });
    for (i, &point) in path.iter().enumerate() {
        mesh.colored_vertex(point, if point.y < center.y - 2. { light } else { rose });
        mesh.add_triangle(0, i as u32 + 1, ((i + 1) % path.len()) as u32 + 1);
    }
    p.add(eg::Shape::mesh(mesh));
    p.add(eg::Shape::closed_line(path, Stroke::new(1_f32, rose)));
    response
}

struct Code {
    name: &'static str,
    jpeg: &'static [u8],
    color: C,
    // Symbol center and width in the untouched JPEG, excluding its uneven margins.
    center: Vec2,
    span: f32,
}

impl Code {
    fn texture(&self, ctx: &eg::Context) -> Option<TextureHandle> {
        let id = Id::new(("support-qr", self.name));
        if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
            return Some(tex);
        }
        let image = image::load_from_memory(self.jpeg).ok()?.into_rgb8();
        let size = [image.width() as usize, image.height() as usize];
        let tex = ctx.load_texture(
            self.name,
            ColorImage::from_rgb(size, image.as_raw()),
            TextureOptions::LINEAR,
        );
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        Some(tex)
    }

    fn paint(&self, ui: &Ui, card: Rect) {
        let p = ui.painter();
        bg(p, card, 13., BASE);
        edge(p, card, 13., EDGE);
        let side = card.width() - 16.;
        let white = Rect::from_min_size(card.min + vec2(8., 8.), vec2(side, side));
        bg(p, white, 8., C::WHITE);
        if let Some(tex) = self.texture(ui.ctx()) {
            // Center both symbols at the same scale and leave over four white
            // modules on all sides. Keep the full original image and aspect ratio.
            let k = side * 0.76 / self.span;
            let target = Rect::from_min_size(white.center() - self.center * k, tex.size_vec2() * k);
            p.image(tex.id(), target, rect(0., 0., 1., 1.), C::WHITE);
        } else {
            text(
                p,
                white.center(),
                Align2::CENTER_CENTER,
                tr("二维码不可用"),
                14.,
                INK,
            );
        }
        text(
            p,
            card.center_bottom() - vec2(0., 25.),
            Align2::CENTER_CENTER,
            tr(self.name),
            15.,
            self.color,
        );
    }
}

pub(super) fn content(ui: &mut Ui) {
    let codes = [
        Code {
            name: "支付宝",
            jpeg: include_bytes!("../../assets/support/author-support-qr.jpg"),
            color: C::from_rgb(126, 193, 255),
            center: vec2(283.5, 294.5),
            span: 549.,
        },
        Code {
            name: "微信支付",
            jpeg: include_bytes!("../../assets/support/author-support-wechat-qr.jpg"),
            color: C::from_rgb(94, 229, 166),
            center: vec2(199.5, 223.5),
            span: 347.,
        },
    ];
    let width = ui.available_width();
    let size = ((width.min(508.) - 28.) / 2.).floor();
    let (body, _) = ui.allocate_exact_size(vec2(width, size + 110.), Sense::hover());
    text(
        ui.painter(),
        body.center_top() + vec2(0., 26.),
        Align2::CENTER_CENTER,
        tr("开源不易，支持作者"),
        19.,
        WHITE,
    );
    for (i, code) in codes.iter().enumerate() {
        let x = body.center().x + if i == 0 { -size - 10. } else { 10. };
        code.paint(ui, rect(x, body.top() + 58., size, size + 42.));
    }
}
