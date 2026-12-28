//! Original vector badges. The same visual vocabulary is used on the rail and in the tool palette.
use super::*;

pub(super) fn badge(p: &Painter, r: Rect, tool: Tool, active: bool) {
    let ctr = r.center();
    let scale = (r.width().min(r.height()) / 24.).clamp(0.58, 1.);
    let pt = |x: f32, y: f32| ctr + vec2(x - 12., y - 12.) * scale;
    let stroke = |n: f32, c: C| Stroke::new((n * scale).max(1.), c);
    let base = if active {
        MINT
    } else {
        C::from_rgb(208, 221, 227)
    };
    let lime = if active { WHITE } else { MINT };
    let gold = if active { WHITE } else { GOLD };
    let trace = |v: &[(f32, f32)], s: f32, c: C| {
        p.add(eg::Shape::line(
            v.iter().map(|&(x, y)| pt(x, y)).collect(),
            stroke(s, c),
        ));
    };
    let fill = |v: &[(f32, f32)], c: C| {
        p.add(eg::Shape::convex_polygon(
            v.iter().map(|&(x, y)| pt(x, y)).collect(),
            c,
            Stroke::NONE,
        ));
    };
    let pip = |x: f32, y: f32, c: C| {
        p.circle_filled(pt(x, y), 3.05 * scale, PANEL);
        p.circle_filled(pt(x, y), 2.08 * scale, c);
    };
    let oval = |x: f32, y: f32, w: f32, h: f32, c: C, n: f32| {
        p.add(eg::Shape::ellipse_stroke(
            pt(x, y),
            vec2(w, h) * scale,
            stroke(n, c),
        ));
    };
    match tool {
        Tool::Pass => {
            trace(
                &[
                    (4., 18.),
                    (5.5, 14.),
                    (8., 10.),
                    (11.5, 7.6),
                    (15., 6.6),
                    (19., 6.6),
                ],
                1.9,
                base,
            );
            fill(&[(15.5, 2.8), (22., 6.7), (15., 10.4)], base);
            pip(4., 18., lime)
        }
        Tool::Run => {
            for (x, y) in [(4., 19.), (8., 15.), (12., 11.)] {
                trace(&[(x, y), (x + 2., y - 2.)], 2.25, gold)
            }
            trace(&[(13., 4.5), (19.5, 4.5), (19.5, 11.)], 2., base);
            trace(&[(15., 9.), (19., 5.)], 2., base)
        }
        Tool::Select => {
            trace(
                &[(4.5, 3.), (20., 13.), (12.6, 14.), (8., 20.5), (4.5, 3.)],
                1.8,
                base,
            );
            trace(&[(13., 15.), (17.5, 21.)], 1.95, lime)
        }
        Tool::Ring | Tool::Target | Tool::Spotlight => {
            oval(
                12.,
                14.3,
                8.9,
                4.,
                if tool == Tool::Target { GOLD } else { base },
                1.8,
            );
            trace(
                &[(3.8, 18.), (7., 19.5), (12., 20.), (17., 19.5), (20.2, 18.)],
                1.3,
                if tool == Tool::Target { WHITE } else { MINT },
            );
            fill(
                &[(8., 3.), (16., 3.), (12., 8.)],
                if tool == Tool::Target { GOLD } else { lime },
            )
        }
        Tool::Area | Tool::Poly => {
            let points: &[(f32, f32)] = if tool == Tool::Area {
                &[(3., 16.), (8., 4.), (21., 7.), (17., 20.), (3., 16.)]
            } else {
                &[(3., 17.), (11., 4.), (21., 19.), (3., 17.)]
            };
            fill(&points[..points.len() - 1], MINT.gamma_multiply(0.18));
            trace(points, 1.55, base);
            for &(x, y) in &points[1..] {
                pip(x, y, MINT)
            }
        }
        Tool::View => {
            let mut pts = vec![(4., 15.)];
            for i in 0..=14 {
                let a = -0.92 + i as f32 * 0.081;
                pts.push((4. + 16. * a.cos(), 15. + 16. * a.sin()));
            }
            fill(&pts, GOLD.gamma_multiply(0.15));
            pts.push((4., 15.));
            trace(&pts, 1.55, base);
            pip(4., 15., GOLD)
        }
        Tool::Marker => {
            p.circle_stroke(pt(12., 6.), 3.3 * scale, stroke(1.7, base));
            trace(
                &[
                    (6., 15.),
                    (6.6, 13.),
                    (9., 11.7),
                    (15., 11.7),
                    (17.4, 13.),
                    (18., 15.),
                ],
                1.75,
                base,
            );
            oval(12., 18.2, 8.6, 2.6, lime, 1.45)
        }
        Tool::Line => {
            trace(&[(3., 16.), (11., 7.), (21., 13.)], 1.7, base);
            for (x, y) in [(3., 16.), (11., 7.), (21., 13.)] {
                pip(x, y, lime)
            }
        }
        Tool::Box => {
            trace(
                &[(3., 5.), (21., 5.), (21., 19.), (3., 19.), (3., 5.)],
                1.65,
                base,
            );
            pip(3., 5., MINT);
            pip(21., 19., MINT)
        }
        Tool::Lob => {
            trace(
                &[
                    (3., 18.),
                    (5., 12.),
                    (8., 7.5),
                    (12., 5.8),
                    (16., 7.5),
                    (19., 12.),
                    (20., 16.),
                ],
                1.8,
                base,
            );
            fill(&[(16., 14.), (21., 20.), (23., 12.)], base);
            pip(3., 18., lime)
        }
        Tool::Dribble => {
            let pts: Vec<_> = (0..=32)
                .map(|i| {
                    let t = i as f32 / 32.;
                    (3. + 15. * t, 13. + (t * 12.).sin() * 3. - t * 4.)
                })
                .collect();
            trace(&pts, 1.9, base);
            fill(&[(15., 4.), (22., 6.), (18., 12.)], lime)
        }
        Tool::Text => {
            trace(&[(5., 8.), (5., 5.), (19., 5.), (19., 8.)], 1.7, base);
            trace(&[(12., 5.), (12., 19.)], 2., base);
            trace(&[(8., 19.), (16., 19.)], 1.8, base)
        }
        Tool::Erase => {
            trace(
                &[(4., 13.), (14., 3.), (21., 10.), (11., 20.), (4., 13.)],
                1.7,
                base,
            );
            trace(&[(9., 9.), (15., 15.)], 1.5, base);
            trace(&[(11., 20.), (21., 20.)], 1.8, lime)
        }
    }
}
pub(super) fn action_badge(ui: &mut Ui, r: Rect, tool: Tool, label: &str) -> Response {
    let b = hitbox(ui, r, label);
    let p = ui.painter();
    bg(p, r, 5., if b.hovered() { SEL } else { MID });
    let side = if r.width() > 90. { 24. } else { 18. };
    let x = r.left() + if side > 20. { 22. } else { 13. };
    badge(
        p,
        Rect::from_center_size(pos2(x, r.center().y), Vec2::splat(side)),
        tool,
        b.hovered(),
    );
    text(
        p,
        pos2(x + side * 0.5 + 5., r.center().y),
        Align2::LEFT_CENTER,
        label,
        13.,
        if b.hovered() { MINT } else { WHITE },
    );
    b
}
