//! Window events to the app's [`TimedInput`].

use egui::PointerButton;
use key_tester_core::Timestamp;
use key_tester_ui::{InputEvent, TimedInput};
use winit::event::{ElementState, WindowEvent};

use crate::keymap::dom_code;

/// The app's view of one window event. `egui_events` are egui's translation of the
/// same event, whose pointer positions are already in UI points.
pub fn translate(
    event: &WindowEvent,
    egui_events: &[egui::Event],
    at: Timestamp,
) -> Vec<TimedInput> {
    if let WindowEvent::KeyboardInput {
        event,
        is_synthetic,
        ..
    } = event
    {
        // Synthetic events are winit's reconstruction of keys held while the window
        // gained or lost focus; a web page never sees those.
        if *is_synthetic {
            return Vec::new();
        }
        let code = dom_code(event.physical_key).to_owned();
        let input = match event.state {
            ElementState::Pressed => InputEvent::KeyDown {
                code,
                repeat: event.repeat,
            },
            ElementState::Released => InputEvent::KeyUp { code },
        };
        return vec![TimedInput::new(at, input)];
    }

    egui_events
        .iter()
        .filter_map(|e| match e {
            egui::Event::PointerMoved(pos) => Some(InputEvent::PointerMoved { pos: *pos }),
            egui::Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => Some(InputEvent::PointerButton {
                pos: *pos,
                primary: *button == PointerButton::Primary,
                pressed: *pressed,
            }),
            egui::Event::PointerGone => Some(InputEvent::PointerLeft),
            egui::Event::WindowFocused(false) => Some(InputEvent::FocusLost),
            _ => None,
        })
        .map(|input| TimedInput::new(at, input))
        .collect()
}

#[cfg(test)]
mod tests {
    use egui::{Modifiers, Pos2};

    use super::*;

    #[test]
    fn pointer_events_take_egui_positions() {
        let at = Timestamp::from_millis(12.5);
        let events = [
            egui::Event::PointerMoved(Pos2::new(3.0, 4.0)),
            egui::Event::PointerButton {
                pos: Pos2::new(3.0, 4.0),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: Pos2::new(3.0, 4.0),
                button: PointerButton::Secondary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
            egui::Event::PointerGone,
            egui::Event::WindowFocused(false),
            egui::Event::WindowFocused(true),
        ];
        let left = WindowEvent::CursorLeft {
            device_id: winit::event::DeviceId::dummy(),
        };
        let timed = translate(&left, &events, at);
        let inputs: Vec<InputEvent> = timed.iter().map(|t| t.event.clone()).collect();
        assert_eq!(
            inputs,
            [
                InputEvent::PointerMoved {
                    pos: Pos2::new(3.0, 4.0)
                },
                InputEvent::PointerButton {
                    pos: Pos2::new(3.0, 4.0),
                    primary: true,
                    pressed: true
                },
                InputEvent::PointerButton {
                    pos: Pos2::new(3.0, 4.0),
                    primary: false,
                    pressed: false
                },
                InputEvent::PointerLeft,
                InputEvent::FocusLost,
            ]
        );
        assert!(timed.iter().all(|t| t.at == at));
    }
}
