//! Isolated full-window playback with a real broadcast, actual input events
//! and the same detector/streaming worker used by interactive sessions.
use super::*;
impl Coach {
    pub(super) fn probe_follow(&mut self, q: &mut Qa, ctx: &eg::Context) -> bool {
        ctx.request_repaint_after(Duration::from_millis(15));
        let file = q.dir.join("phase.txt");
        let phase = |name: &str| {
            let _ = std::fs::write(&file, name);
        };
        let screen = ctx.screen_rect();
        let layout = shell::Console::new(screen.width(), screen.height());
        let rail = Rail::new(
            rect(
                0.,
                layout.head,
                layout.dock,
                screen.height() - layout.head - layout.bar - layout.track,
            ),
            0,
            true,
        )
        .motion();
        let pts = [
            [0.630659, 0.647653],
            [0.408513, 0.728092],
            [0.348705, 0.534932],
        ];
        let names = ["single", "line", "triangle", "stop"];
        let shot = 6 * SEC;
        let stage = q.test;
        let index = q.step.min(3);
        let name = names[index];
        let n = [1, 2, 3, 1][index];
        let age = q.since.elapsed();
        if age.as_secs() > 45 {
            q.check(
                &format!(
                    "timeout {name} phase {stage} t={} job={} run={} {:?}",
                    self.t,
                    self.follow.is_some(),
                    self.run.is_some(),
                    self.message
                ),
                false,
            );
            return true;
        }
        if self.db.is_none() || !q.actions.is_empty() {
            return false;
        }
        if stage == 0 && self.ready() {
            self.mute = true;
            self.rate = 1.;
            self.motion = true;
            self.p.regions.clear();
            self.p.pages.remove(&shot);
            self.seek(shot);
            self.choose(Tool::Ring);
            q.check(
                "automatic tracking is the default",
                self.length == Length::Auto,
            );
            phase("idle");
        } else if stage == 1 && self.ready() && age.as_millis() > 850 {
            phase(name);
            for &pt in &pts[..n] {
                q.click(point(self.last_view, pt))
            }
        } else if stage == 2 && age.as_millis() > 160 {
            q.check(
                &format!("{name} {n} players selected"),
                self.circles.indices().len() == n,
            );
            // Let the dock render the new actions after the last pitch click.
            q.actions.push_back(vec![]);
            q.click(rail.action(usize::from(n == 3)).center());
        } else if stage == 3 && !self.thinking && age.as_millis() > 150 {
            if self.follow.is_some() && self.t < shot + SEC {
                return false;
            }
            let valid = self.follow.as_ref().is_some_and(|j| {
                j.live
                    && j.track.sample(self.t).is_some()
                    && j.track.last() <= self.t + SEC + self.p.info.dt()
            });
            q.check(
                &format!(
                    "{name} live sample and bounded lookahead ({:?})",
                    self.message.as_ref().map(|m| m.0.as_str())
                ),
                valid && self.run.is_some(),
            );
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        } else if stage == 4 {
            if self.follow.is_some() {
                if name == "stop" && self.t >= shot + 2 * SEC {
                    q.click(rail.action(1).center());
                } else {
                    return false;
                }
            }
        } else if stage == 5 && self.follow.is_none() && age.as_millis() > 200 {
            let len = self.p.regions.last().map_or(0, |r| r.frames.len());
            let valid = self.p.regions.last().is_some_and(|r| {
                r.line == (n == 2)
                    && r.frames[0].1.len() == n
                    && r.frames[0].1 != r.frames.last().unwrap().1
                    && r.start() == shot
                    && r.end() == self.t
            });
            q.check(
                &format!("{name} {len} measured frames, paused at last displayed sample"),
                valid
                    && self.run.is_none()
                    && if name == "stop" {
                        (45..80).contains(&len)
                    } else {
                        len > 125
                    },
            );
            if q.step == 3 {
                self.undo(false);
                q.check(
                    "undo restores circle on original frame",
                    self.t == shot
                        && self.circles.indices().len() == 1
                        && self.p.regions.is_empty(),
                );
                self.undo(true);
                q.check(
                    "redo restores measured region",
                    self.p.regions.last().is_some_and(|r| r.frames.len() == len)
                        && self.circles.indices().is_empty(),
                );
            } else {
                self.p.regions.clear();
                self.p.pages.remove(&shot);
                self.seek(shot);
                self.choose(Tool::Ring);
                q.step += 1;
                q.test = 1;
                q.since = Instant::now();
                return false;
            }
        } else if stage == 6 && self.ready() && age.as_millis() > 180 {
            q.click(rail.action(1).center());
        } else if stage == 7 && age.as_millis() > 220 {
            q.check(
                "replay starts from selected layer",
                self.run.is_some() && self.replay_until.is_some(),
            );
        } else if stage == 8 && self.run.is_none() && self.ready() && age.as_millis() > 200 {
            q.check(
                "replay stops on last measured sample",
                self.p.regions.last().is_some_and(|r| r.end() == self.t),
            );
            phase("settled");
        } else if stage == 9 && age.as_millis() > 1200 {
            q.check(
                "settled and valid",
                self.follow.is_none() && self.run.is_none() && self.p.validate().is_ok(),
            );
            return true;
        } else {
            return false;
        }
        q.test += 1;
        q.since = Instant::now();
        false
    }
}
