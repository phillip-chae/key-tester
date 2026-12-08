//! Raw, timestamped input from the host.
//!
//! The measurement tools need more than egui's per-frame input: exact event times
//! (to the host's best knowledge), physical key codes for every key (left/right
//! modifiers, Print Screen, Pause, …), and pointer events that arrive between frames.
//! Hosts therefore pass every keyboard and pointer event to
//! [`KeyTesterApp::handle_input`](crate::KeyTesterApp::handle_input) as it happens,
//! and forward it to egui only if the result says so.

use egui::Pos2;
use key_tester_core::Timestamp;

/// One input event, in egui points (logical pixels).
#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    /// A key went down. `code` is the DOM `KeyboardEvent.code` of the physical key
    /// (`KeyA`, `ShiftLeft`, `Space`, …); `repeat` marks auto-repeat.
    KeyDown {
        code: String,
        repeat: bool,
    },
    KeyUp {
        code: String,
    },
    PointerMoved {
        pos: Pos2,
    },
    /// A mouse button changed. `primary` is the main (usually left) button.
    PointerButton {
        pos: Pos2,
        primary: bool,
        pressed: bool,
    },
    /// The pointer left the window.
    PointerLeft,
    /// The window lost keyboard focus: held keys will not report their release.
    FocusLost,
}

/// An event and when it happened, on the host's monotonic clock (milliseconds).
#[derive(Clone, Debug, PartialEq)]
pub struct TimedInput {
    pub at: Timestamp,
    pub event: InputEvent,
}

impl TimedInput {
    pub fn new(at: Timestamp, event: InputEvent) -> Self {
        Self { at, event }
    }
}

/// Whether the host should also give an event to egui.
///
/// `Consumed` is the original's `preventDefault()`: the keyboard tester swallows every
/// key, and the reaction timer swallows its trigger keys, so they neither move focus,
/// activate buttons nor trigger shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routing {
    ForwardToUi,
    Consumed,
}
