//! Reaction Timer (`features/reaction-timer`).

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Ui, Vec2};
use key_tester_core::reaction::{InputMode, KeyOutcome, Phase, ReactionTimer};
use key_tester_core::{Timestamp, Tool, js};

use super::{
    Env, HistoryPanelState, MAX_W_XS, MainRow, PAGE_GAP, PadPointer, Stack, StackItem, Store,
    centered_text, css_ease, history_panel, history_panel_height, history_panel_width, main_row,
    pad_content, pad_cursor, pad_inner, page_header, paint_pad,
};
use crate::anim::{CubicBezier, POP_SPRING, Presence, PresenceMotion, tween_color};
use crate::input::{InputEvent, Routing, TimedInput};
use crate::text::{TextSpec, galley};
use crate::theme::{Palette, with_alpha};
use crate::widgets::{
    Button, ButtonSize, ButtonVariant, Icon, Popover, PopoverState, paint_default_outline,
};

const TOOL: Tool = Tool::ReactionTimer;

/// The page's state. Like the original's component state it starts fresh each time
/// the page is shown.
pub(crate) struct ReactionPage {
    timer: ReactionTimer,
    config: PopoverState,
    /// The Config button and the open popover, last frame.
    config_trigger: Option<Rect>,
    popover: Option<Rect>,
    pad: PadPointer,
    presence: Presence<Phase>,
    /// The time shown by the result card (kept while it animates out).
    shown_result_ms: f64,
    /// When the pulsing "Click now!" icon appeared.
    ready_since: f64,
    history: HistoryPanelState,
}

impl Default for ReactionPage {
    fn default() -> Self {
        Self {
            timer: ReactionTimer::default(),
            config: PopoverState::default(),
            config_trigger: None,
            popover: None,
            pad: PadPointer::default(),
            presence: Presence::new(Phase::Idle),
            shown_result_ms: 0.0,
            ready_since: 0.0,
            history: HistoryPanelState::default(),
        }
    }
}

/// `stateConfig` from `TimerDisplay.tsx`.
fn state_style(phase: Phase, pal: &Palette) -> (Icon, &'static str, Option<Color32>, Color32) {
    match phase {
        Phase::Idle => (
            Icon::Play,
            "Click or press your trigger key to start",
            Some(with_alpha(pal.timer, 0.1)),
            pal.timer,
        ),
        Phase::Waiting => (
            Icon::Hourglass,
            "Wait for green…",
            Some(with_alpha(pal.danger, 0.1)),
            pal.danger,
        ),
        Phase::Ready => (
            Icon::Zap,
            "Click now!",
            Some(with_alpha(pal.success(), 0.1)),
            pal.success(),
        ),
        Phase::Result => (Icon::Timer, "", None, pal.ink),
        Phase::Early => (
            Icon::CircleX,
            "Too early — click to try again",
            None,
            pal.ink,
        ),
    }
}

impl ReactionPage {
    fn record(&mut self, store: &mut Store, recorded: Option<f64>) {
        if let Some(ms) = recorded {
            self.shown_result_ms = ms;
            store.record(TOOL, ms);
        }
    }

    pub fn handle_input(
        &mut self,
        input: &TimedInput,
        store: &mut Store,
        blockers: &[Rect],
    ) -> Routing {
        self.history.handle_input(input);
        match &input.event {
            InputEvent::PointerButton {
                pos,
                primary,
                pressed,
            } => {
                // Radix closes the popover on any press outside it and its trigger.
                if *pressed
                    && self.config.is_open()
                    && !self.popover.is_some_and(|r| r.contains(*pos))
                    && !self.config_trigger.is_some_and(|r| r.contains(*pos))
                {
                    self.config.set_open(false);
                    self.popover = None;
                }
                if *primary && self.pad.button(*pos, *pressed, blockers) {
                    let random = store.rng.f64();
                    let recorded = self
                        .timer
                        .pad_click(input.at, self.config.is_open(), random);
                    self.record(store, recorded);
                }
                Routing::ForwardToUi
            }
            InputEvent::KeyDown { code, .. } => {
                if code == "Escape" && self.config.is_open() {
                    self.config.set_open(false);
                    self.popover = None;
                }
                let config_open = self.config.is_open();
                if !self.timer.would_handle_key(code, config_open) {
                    return Routing::ForwardToUi;
                }
                if let KeyOutcome::Handled { recorded_ms } =
                    self.timer.key_down(code, input.at, config_open)
                {
                    self.record(store, recorded_ms);
                }
                Routing::Consumed
            }
            _ => Routing::ForwardToUi,
        }
    }

    /// Shows the cue once its delay has passed.
    pub fn frame_start(&mut self, now: Timestamp) {
        self.timer.advance_to(now);
    }

    pub fn next_deadline(&self) -> Option<Timestamp> {
        self.timer.next_deadline()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        origin: Pos2,
        width: f32,
        fill_height: f32,
        env: &mut Env<'_>,
    ) -> f32 {
        let pal = env.pal;
        let config_button = Button::new(ButtonVariant::Secondary, ButtonSize::Md)
            .icon(Icon::Settings2, 16.0)
            .label("Config");
        let config_size = config_button.size(ui);
        let (header_h, control) = page_header(ui, TOOL, origin, width, Some(config_size), &pal);
        if let Some(pos) = control {
            let rect = Rect::from_min_size(pos, config_size);
            self.config_trigger = Some(rect);
            if config_button
                .show(ui, Id::unique("reaction-config"), rect, &pal)
                .clicked()
            {
                self.config.toggle();
            }
        }

        let top = origin.y + header_h + PAGE_GAP;
        let history = env.store.history(TOOL);
        let history_size = Vec2::new(
            history_panel_width(ui, TOOL, history, env.store),
            history_panel_height(history),
        );
        let row: MainRow = main_row(
            Pos2::new(origin.x, top),
            width,
            fill_height - header_h - PAGE_GAP,
            env.wide,
            history_size,
            0.0,
        );
        self.show_pad(ui, row.pad, env);
        history_panel(ui, row.history, TOOL, env, &mut self.history);

        if self.config.is_open()
            && let Some(trigger) = self.config_trigger
        {
            self.popover = Some(self.show_config(ui, trigger, env));
            if let Some(rect) = self.popover {
                env.blockers.push(rect);
            }
        } else {
            self.popover = None;
        }
        header_h + PAGE_GAP + row.height
    }

    fn show_pad(&mut self, ui: &mut Ui, pad: Rect, env: &mut Env<'_>) {
        let pal = env.pal;
        let phase = self.timer.phase();
        let (_, _, target_fill, target_fg) = state_style(phase, &pal);
        // `transition-colors duration-300` on the panel's background and text colour.
        let fill = tween_color(
            ui.ctx(),
            Id::unique("reaction-pad-bg"),
            target_fill.unwrap_or(pal.glass_bg),
            0.3,
            css_ease(),
        );
        let fg = tween_color(
            ui.ctx(),
            Id::unique("reaction-pad-fg"),
            target_fg,
            0.3,
            css_ease(),
        );
        paint_pad(ui, pad, Some(fill), &pal, &mut self.pad);
        pad_cursor(ui, &self.pad, env.blockers);

        let motion = |_| PresenceMotion::Pop {
            scale_from: 0.85,
            spring: POP_SPRING,
        };
        let was = self.presence.shown();
        let (shown, visibility) = self.presence.update(ui.ctx(), phase, motion);
        let time = ui.ctx().input(|i| i.time);
        if shown == Phase::Ready && was != Phase::Ready {
            self.ready_since = time;
        }
        let shown_result = self.shown_result_ms;
        let ready_since = self.ready_since;
        let inner = pad_inner(pad);
        pad_content(
            ui,
            Id::unique("reaction-pad-content"),
            pad,
            visibility,
            |ui| {
                let (icon, label, _, _) = state_style(shown, &pal);
                let mut stack = Stack::new(20.0);
                if shown == Phase::Result {
                    stack.push(StackItem::Icon {
                        icon,
                        size: 56.0,
                        color: fg,
                    });
                    let ms = format!("{} ms", js::number_to_string(shown_result));
                    stack.push(centered_text(
                        ui,
                        ms,
                        TextSpec::XL5.bold_tabular(),
                        fg,
                        inner.width(),
                    ));
                    stack.push_spaced(
                        12.0,
                        centered_text(
                            ui,
                            "Click to play again",
                            TextSpec::SM,
                            pal.ink_muted,
                            inner.width(),
                        ),
                    );
                } else {
                    let opacity = if shown == Phase::Ready {
                        ui.ctx().request_repaint();
                        pulse_opacity(time - ready_since)
                    } else {
                        1.0
                    };
                    stack.push(StackItem::Icon {
                        icon,
                        size: 56.0,
                        color: fg.gamma_multiply(opacity),
                    });
                    let width = inner.width().min(MAX_W_XS);
                    stack.push(centered_text(ui, label, TextSpec::XL.semibold(), fg, width));
                }
                stack.show(ui, inner, &pal);
            },
        );
    }

    fn show_config(&mut self, ui: &mut Ui, trigger: Rect, env: &mut Env<'_>) -> Rect {
        let pal = env.pal;
        // Title (20) + mt-1 + description (16) + mt-4 + three 40pt options with 8pt gaps.
        let content_height = 20.0 + 4.0 + 16.0 + 16.0 + 3.0 * 40.0 + 2.0 * 8.0;
        let mut chosen = None;
        let mode = self.timer.mode();
        let rect = Popover::show(
            ui.ctx(),
            Id::unique("reaction-config-popover"),
            &self.config,
            trigger,
            content_height,
            &pal,
            |ui, inner| {
                let title = galley(ui, "Trigger input", TextSpec::SM.semibold(), pal.ink);
                ui.painter().galley(inner.min, title, pal.ink);
                let desc = galley(
                    ui,
                    "Choose what starts and stops the test.",
                    TextSpec::XS,
                    pal.ink_muted,
                );
                ui.painter()
                    .galley(inner.min + Vec2::new(0.0, 24.0), desc, pal.ink_muted);
                let mut y = inner.top() + 56.0;
                for option in InputMode::ALL {
                    let rect = Rect::from_min_size(
                        Pos2::new(inner.left(), y),
                        Vec2::new(inner.width(), 40.0),
                    );
                    y += 48.0;
                    if option_button(ui, rect, option, option == mode, &pal) {
                        chosen = Some(option);
                    }
                }
            },
        );
        if let Some(mode) = chosen {
            self.timer.set_mode(mode);
        }
        rect
    }
}

/// One trigger-mode choice: `rounded-xl px-3.5 py-2.5 text-left text-sm font-medium`.
fn option_button(ui: &mut Ui, rect: Rect, mode: InputMode, selected: bool, pal: &Palette) -> bool {
    let id = Id::unique(("reaction-mode", mode.label()));
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, mode.label())
    });
    let (bg, fg) = if selected {
        (pal.timer, Color32::WHITE)
    } else if response.hovered() {
        (pal.ink_a(0.08), pal.ink)
    } else {
        (pal.ink_a(0.04), pal.ink)
    };
    let bg = tween_color(ui.ctx(), id.with("bg"), bg, 0.15, css_ease());
    let fg = tween_color(ui.ctx(), id.with("fg"), fg, 0.15, css_ease());
    ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
    let label = galley(ui, mode.label(), TextSpec::SM.medium(), fg);
    let pos = Pos2::new(rect.left() + 14.0, rect.center().y - label.size().y / 2.0);
    ui.painter().galley(pos, label, fg);
    if response.has_focus() {
        paint_default_outline(ui, rect, 12.0, pal);
    }
    response.clicked()
}

/// Tailwind's `animate-pulse`: opacity 1 → 0.5 → 1 every two seconds.
fn pulse_opacity(elapsed: f64) -> f32 {
    let phase = elapsed.rem_euclid(2.0) / 2.0;
    let curve = CubicBezier::PULSE;
    if phase < 0.5 {
        1.0 - 0.5 * curve.eval(phase * 2.0) as f32
    } else {
        0.5 + 0.5 * curve.eval((phase - 0.5) * 2.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_runs_from_full_to_half_and_back() {
        assert!((pulse_opacity(0.0) - 1.0).abs() < 1e-6);
        assert!((pulse_opacity(1.0) - 0.5).abs() < 1e-6);
        assert!((pulse_opacity(2.0) - 1.0).abs() < 1e-6);
        assert!(pulse_opacity(0.5) < 1.0 && pulse_opacity(0.5) > 0.5);
    }
}
