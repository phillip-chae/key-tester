//! Reaction timer (the original `useReactionTimer`).
//!
//! Behaviour preserved from the original:
//! * a click on the pad starts (or restarts) a run in every input mode;
//! * keys can only *stop* a run — in the idle, result and early states they are
//!   ignored, even though the idle label mentions a trigger key;
//! * while the config popover is open neither clicks nor keys do anything;
//! * the cue appears after a uniformly random 2–5 s delay;
//! * the reaction time is `Math.round(now - cueTime)` in milliseconds.
//!
//! One deliberate refinement: the cue time is the moment the frame that first shows
//! the green cue was produced (the host calls [`ReactionTimer::advance_to`] at the start
//! of each frame), and input is ordered by its own timestamps. The original started the
//! clock in the `setTimeout` callback, before the cue was painted, so an input in that
//! gap could score an impossible few milliseconds; here such input counts as early.

use crate::Timestamp;

pub const MIN_DELAY_MS: f64 = 2000.0;
pub const MAX_DELAY_MS: f64 = 5000.0;

/// What starts and stops the test.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InputMode {
    /// "Mouse click only" (the default).
    #[default]
    Mouse,
    /// "Spacebar only".
    Space,
    /// "Any key or click".
    Any,
}

impl InputMode {
    pub const ALL: [InputMode; 3] = [InputMode::Mouse, InputMode::Space, InputMode::Any];

    pub const fn label(self) -> &'static str {
        match self {
            InputMode::Mouse => "Mouse click only",
            InputMode::Space => "Spacebar only",
            InputMode::Any => "Any key or click",
        }
    }
}

/// The externally visible phase (the original `GameState` union).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Idle,
    Waiting,
    Ready,
    Result,
    Early,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    Waiting {
        cue_due: Timestamp,
    },
    Ready {
        cue_shown: Timestamp,
    },
    Result {
        reaction_ms: f64,
    },
    Early,
}

/// Whether a key press was used by the timer. A handled key must not reach other
/// widgets (the original called `preventDefault()` on it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyOutcome {
    Ignored,
    Handled { recorded_ms: Option<f64> },
}

#[derive(Clone, Debug, Default)]
pub struct ReactionTimer {
    mode: InputMode,
    state: State,
}

impl ReactionTimer {
    pub fn mode(&self) -> InputMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: InputMode) {
        self.mode = mode;
    }

    pub fn phase(&self) -> Phase {
        match self.state {
            State::Idle => Phase::Idle,
            State::Waiting { .. } => Phase::Waiting,
            State::Ready { .. } => Phase::Ready,
            State::Result { .. } => Phase::Result,
            State::Early => Phase::Early,
        }
    }

    /// The last reaction time (the original `resultTime`, 0 outside the result state).
    pub fn result_ms(&self) -> f64 {
        match self.state {
            State::Result { reaction_ms } => reaction_ms,
            _ => 0.0,
        }
    }

    /// When the host must run a frame so the cue can be shown on time.
    pub fn next_deadline(&self) -> Option<Timestamp> {
        match self.state {
            State::Waiting { cue_due } => Some(cue_due),
            _ => None,
        }
    }

    /// Shows the cue if its delay has elapsed. Call once at the start of every frame
    /// with the frame's time, after feeding that frame's queued input.
    pub fn advance_to(&mut self, now: Timestamp) {
        if let State::Waiting { cue_due } = self.state
            && now >= cue_due
        {
            self.state = State::Ready { cue_shown: now };
        }
    }

    /// A click on the pad. `random01` is a uniform sample in `[0, 1)` used if this click
    /// starts a run. Returns the reaction time to record, if the click completed a run.
    pub fn pad_click(&mut self, at: Timestamp, config_open: bool, random01: f64) -> Option<f64> {
        if config_open {
            return None;
        }
        match self.mode {
            InputMode::Mouse | InputMode::Any => self.trigger(at, random01),
            // The mouse can always start/restart, even in Spacebar-only mode.
            InputMode::Space if self.is_startable() => self.trigger(at, random01),
            InputMode::Space => None,
        }
    }

    /// A key press anywhere in the window, identified by its `KeyboardEvent.code`.
    pub fn key_down(&mut self, code: &str, at: Timestamp, config_open: bool) -> KeyOutcome {
        if config_open || self.is_startable() {
            return KeyOutcome::Ignored;
        }
        let handles = match self.mode {
            InputMode::Space => code == "Space",
            InputMode::Any => true,
            InputMode::Mouse => false,
        };
        if handles {
            // Keys never start a run, so the random sample is unused here.
            KeyOutcome::Handled {
                recorded_ms: self.trigger(at, 0.0),
            }
        } else {
            KeyOutcome::Ignored
        }
    }

    /// Whether, in the current state, a key press with this code would be handled.
    /// Hosts use this to keep such keys away from focused widgets.
    pub fn would_handle_key(&self, code: &str, config_open: bool) -> bool {
        !config_open
            && !self.is_startable()
            && match self.mode {
                InputMode::Space => code == "Space",
                InputMode::Any => true,
                InputMode::Mouse => false,
            }
    }

    fn is_startable(&self) -> bool {
        matches!(
            self.state,
            State::Idle | State::Result { .. } | State::Early
        )
    }

    fn trigger(&mut self, at: Timestamp, random01: f64) -> Option<f64> {
        match self.state {
            State::Idle | State::Result { .. } | State::Early => {
                let delay = random01.clamp(0.0, 1.0) * (MAX_DELAY_MS - MIN_DELAY_MS) + MIN_DELAY_MS;
                self.state = State::Waiting {
                    cue_due: at.add_millis(delay),
                };
                None
            }
            State::Waiting { .. } => {
                self.state = State::Early;
                None
            }
            State::Ready { cue_shown } => {
                // Input is timestamped when it happened, which can be marginally before
                // the frame time recorded as the cue; never report a negative time.
                let reaction_ms = crate::js::round((at - cue_shown).max(0.0));
                self.state = State::Result { reaction_ms };
                Some(reaction_ms)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(ms: f64) -> Timestamp {
        Timestamp::from_millis(ms)
    }

    #[test]
    fn full_run_records_rounded_reaction_time() {
        let mut timer = ReactionTimer::default();
        assert_eq!(timer.phase(), Phase::Idle);
        assert_eq!(timer.pad_click(t(0.0), false, 0.5), None);
        assert_eq!(timer.phase(), Phase::Waiting);
        // 2000 + 0.5 * 3000
        assert_eq!(timer.next_deadline(), Some(t(3500.0)));

        timer.advance_to(t(3499.9));
        assert_eq!(timer.phase(), Phase::Waiting);
        timer.advance_to(t(3501.0));
        assert_eq!(timer.phase(), Phase::Ready);

        assert_eq!(timer.pad_click(t(3746.5), false, 0.0), Some(246.0));
        assert_eq!(timer.phase(), Phase::Result);
        assert!((timer.result_ms() - 246.0).abs() < f64::EPSILON);
    }

    #[test]
    fn delay_spans_two_to_five_seconds() {
        for (sample, due) in [(0.0, 2000.0), (0.999_999, 4999.997)] {
            let mut timer = ReactionTimer::default();
            timer.pad_click(t(0.0), false, sample);
            let deadline = timer.next_deadline().expect("waiting").as_millis();
            assert!((deadline - due).abs() < 1e-3, "{deadline}");
        }
    }

    #[test]
    fn clicking_before_the_cue_is_early_and_restarts_on_next_click() {
        let mut timer = ReactionTimer::default();
        timer.pad_click(t(0.0), false, 0.0);
        timer.pad_click(t(100.0), false, 0.0);
        assert_eq!(timer.phase(), Phase::Early);
        assert_eq!(timer.next_deadline(), None);
        timer.advance_to(t(10_000.0));
        assert_eq!(timer.phase(), Phase::Early);
        timer.pad_click(t(10_001.0), false, 0.0);
        assert_eq!(timer.phase(), Phase::Waiting);
    }

    #[test]
    fn keys_only_stop_and_never_start() {
        let mut timer = ReactionTimer::default();
        timer.set_mode(InputMode::Any);
        assert_eq!(timer.key_down("KeyA", t(0.0), false), KeyOutcome::Ignored);
        assert_eq!(timer.phase(), Phase::Idle);

        timer.pad_click(t(0.0), false, 0.0);
        timer.advance_to(t(2000.0));
        assert_eq!(
            timer.key_down("KeyA", t(2180.4), false),
            KeyOutcome::Handled {
                recorded_ms: Some(180.0)
            }
        );
        // Result state: keys are ignored again.
        assert_eq!(
            timer.key_down("KeyA", t(2500.0), false),
            KeyOutcome::Ignored
        );
    }

    #[test]
    fn space_mode_only_reacts_to_space_but_mouse_can_start() {
        let mut timer = ReactionTimer::default();
        timer.set_mode(InputMode::Space);
        timer.pad_click(t(0.0), false, 0.0);
        assert_eq!(timer.phase(), Phase::Waiting);
        // Clicking while waiting does nothing in Spacebar mode.
        assert_eq!(timer.pad_click(t(10.0), false, 0.0), None);
        assert_eq!(timer.phase(), Phase::Waiting);
        assert_eq!(timer.key_down("KeyA", t(20.0), false), KeyOutcome::Ignored);
        assert!(timer.would_handle_key("Space", false));
        assert!(!timer.would_handle_key("Enter", false));
        assert_eq!(
            timer.key_down("Space", t(30.0), false),
            KeyOutcome::Handled { recorded_ms: None }
        );
        assert_eq!(timer.phase(), Phase::Early);
    }

    #[test]
    fn mouse_mode_ignores_keys() {
        let mut timer = ReactionTimer::default();
        timer.pad_click(t(0.0), false, 0.0);
        assert_eq!(timer.key_down("Space", t(5.0), false), KeyOutcome::Ignored);
        assert!(!timer.would_handle_key("Space", false));
    }

    #[test]
    fn open_config_blocks_all_input() {
        let mut timer = ReactionTimer::default();
        timer.set_mode(InputMode::Any);
        assert_eq!(timer.pad_click(t(0.0), true, 0.0), None);
        assert_eq!(timer.phase(), Phase::Idle);
        timer.pad_click(t(0.0), false, 0.0);
        assert_eq!(timer.key_down("KeyA", t(1.0), true), KeyOutcome::Ignored);
        assert!(!timer.would_handle_key("KeyA", true));
        assert_eq!(timer.phase(), Phase::Waiting);
    }

    #[test]
    fn input_timestamped_before_the_cue_frame_never_goes_negative() {
        let mut timer = ReactionTimer::default();
        timer.pad_click(t(0.0), false, 0.0);
        timer.advance_to(t(2005.0));
        assert_eq!(timer.pad_click(t(2004.0), false, 0.0), Some(0.0));
    }
}
