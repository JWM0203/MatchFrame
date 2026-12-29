//! Gate playback on the frame actually returned by the decoder. A slow seek
//! must not consume the requested hold, even at 2x or on a VFR recording.
use super::*;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Freezes {
    next: VecDeque<(Tick, Tick)>,
    active: Option<Hold>,
}
struct Hold {
    at: Tick,
    duration: Duration,
    shown: Option<Instant>,
}

impl Freezes {
    pub(super) fn schedule(p: &Project, start: Tick) -> Self {
        Self {
            next: p.freezes(start, p.info.dur).into_iter().collect(),
            active: None,
        }
    }
    pub(super) fn holding(&self) -> bool {
        self.active.is_some()
    }
    fn due(&mut self, t: Tick, end: Tick) -> Option<Tick> {
        if self.holding() {
            return None;
        }
        let &(at, len) = self.next.front()?;
        if at >= end || at > t {
            return None;
        }
        self.next.pop_front();
        self.active = Some(Hold {
            at,
            duration: Duration::from_secs_f64(seconds(len)),
            shown: None,
        });
        Some(at)
    }
    fn elapsed(&mut self, now: Instant) -> bool {
        self.active
            .as_mut()
            .is_some_and(|h| now.duration_since(*h.shown.get_or_insert(now)) >= h.duration)
    }
}

impl Coach {
    pub(super) fn resume_freeze(&mut self) {
        if let Some(h) = self.freezes.active.take() {
            self.run = Some(Run {
                start: Instant::now(),
                at: h.at,
                rate: self.rate,
            });
            self.audio_sync();
        }
    }

    pub(super) fn playback_end(&self, horizon: Option<Tick>) -> Tick {
        if let Some(end) = self.replay_until {
            end
        } else if horizon.is_none() && (self.mode == Mode::Review || self.clips.preview.is_some()) {
            self.current().map(|e| e.end).unwrap_or(self.p.info.dur)
        } else {
            self.p.info.dur
        }
    }

    pub(super) fn play_freeze(&mut self, ctx: &eg::Context) -> bool {
        let Some(run) = self.run else { return false };
        if self.live_horizon().is_some() || self.replay_until.is_some() {
            return false;
        }
        let end = self.playback_end(None);
        if let Some(at) = self.freezes.due(run.now(), end) {
            self.audio_sync();
            if let Some(decoder) = &mut self.decoder {
                decoder.discard();
                if !self
                    .frame
                    .as_ref()
                    .is_some_and(|f| (f.t..f.end()).contains(&at))
                {
                    decoder.ask(at, true);
                }
            }
        }
        let Some(hold) = self.freezes.active.as_ref() else {
            return false;
        };
        let at = hold.at;
        if hold.shown.is_none()
            && !self
                .frame
                .as_ref()
                .is_some_and(|f| (f.t..f.end()).contains(&at))
        {
            if let Some(result) = self.decoder.as_mut().and_then(Decoder::poll) {
                if let Some(frame) = self.outcome(result) {
                    // The first displayable PTS can be later than the requested
                    // instant. Once the seek completes, time that frame exactly once.
                    self.receive(ctx, frame);
                    self.freezes.elapsed(Instant::now());
                } else {
                    self.pause();
                }
            }
        } else if self.freezes.elapsed(Instant::now()) {
            self.resume_freeze();
        }
        ctx.request_repaint_after(Duration::from_millis(12));
        true
    }

    pub(super) fn freeze_button(&mut self, ui: &mut Ui, x: f32, y: f32) {
        let existing = self
            .p
            .events
            .iter()
            .find(|e| e.t == self.t && e.freeze().is_some());
        let mut seconds = existing
            .and_then(Event::freeze)
            .unwrap_or(self.coach.freeze);
        let label = if language::language() == Language::En {
            "Freeze"
        } else {
            tr("定格")
        };
        if button(
            ui,
            rect(x - 127., y - 16., 47., 32.),
            label,
            if self.freezes.holding() { 2 } else { 0 },
        )
        .on_hover_text(tr("保存定格　M"))
        .clicked()
        {
            self.mark(FREEZE)
        }
        let picker = button(
            ui,
            rect(x - 79., y - 16., 37., 32.),
            &format!("{seconds}s"),
            2,
        )
        .on_hover_text(tr("定格时长"));
        preferences::mark(ui, self.qa.is_some(), "hold-picker", picker.rect);
        let popup = ui.id().with("freeze-seconds");
        if picker.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        eg::popup_above_or_below_widget(
            ui,
            popup,
            &picker,
            eg::AboveOrBelow::Above,
            eg::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.label(tr("定格时长"));
                let old = seconds;
                ui.horizontal(|ui| {
                    for s in [1, 2, 3, 5, 10] {
                        let option = ui.selectable_value(&mut seconds, s, format!("{s}s"));
                        if s == 1 {
                            preferences::mark(ui, self.qa.is_some(), "hold-one", option.rect);
                        }
                        if option.clicked() {
                            ui.close_menu();
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(tr("自定义"));
                    ui.add(
                        DragValue::new(&mut seconds)
                            .range(1..=MAX_FREEZE)
                            .suffix(" s"),
                    );
                });
                if old != seconds {
                    self.coach.freeze = seconds;
                    if self
                        .p
                        .events
                        .iter()
                        .any(|e| e.t == self.t && e.freeze().is_some())
                    {
                        self.before();
                        for e in self
                            .p
                            .events
                            .iter_mut()
                            .filter(|e| e.t == self.t && e.freeze().is_some())
                        {
                            e.freeze_seconds = Some(seconds);
                        }
                    }
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_decode_still_holds_full_wall_time_then_consumes_once() {
        let mut pauses = Freezes {
            next: VecDeque::from([(SEC, 2 * SEC), (4 * SEC, SEC)]),
            ..Default::default()
        };
        assert_eq!(pauses.due(SEC - 1, 4 * SEC), None);
        assert_eq!(pauses.due(SEC + 200, 4 * SEC), Some(SEC));
        let shown = Instant::now() + Duration::from_secs(5);
        assert!(!pauses.elapsed(shown));
        assert!(!pauses.elapsed(shown + Duration::from_millis(1999)));
        assert!(pauses.elapsed(shown + Duration::from_secs(2)));
        pauses.active = None;
        assert_eq!(pauses.due(5 * SEC, 4 * SEC), None);
        assert_eq!(pauses.due(5 * SEC, 6 * SEC), Some(4 * SEC));
    }
}
