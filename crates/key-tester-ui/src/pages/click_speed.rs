//! Click Speed (`features/click-tester`).

use egui::{Id, Pos2, Rect, Ui, Vec2};
use key_tester_core::click_speed::{ClickResult, ClickSpeedTest, TestDuration};
use key_tester_core::{Timestamp, Tool, js};

use super::{
    Env, HistoryPanelState, PAGE_GAP, PadPointer, Stack, StackItem, Store, centered_text, css_ease,
    history_panel, history_panel_height, history_panel_width, main_row, pad_content, pad_cursor,
    pad_inner, page_header, paint_pad,
};
use crate::anim::{POP_SPRING, Presence, PresenceMotion, Visibility, tween};
use crate::input::{InputEvent, Routing, TimedInput};
use crate::text::TextSpec;
use crate::theme::with_alpha;
use crate::widgets::{Icon, SegmentedControl, SegmentedOption};

const TOOL: Tool = Tool::ClickSpeed;
/// The countdown refreshes on the original's 50 ms interval.
const TICK_MS: f64 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Idle,
    Running,
    Result,
}

/// What the result card shows; frozen while it animates out.
#[derive(Clone, Copy, Debug)]
struct ResultCard {
    result: ClickResult,
    duration: TestDuration,
    cooling: bool,
}

pub(crate) struct ClickSpeedPage {
    test: ClickSpeedTest,
    pad: PadPointer,
    presence: Presence<View>,
    card: Option<ResultCard>,
    history: HistoryPanelState,
}

impl Default for ClickSpeedPage {
    fn default() -> Self {
        Self {
            test: ClickSpeedTest::default(),
            pad: PadPointer::default(),
            presence: Presence::new(View::Idle),
            card: None,
            history: HistoryPanelState::default(),
        }
    }
}

impl ClickSpeedPage {
    fn record(store: &mut Store, finished: Option<ClickResult>) {
        if let Some(result) = finished {
            store.record(TOOL, result.cps);
        }
    }

    pub fn handle_input(
        &mut self,
        input: &TimedInput,
        store: &mut Store,
        blockers: &[Rect],
    ) -> Routing {
        self.history.handle_input(input);
        if let InputEvent::PointerButton {
            pos,
            primary: true,
            pressed,
        } = &input.event
            && self.pad.button(*pos, *pressed, blockers)
        {
            let finished = self.test.register_click(input.at);
            Self::record(store, finished);
        }
        Routing::ForwardToUi
    }

    /// Ends a run whose time is up.
    pub fn frame_start(&mut self, now: Timestamp, store: &mut Store) {
        let finished = self.test.advance_to(now);
        Self::record(store, finished);
    }

    /// When the page next needs a frame without any input.
    pub fn next_deadline(&self, now: Timestamp) -> Option<Timestamp> {
        let tick = self.test.is_running().then(|| now.add_millis(TICK_MS));
        match (tick, self.test.next_deadline(now)) {
            (Some(a), Some(b)) => Some(if a.as_millis() < b.as_millis() { a } else { b }),
            (a, b) => a.or(b),
        }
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
        let options = TestDuration::ALL.map(|d| SegmentedOption {
            value: d,
            label: d.label(),
            icon: None,
        });
        let control = SegmentedControl::new(&options, false);
        let control_size = control.size(ui);
        let (header_h, control_pos) =
            page_header(ui, TOOL, origin, width, Some(control_size), &pal);
        if let Some(pos) = control_pos
            && let Some(duration) = control.show(
                ui,
                Id::unique("click-duration-pill"),
                pos,
                self.test.duration(),
                &pal,
            )
        {
            self.test.change_duration(duration);
        }

        let top = origin.y + header_h + PAGE_GAP;
        let history = env.store.history(TOOL);
        let history_size = Vec2::new(
            history_panel_width(ui, TOOL, history, env.store),
            history_panel_height(history),
        );
        let row = main_row(
            Pos2::new(origin.x, top),
            width,
            fill_height - header_h - PAGE_GAP,
            env.wide,
            history_size,
            0.0,
        );
        self.show_pad(ui, row.pad, env);
        history_panel(ui, row.history, TOOL, env, &mut self.history);
        header_h + PAGE_GAP + row.height
    }

    fn show_pad(&mut self, ui: &mut Ui, pad: Rect, env: &mut Env<'_>) {
        let pal = env.pal;
        let now = env.now;
        let cooling = self.test.is_cooling_down(now);
        let view = if let Some(result) = self.test.result() {
            self.card = Some(ResultCard {
                result,
                duration: self.test.duration(),
                cooling,
            });
            View::Result
        } else if self.test.is_running() {
            View::Running
        } else {
            View::Idle
        };
        // `transition-opacity duration-300`, `opacity-60` while cooling down.
        let pad_opacity = tween(
            ui.ctx(),
            Id::unique("click-pad-opacity"),
            if cooling { 0.6 } else { 1.0 },
            0.3,
            css_ease(),
        );
        let accent = pal.click;
        ui.scope(|ui| {
            ui.multiply_opacity(pad_opacity);
            paint_pad(ui, pad, Some(with_alpha(accent, 0.05)), &pal, &mut self.pad);
        });
        if !cooling {
            pad_cursor(ui, &self.pad, env.blockers);
        }

        let motion = |view| match view {
            View::Result => PresenceMotion::Pop {
                scale_from: 0.85,
                spring: POP_SPRING,
            },
            View::Idle | View::Running => PresenceMotion::Fade,
        };
        let (shown, visibility) = self.presence.update(ui.ctx(), view, motion);
        let visibility = Visibility {
            opacity: visibility.opacity * pad_opacity,
            ..visibility
        };
        let inner = pad_inner(pad);
        let duration = self.test.duration();
        let card = self.card;
        let test = &self.test;
        pad_content(ui, Id::unique("click-pad-content"), pad, visibility, |ui| {
            let w = inner.width();
            let mut stack = Stack::new(8.0);
            match shown {
                View::Result => {
                    let Some(card) = card else { return };
                    stack.push(centered_text(
                        ui,
                        js::number_to_string(card.result.cps),
                        TextSpec::XL6.bold_tabular(),
                        accent,
                        w,
                    ));
                    stack.push(centered_text(
                        ui,
                        "CLICKS / SECOND",
                        TextSpec::SM.medium().wide(),
                        pal.ink_muted,
                        w,
                    ));
                    let suffix = if card.cooling {
                        " · cooling down…"
                    } else {
                        " · click to try again"
                    };
                    let summary = format!(
                        "{} clicks in {}s{suffix}",
                        card.result.clicks,
                        card.duration.seconds()
                    );
                    stack.push_spaced(
                        16.0,
                        centered_text(ui, summary, TextSpec::SM, pal.ink_muted, w),
                    );
                }
                View::Running => {
                    stack.push(centered_text(
                        ui,
                        test.click_count().to_string(),
                        TextSpec::XL7.bold_tabular(),
                        accent,
                        w,
                    ));
                    let countdown = format!("{}s left", js::to_fixed(test.time_left_secs(now), 1));
                    stack.push(centered_text(
                        ui,
                        countdown,
                        TextSpec::SM.medium(),
                        pal.ink_muted,
                        w,
                    ));
                    if let Some(gap) = test.last_interval_ms() {
                        let gap_label = format!("Last gap: {} ms", js::number_to_string(gap));
                        stack.push_spaced(
                            16.0,
                            centered_text(ui, gap_label, TextSpec::XS, pal.ink_subtle, w),
                        );
                    }
                }
                View::Idle => {
                    let mut idle = Stack::new(12.0);
                    idle.push(StackItem::Icon {
                        icon: Icon::MousePointerClick,
                        size: 48.0,
                        color: accent,
                    });
                    idle.push(centered_text(
                        ui,
                        "Click as fast as you can",
                        TextSpec::XL.semibold(),
                        pal.ink,
                        w,
                    ));
                    let hint = format!("First click starts a {}-second run.", duration.seconds());
                    idle.push(centered_text(ui, hint, TextSpec::SM, pal.ink_muted, w));
                    stack = idle;
                }
            }
            stack.show(ui, inner, &pal);
        });
    }
}
