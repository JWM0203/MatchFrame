//! A magnified track on the first timeline row. A five second run would
//! otherwise occupy less than one pixel in a two hour match.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Adjustment {
    index: usize,
    left: bool,
    range: [Tick; 2],
}
impl Coach {
    fn resize_layer(&mut self, index: usize, [a, b]: [Tick; 2]) {
        let Some(old) = self.p.regions.get(index) else {
            return;
        };
        let dt = self.p.info.dt();
        if b > old.last() + dt && !old.sealed {
            self.extend_track(index, b);
            return;
        }
        let mut new = (**old).clone();
        if new.trim(a, b).is_err() || (new.start(), new.end()) == (old.start(), old.end()) {
            return;
        }
        self.pause();
        let at = self.t.clamp(new.start(), new.end());
        self.remember_change(Change::tracking(&self.p, self.t));
        self.p.regions[index] = Arc::new(new);
        self.layer = Some(index);
        if at != self.t {
            self.seek(at)
        }
    }

    pub(super) fn duration_lane(&mut self, ui: &mut Ui, r: Rect) {
        if !self.dynamic_drawing() || self.hide || r.width() < 140. || self.cal.is_some() {
            self.adjusting = None;
            return;
        }
        let p = ui.painter().clone();
        if let Some(j) = &self.follow {
            let dt = self.p.info.dt();
            bg(&p, r, 7., SEL);
            let status = if j.live {
                tr("跟随中")
            } else {
                tr("正在计算")
            };
            text(
                &p,
                r.center(),
                Align2::CENTER_CENTER,
                format!("{}  ·  {}", status, j.status(self.t, dt)),
                12.,
                MINT,
            );
            return;
        }
        if !self.circles.indices().is_empty() || self.tool != Tool::Select {
            self.adjusting = None;
            return;
        }
        let Some(index) = self.active_layer() else {
            self.adjusting = None;
            return;
        };
        let layer = self.p.regions[index].clone();
        let dt = self.p.info.dt();
        let measured = [layer.first(), (layer.last() + dt).min(self.p.info.dur)];
        let extend = if layer.sealed {
            0
        } else {
            ((measured[1] - measured[0]) / 2).max(5 * SEC)
        };
        let limit = (measured[1] + extend).min(self.p.info.dur);
        let mut range = self.adjusting.filter(|a| a.index == index).map_or(
            [layer.start(), (layer.end() + dt).min(self.p.info.dur)],
            |a| a.range,
        );
        let area = rect(
            r.left() + 85.,
            r.top() + 2.,
            r.width() - 99.,
            r.height() - 4.,
        );
        let track = area.shrink2(vec2(8., 0.));
        let span = (limit - measured[0]).max(1) as f64;
        let x = |t| {
            track.left() + (((t - measured[0]) as f64 / span) as f32).clamp(0., 1.) * track.width()
        };
        let time = |u: f32| {
            measured[0]
                + (((u - track.left()) / track.width()).clamp(0., 1.) as f64 * span).round() as Tick
        };
        let response = ui
            .interact(
                area,
                ui.id().with(("follow-duration", index)),
                Sense::click_and_drag(),
            )
            .on_hover_text(tr("拖动两端调整跟随时长，向右延长会继续跟踪"));
        let y = area.center().y;
        let target = |at: f32| (x(range[0]) - at).abs() < (x(range[1]) - at).abs();
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if response.drag_started() {
            self.pause();
            if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                self.adjusting = Some(Adjustment {
                    index,
                    left: target(origin.x),
                    range,
                });
            }
        }
        if let Some(d) = self.adjusting.as_mut().filter(|a| a.index == index) {
            if let Some(at) = response.interact_pointer_pos() {
                let t = time(at.x);
                if d.left {
                    let j = layer.frames.partition_point(|f| f.0 < d.range[1]);
                    d.range[0] = t.min(layer.frames[j.saturating_sub(2)].0);
                } else {
                    let j = layer.frames.partition_point(|f| f.0 < d.range[0]);
                    let least = layer.frames[(j + 1).min(layer.frames.len() - 1)].0 + 1;
                    d.range[1] = t.max(least).min(limit);
                }
            }
            range = d.range;
        }
        let (a, b) = (x(range[0]), x(range[1]));
        let label = format!(
            "{}  {:.1}{}",
            tr(layer.name()),
            seconds(range[1] - range[0]),
            tr("秒")
        );
        text(
            &p,
            pos2(r.left() + 2., y),
            Align2::LEFT_CENTER,
            label,
            12.,
            MINT,
        );
        bg(&p, area, 6., BG);
        bg(
            &p,
            rect(track.left(), y - 4., x(measured[1]) - track.left(), 8.),
            3.,
            MID,
        );
        bg(&p, rect(a, y - 7., (b - a).max(1.), 14.), 3., SEL);
        bg(&p, rect(a, y - 1., (b - a).max(1.), 2.), 1., MINT);
        bg(&p, rect(x(self.t) - 0.75, y - 9., 1.5, 18.), 1., WHITE);
        for (i, edge) in [a, b].into_iter().enumerate() {
            let u = if i == 0 { edge - 3.5 } else { edge + 3.5 };
            let center = pos2(u, y);
            bg(&p, Rect::from_center_size(center, vec2(7., 20.)), 3., MINT);
            bg(&p, rect(u - 0.7, y - 4., 1.4, 8.), 1., INK);
            if self.qa.is_some() {
                ui.ctx()
                    .data_mut(|m| m.insert_temp(Id::new(("duration-handle", i)), center))
            }
        }
        if response.drag_stopped() {
            if let Some(d) = self.adjusting.take().filter(|a| a.index == index) {
                self.resize_layer(index, d.range)
            }
        } else if response.clicked() {
            if let Some(at) = response.interact_pointer_pos() {
                self.seek(time(at.x).clamp(layer.start(), layer.end()))
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.adjusting = None;
        }
    }
}
