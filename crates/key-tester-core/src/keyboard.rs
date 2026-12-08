//! Keyboard tester: the TKL layout and pressed/tested key tracking (the original
//! `KeyboardVisual` layout tables and `useKeyTracking`).
//!
//! Keys are identified by their W3C `KeyboardEvent.code` string (`"KeyA"`,
//! `"ShiftLeft"`, …) — a *physical* position, independent of keyboard layout. Hosts
//! translate their native key events into these codes.

use std::collections::HashSet;

/// One cell of the visual layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyDef {
    /// `KeyboardEvent.code` of the key, or a unique `spacer_*` id for gaps.
    pub code: &'static str,
    pub label: &'static str,
    /// Width in key units (1.0 = a letter key).
    pub width: f32,
    /// A gap, not a key.
    pub invisible: bool,
}

const fn key(code: &'static str, label: &'static str) -> KeyDef {
    KeyDef {
        code,
        label,
        width: 1.0,
        invisible: false,
    }
}

const fn wide(code: &'static str, label: &'static str, width: f32) -> KeyDef {
    KeyDef {
        code,
        label,
        width,
        invisible: false,
    }
}

const fn gap(code: &'static str, width: f32) -> KeyDef {
    KeyDef {
        code,
        label: "",
        width,
        invisible: true,
    }
}

/// Every row's widths add up to this many units, so proportional columns line keys up
/// across rows at any width.
pub const ROW_UNITS: f32 = 18.5;

const ROW0: &[KeyDef] = &[
    wide("Escape", "Esc", 1.2),
    gap("spacer_f1", 0.8),
    key("F1", "F1"),
    key("F2", "F2"),
    key("F3", "F3"),
    key("F4", "F4"),
    gap("spacer_f2", 0.5),
    key("F5", "F5"),
    key("F6", "F6"),
    key("F7", "F7"),
    key("F8", "F8"),
    gap("spacer_f3", 0.5),
    key("F9", "F9"),
    key("F10", "F10"),
    key("F11", "F11"),
    key("F12", "F12"),
    gap("spacer_f4", 0.5),
    key("PrintScreen", "PrtSc"),
    key("ScrollLock", "ScrLk"),
    key("Pause", "Pause"),
];

const ROW1: &[KeyDef] = &[
    key("Backquote", "`"),
    key("Digit1", "1"),
    key("Digit2", "2"),
    key("Digit3", "3"),
    key("Digit4", "4"),
    key("Digit5", "5"),
    key("Digit6", "6"),
    key("Digit7", "7"),
    key("Digit8", "8"),
    key("Digit9", "9"),
    key("Digit0", "0"),
    key("Minus", "-"),
    key("Equal", "="),
    wide("Backspace", "Backspace", 2.0),
    gap("spacer_nav1", 0.5),
    key("Insert", "Ins"),
    key("Home", "Home"),
    key("PageUp", "PgUp"),
];

const ROW2: &[KeyDef] = &[
    wide("Tab", "Tab", 1.5),
    key("KeyQ", "Q"),
    key("KeyW", "W"),
    key("KeyE", "E"),
    key("KeyR", "R"),
    key("KeyT", "T"),
    key("KeyY", "Y"),
    key("KeyU", "U"),
    key("KeyI", "I"),
    key("KeyO", "O"),
    key("KeyP", "P"),
    key("BracketLeft", "["),
    key("BracketRight", "]"),
    wide("Backslash", "\\", 1.5),
    gap("spacer_nav2", 0.5),
    key("Delete", "Del"),
    key("End", "End"),
    key("PageDown", "PgDn"),
];

const ROW3: &[KeyDef] = &[
    wide("CapsLock", "Caps", 1.75),
    key("KeyA", "A"),
    key("KeyS", "S"),
    key("KeyD", "D"),
    key("KeyF", "F"),
    key("KeyG", "G"),
    key("KeyH", "H"),
    key("KeyJ", "J"),
    key("KeyK", "K"),
    key("KeyL", "L"),
    key("Semicolon", ";"),
    key("Quote", "'"),
    wide("Enter", "Enter", 2.25),
    gap("spacer_nav3", 3.5),
];

const ROW4: &[KeyDef] = &[
    wide("ShiftLeft", "Shift", 2.25),
    key("KeyZ", "Z"),
    key("KeyX", "X"),
    key("KeyC", "C"),
    key("KeyV", "V"),
    key("KeyB", "B"),
    key("KeyN", "N"),
    key("KeyM", "M"),
    key("Comma", ","),
    key("Period", "."),
    key("Slash", "/"),
    wide("ShiftRight", "Shift", 2.75),
    gap("spacer_nav4", 1.5),
    key("ArrowUp", "↑"),
    gap("spacer_nav5", 1.0),
];

const ROW5: &[KeyDef] = &[
    wide("ControlLeft", "Ctrl", 1.25),
    wide("MetaLeft", "Win", 1.25),
    wide("AltLeft", "Alt", 1.25),
    wide("Space", "Space", 6.25),
    wide("AltRight", "Alt", 1.25),
    wide("MetaRight", "Win", 1.25),
    wide("ContextMenu", "Menu", 1.25),
    wide("ControlRight", "Ctrl", 1.25),
    gap("spacer_nav6", 0.5),
    key("ArrowLeft", "←"),
    key("ArrowDown", "↓"),
    key("ArrowRight", "→"),
];

/// The Tenkeyless layout, top row first.
pub const LAYOUT: [&[KeyDef]; 6] = [ROW0, ROW1, ROW2, ROW3, ROW4, ROW5];

/// Which keys are held now and which have been seen this session.
#[derive(Clone, Debug, Default)]
pub struct KeyTracker {
    /// Held keys in press order (the "Holding: A + B" readout follows this order,
    /// like iteration over the original JS `Set`).
    active: Vec<String>,
    tested: HashSet<String>,
}

impl KeyTracker {
    pub fn key_down(&mut self, code: &str) {
        if !self.active.iter().any(|c| c == code) {
            self.active.push(code.to_owned());
        }
        if !self.tested.contains(code) {
            self.tested.insert(code.to_owned());
        }
    }

    pub fn key_up(&mut self, code: &str) {
        self.active.retain(|c| c != code);
    }

    /// Releases every held key, e.g. when the window loses focus and the matching
    /// key-up events will never arrive. (The original could leave keys stuck.)
    pub fn release_all(&mut self) {
        self.active.clear();
    }

    pub fn reset_tested(&mut self) {
        self.tested.clear();
    }

    pub fn is_active(&self, code: &str) -> bool {
        self.active.iter().any(|c| c == code)
    }

    pub fn is_tested(&self, code: &str) -> bool {
        self.tested.contains(code)
    }

    pub fn active(&self) -> &[String] {
        &self.active
    }

    pub fn tested_count(&self) -> usize {
        self.tested.len()
    }

    /// The status line: `"No keys held"` or `"Holding: KeyA + ShiftLeft"`.
    pub fn holding_label(&self) -> String {
        if self.active.is_empty() {
            "No keys held".to_owned()
        } else {
            format!("Holding: {}", self.active.join(" + "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_spans_the_same_width() {
        for (i, row) in LAYOUT.iter().enumerate() {
            let units: f32 = row.iter().map(|k| k.width).sum();
            assert!((units - ROW_UNITS).abs() < 1e-4, "row {i} spans {units}");
        }
    }

    #[test]
    fn codes_are_unique_and_visible_keys_are_labelled() {
        let mut seen = HashSet::new();
        for k in LAYOUT.iter().flat_map(|row| row.iter()) {
            assert!(seen.insert(k.code), "duplicate {}", k.code);
            assert_eq!(k.invisible, k.label.is_empty(), "{}", k.code);
            assert_eq!(k.invisible, k.code.starts_with("spacer_"), "{}", k.code);
        }
        assert_eq!(
            LAYOUT
                .iter()
                .flat_map(|row| row.iter())
                .filter(|k| !k.invisible)
                .count(),
            87
        );
    }

    #[test]
    fn tracks_held_keys_in_press_order() {
        let mut tracker = KeyTracker::default();
        assert_eq!(tracker.holding_label(), "No keys held");
        tracker.key_down("KeyA");
        tracker.key_down("ShiftLeft");
        tracker.key_down("KeyA"); // auto-repeat
        assert_eq!(tracker.holding_label(), "Holding: KeyA + ShiftLeft");
        tracker.key_up("KeyA");
        assert_eq!(tracker.holding_label(), "Holding: ShiftLeft");
        assert!(tracker.is_tested("KeyA"));
        assert!(!tracker.is_active("KeyA"));
        tracker.key_up("Unpressed");
        assert_eq!(tracker.active(), ["ShiftLeft"]);
        assert_eq!(tracker.tested_count(), 2);
    }

    #[test]
    fn reset_clears_tested_but_not_held() {
        let mut tracker = KeyTracker::default();
        tracker.key_down("KeyQ");
        tracker.reset_tested();
        assert_eq!(tracker.tested_count(), 0);
        assert!(tracker.is_active("KeyQ"));
        tracker.release_all();
        assert_eq!(tracker.active(), &[] as &[String]);
    }
}
