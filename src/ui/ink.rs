//! Keep only the current drawing's immutable vector geometry. A handle drag
//! can leave both the preceding and following paths intact and in z-order.
use super::*;

#[derive(Default)]
pub(super) struct InkCache(Option<Layer>);

struct Layer {
    view: Rect,
    clip: Rect,
    scale: f32,
    lines: Vec<Shape>,
    editing: Option<usize>,
    under: Vec<eg::Shape>,
    over: Vec<eg::Shape>,
}
impl Layer {
    fn reuse(
        &self,
        view: Rect,
        clip: Rect,
        scale: f32,
        lines: &[Shape],
        editing: Option<usize>,
    ) -> bool {
        self.view == view
            && self.clip == clip
            && self.scale == scale
            && self.editing == editing
            && self.lines.len() == lines.len()
            && self
                .lines
                .iter()
                .zip(lines)
                .enumerate()
                .all(|(i, (a, b))| Some(i) == editing || a == b)
    }
}

fn mesh(p: &Painter, r: Rect, lines: &[Shape]) -> Vec<eg::Shape> {
    if lines.is_empty() {
        return vec![];
    }
    let mut scene = Scene::new(r);
    for s in lines {
        scene.shape(s)
    }
    let shapes = scene
        .into_shapes(p)
        .map(|shape| eg::epaint::ClippedShape {
            clip_rect: p.clip_rect(),
            shape,
        })
        .collect();
    p.ctx()
        .tessellate(shapes, p.ctx().pixels_per_point())
        .into_iter()
        .filter_map(|part| match part.primitive {
            eg::epaint::Primitive::Mesh(m) => Some(eg::Shape::mesh(m)),
            _ => None,
        })
        .collect()
}
impl InkCache {
    pub(super) fn clear(&mut self) {
        self.0 = None;
    }
    pub(super) fn paint(&mut self, p: &Painter, r: Rect, lines: &[Shape], editing: Option<usize>) {
        let clip = p.clip_rect();
        let scale = p.ctx().pixels_per_point();
        if !self
            .0
            .as_ref()
            .is_some_and(|layer| layer.reuse(r, clip, scale, lines, editing))
        {
            let split = editing.unwrap_or(lines.len());
            self.0 = Some(Layer {
                view: r,
                clip,
                scale,
                lines: lines.to_vec(),
                editing,
                under: mesh(p, r, &lines[..split]),
                over: mesh(p, r, editing.map_or(&[], |i| &lines[i + 1..])),
            });
        }
        let layer = self.0.as_ref().unwrap();
        p.extend(layer.under.iter().cloned());
        if let Some(i) = editing {
            let mut scene = Scene::new(r);
            scene.shape(&lines[i]);
            scene.paint(p);
            p.extend(layer.over.iter().cloned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_tracks_view_scale_z_order_and_neighbors() {
        let view = Rect::from_min_size(Pos2::ZERO, vec2(500., 300.));
        let mut lines = vec![Shape::new(Tool::Pass, [0., 0.], [1., 1.], 1); 3];
        let layer = Layer {
            view,
            clip: view,
            scale: 1.,
            lines: lines.clone(),
            editing: Some(1),
            under: vec![],
            over: vec![],
        };
        lines[1].a = [0.5, 0.6];
        assert!(layer.reuse(view, view, 1., &lines, Some(1)));
        assert!(!layer.reuse(view, view, 1., &lines, None));
        assert!(!layer.reuse(view, view, 2., &lines, Some(1)));
        assert!(!layer.reuse(view.expand(1.), view, 1., &lines, Some(1)));
        assert!(!layer.reuse(view, view.shrink(1.), 1., &lines, Some(1)));
        lines[2].color = 4;
        assert!(!layer.reuse(view, view, 1., &lines, Some(1)));
    }
}
