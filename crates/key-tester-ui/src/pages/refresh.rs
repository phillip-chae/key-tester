//! Refresh Rate (`features/refresh-rate`).

use egui::{Id, Pos2, Rect, Ui, Vec2};
use key_tester_core::refresh::{MIN_FRAMES, RefreshRateTest, RefreshResult};
use key_tester_core::{Timestamp, Tool, js};

use super::{
    Env, HistoryPanelState, MAX_W_XS, PAGE_GAP, Stack, StackItem, Store, centered_text, footnote,
    footnote_height, history_panel, history_panel_height, history_panel_width, main_row,
    pad_content, pad_inner, page_header,
};
use crate::anim::{POP_SPRING, Presence, PresenceMotion};
use crate::input::{Routing, TimedInput};
use crate::text::TextSpec;
use crate::theme::with_alpha;
use crate::widgets::{
    Badge, BadgeTone, Button, ButtonSize, ButtonVariant, Elevation, Icon, paint_glass,
};

const TOOL: Tool = Tool::RefreshRate;
const NOTE: &str = "Based on animation-frame timing, snapped to the nearest common refresh rate. Background tabs, GPU \
                    throttling, or a busy system can skew a single reading — run it a few times if the number looks off.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Idle,
    Running,
    Result,
}

pub(crate) struct RefreshPage {
    test: RefreshRateTest,
    presence: Presence<View>,
    card: Option<RefreshResult>,
    history: HistoryPanelState,
}

impl Default for RefreshPage {
    fn default() -> Self {
        Self {
            test: RefreshRateTest::default(),
            presence: Presence::new(View::Idle),
            card: None,
            history: HistoryPanelState::default(),
        }
    }
}

impl RefreshPage {
    pub fn handle_input(&mut self, input: &TimedInput) -> Routing {
        self.history.handle_input(input);
        Routing::ForwardToUi
    }

    /// Samples this frame's start time while a measurement runs.
    pub fn frame_start(&mut self, frame_time: Timestamp, store: &mut Store) {
        if !self.test.is_running() {
            return;
        }
        if let Some(result) = self
            .test
            .on_frame(frame_time)
            .filter(RefreshResult::is_valid)
        {
            store.record(TOOL, result.snapped_hz);
        }
    }

    /// Measuring needs a frame on every display refresh.
    pub fn wants_continuous_frames(&self) -> bool {
        self.test.is_running()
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
        let badge = Badge::new("Estimate", BadgeTone::Accent(pal.refresh));
        let badge_size = badge.size(ui, crate::text::BODY_LINE_HEIGHT);
        let (header_h, badge_pos) = page_header(ui, TOOL, origin, width, Some(badge_size), &pal);
        if let Some(pos) = badge_pos {
            badge.paint(ui, pos, crate::text::BODY_LINE_HEIGHT, &pal);
        }

        let note_h = footnote_height(ui, width, NOTE);
        let top = origin.y + header_h + PAGE_GAP;
        let history = env.store.history(TOOL);
        let history_size = Vec2::new(
            history_panel_width(ui, TOOL, history, env.store),
            history_panel_height(history),
        );
        let fill = fill_height - header_h - 2.0 * PAGE_GAP - note_h;
        let row = main_row(
            Pos2::new(origin.x, top),
            width,
            fill,
            env.wide,
            history_size,
            0.0,
        );
        self.show_pad(ui, row.pad, env);
        history_panel(ui, row.history, TOOL, env, &mut self.history);
        footnote(
            ui,
            Pos2::new(origin.x, top + row.height + PAGE_GAP),
            width,
            NOTE,
            &pal,
        );
        header_h + PAGE_GAP + row.height + PAGE_GAP + note_h
    }

    fn show_pad(&mut self, ui: &mut Ui, pad: Rect, env: &mut Env<'_>) {
        let pal = env.pal;
        let accent = pal.refresh;
        // This panel has no click handler, so it is not a pad for input purposes.
        paint_glass(
            ui.painter(),
            pad,
            Elevation::Standard,
            None,
            Some(with_alpha(accent, 0.05)),
            &pal,
        );
        let view = if let Some(result) = self.test.result() {
            self.card = Some(result);
            View::Result
        } else if self.test.is_running() {
            View::Running
        } else {
            View::Idle
        };
        let motion = |view| match view {
            View::Result => PresenceMotion::Pop {
                scale_from: 0.85,
                spring: POP_SPRING,
            },
            View::Idle | View::Running => PresenceMotion::Fade,
        };
        let (shown, visibility) = self.presence.update(ui.ctx(), view, motion);
        let inner = pad_inner(pad);
        let card = self.card;
        let progress = self.test.progress() as f32;
        let mut start = false;
        pad_content(
            ui,
            Id::unique("refresh-pad-content"),
            pad,
            visibility,
            |ui| {
                let w = inner.width();
                let narrow = w.min(MAX_W_XS);
                let again_id = Id::unique("refresh-again");
                let start_id = Id::unique("refresh-start");
                let clicked = match shown {
                    View::Result => {
                        let Some(result) = card else { return };
                        let mut stack = Stack::new(8.0);
                        if result.frame_count < MIN_FRAMES {
                            let text = "Couldn't get a clean reading — try again";
                            stack.push(centered_text(
                                ui,
                                text,
                                TextSpec::XL.semibold(),
                                pal.ink,
                                w,
                            ));
                        } else {
                            let hz = js::number_to_string(result.snapped_hz);
                            stack.push(centered_text(
                                ui,
                                hz,
                                TextSpec::XL6.bold_tabular(),
                                accent,
                                w,
                            ));
                            stack.push(centered_text(
                                ui,
                                "HZ",
                                TextSpec::SM.medium().wide(),
                                pal.ink_muted,
                                w,
                            ));
                            let raw = format!(
                                "Raw measurement: {} Hz",
                                js::number_to_string(result.raw_hz)
                            );
                            stack.push_spaced(
                                16.0,
                                centered_text(ui, raw, TextSpec::SM, pal.ink_muted, w),
                            );
                        }
                        let again = Button::new(ButtonVariant::Secondary, ButtonSize::Sm)
                            .label("Test again");
                        stack.push_spaced(
                            20.0,
                            StackItem::Button {
                                button: again,
                                id: again_id,
                            },
                        );
                        stack.show(ui, inner, &pal)
                    }
                    View::Running => {
                        let mut stack = Stack::new(16.0);
                        stack.push(centered_text(
                            ui,
                            "Measuring…",
                            TextSpec::LG.semibold(),
                            accent,
                            w,
                        ));
                        stack.push(StackItem::Progress {
                            width: narrow,
                            fraction: progress,
                            track: pal.ink_a(0.08),
                            fill: accent,
                        });
                        stack.show(ui, inner, &pal)
                    }
                    View::Idle => {
                        let mut stack = Stack::new(12.0);
                        stack.push(StackItem::Icon {
                            icon: Icon::Monitor,
                            size: 48.0,
                            color: accent,
                        });
                        stack.push(centered_text(
                            ui,
                            "Display refresh rate",
                            TextSpec::XL.semibold(),
                            pal.ink,
                            w,
                        ));
                        let hint = "Samples animation frame timing for 2 seconds to estimate your monitor's Hz.";
                        stack.push(centered_text(ui, hint, TextSpec::SM, pal.ink_muted, narrow));
                        let button = Button::new(ButtonVariant::Secondary, ButtonSize::Md)
                            .label("Start test");
                        stack.push_spaced(
                            16.0,
                            StackItem::Button {
                                button,
                                id: start_id,
                            },
                        );
                        stack.show(ui, inner, &pal)
                    }
                };
                start = clicked.contains(&again_id) || clicked.contains(&start_id);
            },
        );
        if start {
            self.test.start(env.now);
        }
    }
}
