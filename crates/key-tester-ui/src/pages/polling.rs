//! Polling Rate (`features/polling-rate`).

use egui::{Id, Pos2, Rect, Ui, Vec2};
use key_tester_core::polling::{
    MIN_SAMPLES, PeakEstimate, PollingRateTest, PollingResult, TEST_DURATION_MS,
};
use key_tester_core::{Timestamp, Tool, js};

use super::{
    Env, HistoryPanelState, MAX_W_XS, PAGE_GAP, PadPointer, Stack, StackItem, Store, centered_text,
    footnote, footnote_height, history_panel, history_panel_height, history_panel_width, main_row,
    pad_content, pad_inner, page_header, paint_pad,
};
use crate::anim::{POP_SPRING, Presence, PresenceMotion};
use crate::input::{InputEvent, Routing, TimedInput};
use crate::text::TextSpec;
use crate::theme::with_alpha;
use crate::widgets::{Badge, BadgeTone, Button, ButtonSize, ButtonVariant, Icon};

const TOOL: Tool = Tool::PollingRate;

/// Where the pointer timestamps come from, which decides what the note under the
/// page says about accuracy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerTiming {
    /// A browser, which aligns mouse-move events to animation frames.
    #[default]
    Browser,
    /// A native host stamping each OS event as it arrives.
    Native,
}

impl PointerTiming {
    fn peak_estimate(self) -> PeakEstimate {
        match self {
            PointerTiming::Browser => PeakEstimate::ShortestGap,
            PointerTiming::Native => PeakEstimate::Sustained,
        }
    }

    fn footnote(self) -> &'static str {
        match self {
            PointerTiming::Browser => {
                "Browsers throttle and coalesce mouse-move events, so this reads as an estimate — it can undercount a \
                 high-polling-rate gaming mouse (500\u{a0}Hz+), but is consistent enough to compare before/after changes."
            }
            PointerTiming::Native => {
                "Mouse-move events are timed as the operating system delivers them, which can batch or smooth them, so \
                 this reads as an estimate — it is consistent enough to compare before/after changes."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Idle,
    Running,
    Result,
}

pub(crate) struct PollingPage {
    test: PollingRateTest,
    pad: PadPointer,
    presence: Presence<View>,
    card: Option<PollingResult>,
    history: HistoryPanelState,
}

impl Default for PollingPage {
    fn default() -> Self {
        Self {
            test: PollingRateTest::default(),
            pad: PadPointer::default(),
            presence: Presence::new(View::Idle),
            card: None,
            history: HistoryPanelState::default(),
        }
    }
}

impl PollingPage {
    fn record(store: &mut Store, finished: Option<PollingResult>) {
        if let Some(result) = finished.filter(PollingResult::is_valid) {
            store.record(TOOL, result.avg_hz);
        }
    }

    pub fn handle_input(
        &mut self,
        input: &TimedInput,
        store: &mut Store,
        blockers: &[Rect],
    ) -> Routing {
        self.history.handle_input(input);
        if let InputEvent::PointerMoved { pos } = &input.event
            && self.pad.hit(*pos, blockers)
        {
            let finished = self.test.pointer_moved(input.at);
            Self::record(store, finished);
        }
        Routing::ForwardToUi
    }

    pub fn frame_start(&mut self, now: Timestamp, store: &mut Store) {
        let finished = self.test.advance_to(now);
        Self::record(store, finished);
    }

    /// The live readout updates every frame while running (`requestAnimationFrame`).
    pub fn wants_continuous_frames(&self) -> bool {
        self.test.is_running()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        origin: Pos2,
        width: f32,
        fill_height: f32,
        timing: PointerTiming,
        env: &mut Env<'_>,
    ) -> f32 {
        let pal = env.pal;
        let badge = Badge::new("Estimate", BadgeTone::Accent(pal.polling));
        let badge_size = badge.size(ui, crate::text::BODY_LINE_HEIGHT);
        let (header_h, badge_pos) = page_header(ui, TOOL, origin, width, Some(badge_size), &pal);
        if let Some(pos) = badge_pos {
            badge.paint(ui, pos, crate::text::BODY_LINE_HEIGHT, &pal);
        }

        let note = timing.footnote();
        let note_h = footnote_height(ui, width, note);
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
        self.show_pad(ui, row.pad, timing, env);
        history_panel(ui, row.history, TOOL, env, &mut self.history);
        let note_top = top + row.height + PAGE_GAP;
        footnote(ui, Pos2::new(origin.x, note_top), width, note, &pal);
        header_h + PAGE_GAP + row.height + PAGE_GAP + note_h
    }

    fn show_pad(&mut self, ui: &mut Ui, pad: Rect, timing: PointerTiming, env: &mut Env<'_>) {
        let pal = env.pal;
        let accent = pal.polling;
        paint_pad(ui, pad, Some(with_alpha(accent, 0.05)), &pal, &mut self.pad);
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
        let live = self.test.live_hz();
        let time_left = self.test.time_left_ms(env.now);
        let mut start = false;
        pad_content(
            ui,
            Id::unique("polling-pad-content"),
            pad,
            visibility,
            |ui| {
                let w = inner.width();
                let narrow = w.min(MAX_W_XS);
                let again_id = Id::unique("polling-again");
                let start_id = Id::unique("polling-start");
                let clicked = match shown {
                    View::Result => {
                        let Some(result) = card else { return };
                        let mut stack = Stack::new(8.0);
                        if result.sample_count < MIN_SAMPLES {
                            stack.push(centered_text(
                                ui,
                                "Not enough movement",
                                TextSpec::XL.semibold(),
                                pal.ink,
                                w,
                            ));
                            let hint = "Keep the mouse moving inside this panel for the full 3 seconds, then try again.";
                            stack.push(centered_text(
                                ui,
                                hint,
                                TextSpec::SM,
                                pal.ink_muted,
                                narrow,
                            ));
                        } else {
                            let avg = js::number_to_string(result.avg_hz);
                            stack.push(centered_text(
                                ui,
                                avg,
                                TextSpec::XL6.bold_tabular(),
                                accent,
                                w,
                            ));
                            stack.push(centered_text(
                                ui,
                                "HZ (AVERAGE)",
                                TextSpec::SM.medium().wide(),
                                pal.ink_muted,
                                w,
                            ));
                            let detail = format!(
                                "Peak {} Hz · {} samples",
                                js::number_to_string(result.max_hz),
                                result.sample_count
                            );
                            stack.push_spaced(
                                16.0,
                                centered_text(ui, detail, TextSpec::SM, pal.ink_muted, w),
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
                        let mut stack = Stack::new(8.0);
                        let value = live.map_or_else(|| "—".to_owned(), js::number_to_string);
                        stack.push(centered_text(
                            ui,
                            value,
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
                        let left = format!(
                            "Keep moving · {}s left",
                            js::to_fixed(time_left / 1000.0, 1)
                        );
                        stack.push_spaced(
                            16.0,
                            centered_text(ui, left, TextSpec::SM, pal.ink_muted, w),
                        );
                        stack.show(ui, inner, &pal)
                    }
                    View::Idle => {
                        let mut stack = Stack::new(12.0);
                        stack.push(StackItem::Icon {
                            icon: Icon::Activity,
                            size: 48.0,
                            color: accent,
                        });
                        stack.push(centered_text(
                            ui,
                            "Mouse polling rate",
                            TextSpec::XL.semibold(),
                            pal.ink,
                            w,
                        ));
                        let hint = format!(
                            "Start the test, then move your mouse around inside this panel for {} seconds.",
                            js::number_to_string(TEST_DURATION_MS / 1000.0)
                        );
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
            self.test = PollingRateTest::new(timing.peak_estimate());
            self.test.start(env.now);
        }
    }
}
