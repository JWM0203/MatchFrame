//! Opt-in instrumented raw-pointer run on an isolated copy of the demo.
//! Reports CPU widget + paint-list submission separately from frame cadence.
use super::*;
#[derive(Default)]
pub(super) struct Probe {
    pub(super) endpoint: Option<Pos2>,
    step: usize,
    frames: Vec<(usize, u128, u128, f32)>,
    last: Option<Instant>,
    history: Vec<u128>,
}
fn line(n: usize) -> Shape {
    let x = 0.03 + (n % 14) as f32 * 0.06;
    let y = 0.12 + (n / 14 % 8) as f32 * 0.088;
    Shape::new(
        [Tool::Ring, Tool::Run, Tool::Pass, Tool::Lob][n % 4],
        [x, y],
        [x + 0.092, y + 0.055],
        n % 4,
    )
}
impl Coach {
    pub(super) fn measure_ink(&mut self, ctx: &eg::Context, started: Instant) {
        let elapsed = started.elapsed().as_nanos();
        ctx.request_repaint();
        if self.empty() || !self.ready() || self.load.is_some() {
            return;
        }
        let Some(mut q) = self.qa.take() else {
            return;
        };
        let probe = q.probe.as_mut().unwrap();
        let step = probe.step;
        let r = self.last_view;
        let period = probe
            .last
            .replace(started)
            .map_or(0, |t| started.saturating_duration_since(t).as_nanos());
        if step == 0 {
            q.original = Some(self.p.clone());
            self.choose(Tool::Pass);
        }
        if step == 25 || step == 210 {
            let page = self.page_mut();
            page.ink = (0..if step == 25 { 6 } else { 96 }).map(line).collect();
            self.selected = None;
        }
        let draw = step % 185;
        if (40..=184).contains(&step) || (225..=369).contains(&step) {
            let error = probe
                .endpoint
                .and_then(|p| ctx.input(|i| i.pointer.latest_pos()).map(|u| p.distance(u)))
                .unwrap_or(-1.);
            probe
                .frames
                .push((if step < 200 { 6 } else { 96 }, elapsed, period, error));
        }
        probe.endpoint = None;
        probe.step += 1;
        if step == 385 {
            // A full season's tactical edits. Keep the current frame small.
            self.undo.clear();
            self.page_mut().ink = (0..6).map(line).collect();
            for n in 0..200 {
                let time = (n + 1) * SEC / 10;
                if time != self.t {
                    self.p.pages.entry(time).or_default().ink = (0..24).map(line).collect();
                }
            }
            for _ in 0..80 {
                let t = Instant::now();
                self.before_draw();
                probe.history.push(t.elapsed().as_nanos());
            }
            let mut csv = String::from("marks,workspace_ns,period_ns,preview_error_px\n");
            for &(n, work, period, err) in &probe.frames {
                csv += &format!("{n},{work},{period},{err}\n");
            }
            std::fs::write(q.dir.join("drag.csv"), csv).unwrap();
            std::fs::write(
                q.dir.join("history.json"),
                serde_json::to_vec(&probe.history).unwrap(),
            )
            .unwrap();
            self.p = q.original.take().unwrap();
            self.undo.clear();
            self.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if step < 380 {
            if draw == 30 {
                q.point(point(r, [0.13, 0.87]), true);
            } else if (31..=184).contains(&draw) {
                let p = point(
                    r,
                    [
                        0.21 + 0.66 * (draw - 31) as f32 / 154.,
                        0.57 + 0.17 * (draw as f32 * 0.09).sin(),
                    ],
                );
                let mut events = vec![eg::Event::PointerMoved(p)];
                if draw == 184 {
                    events.push(eg::Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                q.actions.push_back(events);
            }
        }
        self.qa = Some(q);
    }
}
