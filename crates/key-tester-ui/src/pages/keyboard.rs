//! Keyboard Tester (`features/keyboard-tester`).

use egui::{
    Color32, CornerRadius, Id, Pos2, Rect, ScrollArea, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};
use key_tester_core::Tool;
use key_tester_core::keyboard::{KeyDef, KeyTracker, LAYOUT, ROW_UNITS};

use super::{Env, css_ease, page_header};
use crate::anim::{SpringConfig, spring, tween_color};
use crate::input::{InputEvent, Routing, TimedInput};
use crate::text::{BODY_LINE_HEIGHT, TextSpec, galley};
use crate::theme::{Palette, with_alpha};
use crate::widgets::{
    Button, ButtonSize, ButtonVariant, Elevation, Icon, Shadow, paint_glass, paint_shadow,
};

const TOOL: Tool = Tool::KeyboardTester;
const PAGE_GAP: f32 = 24.0;
const BOARD_MIN_WIDTH: f32 = 720.0;
const BOARD_MAX_WIDTH: f32 = 1100.0;
const BOARD_PAD: f32 = 24.0;
const KEY_GAP: f32 = 8.0;
/// `pb-4` under the board, inside its scroll wrapper.
const WRAPPER_PAD_BOTTOM: f32 = 16.0;

const KEY_Y_SPRING: SpringConfig = SpringConfig::pixels(500.0, 30.0);
const KEY_SCALE_SPRING: SpringConfig = SpringConfig::unit(500.0, 30.0);

#[derive(Default)]
pub(crate) struct KeyboardPage {
    keys: KeyTracker,
}

impl KeyboardPage {
    /// Every key press is the test's (the original called `preventDefault()` on all of
    /// them), so none reach the rest of the UI.
    pub fn handle_input(&mut self, input: &TimedInput) -> Routing {
        match &input.event {
            InputEvent::KeyDown { code, .. } => {
                self.keys.key_down(code);
                Routing::Consumed
            }
            InputEvent::KeyUp { code } => {
                self.keys.key_up(code);
                Routing::ForwardToUi
            }
            InputEvent::FocusLost => {
                self.keys.release_all();
                Routing::ForwardToUi
            }
            _ => Routing::ForwardToUi,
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
        let reset = Button::new(ButtonVariant::Secondary, ButtonSize::Md)
            .icon(Icon::RotateCcw, 15.0)
            .label("Reset")
            .enabled(self.keys.tested_count() > 0);
        let reset_size = reset.size(ui);
        let (header_h, control) = page_header(ui, TOOL, origin, width, Some(reset_size), &pal);
        if let Some(pos) = control
            && reset
                .show(
                    ui,
                    Id::unique("keyboard-reset"),
                    Rect::from_min_size(pos, reset_size),
                    &pal,
                )
                .clicked()
        {
            self.keys.reset_tested();
        }

        let mut y = origin.y + header_h + PAGE_GAP;
        let legend_h = self.legend(ui, Pos2::new(origin.x, y), width, &pal);
        y += legend_h + PAGE_GAP;

        // `flex flex-1 items-center justify-center` around the board.
        let board_width = width.clamp(BOARD_MIN_WIDTH, BOARD_MAX_WIDTH);
        let board_height = board_height(board_width);
        let wrapper_height = board_height + WRAPPER_PAD_BOTTOM;
        let fill = fill_height - header_h - legend_h - 2.0 * PAGE_GAP;
        let area_height = fill.max(wrapper_height);
        let wrapper_top = y + (area_height - wrapper_height) / 2.0;
        let wrapper = Rect::from_min_size(
            Pos2::new(origin.x, wrapper_top),
            Vec2::new(width, wrapper_height),
        );
        if board_width > width {
            // Narrower than the board's minimum: it scrolls sideways (`overflow-x-auto`).
            ui.scope_builder(UiBuilder::new().max_rect(wrapper), |ui| {
                ScrollArea::horizontal()
                    .id_salt("keyboard-scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(board_width, wrapper_height),
                            egui::Sense::hover(),
                        );
                        self.board(
                            ui,
                            Rect::from_min_size(rect.min, Vec2::new(board_width, board_height)),
                            &pal,
                        );
                    });
            });
        } else {
            let left = origin.x + (width - board_width) / 2.0;
            ui.scope(|ui| {
                // The wrapper's `overflow-x-auto` also clips the board's shadow: it shows
                // only in the `pb-4` strip below the board.
                ui.set_clip_rect(wrapper.intersect(ui.clip_rect()));
                self.board(
                    ui,
                    Rect::from_min_size(
                        Pos2::new(left, wrapper_top),
                        Vec2::new(board_width, board_height),
                    ),
                    &pal,
                );
            });
        }
        header_h + PAGE_GAP + legend_h + PAGE_GAP + area_height
    }

    /// The legend bar: `glass-subtle flex flex-wrap items-center gap-x-6 gap-y-2 px-5 py-4
    /// text-sm` with the "Holding: …" readout pushed to the right (`ml-auto`).
    fn legend(&self, ui: &Ui, origin: Pos2, width: f32, pal: &Palette) -> f32 {
        const PAD_X: f32 = 20.0;
        const PAD_Y: f32 = 16.0;
        const GAP_X: f32 = 24.0;
        const GAP_Y: f32 = 8.0;
        const LINE: f32 = 20.0;
        let inner_width = width - 2.0 * PAD_X;
        let swatches: [(&str, Color32, Option<Color32>); 3] = [
            ("Currently held", pal.keyboard, None),
            (
                "Confirmed this session",
                with_alpha(pal.keyboard, 0.1),
                Some(with_alpha(pal.keyboard, 0.25)),
            ),
            ("Not tested yet", pal.ink_a(0.035), Some(pal.ink_a(0.05))),
        ];
        // Flow layout: place items left to right, wrapping when one does not fit.
        let mut items: Vec<(f32, usize)> = swatches
            .iter()
            .enumerate()
            .map(|(i, (label, _, _))| {
                (
                    12.0 + 8.0 + galley(ui, *label, TextSpec::SM, pal.ink_muted).size().x,
                    i,
                )
            })
            .collect();
        let holding = galley(ui, self.keys.holding_label(), TextSpec::SM, pal.ink_muted);
        items.push((holding.size().x, 3));
        let mut lines: Vec<Vec<(f32, usize)>> = vec![Vec::new()];
        let mut used = 0.0;
        for item in items {
            let line = lines.last_mut().expect("at least one line");
            let needed = if line.is_empty() {
                item.0
            } else {
                used + GAP_X + item.0
            };
            if !line.is_empty() && needed > inner_width {
                lines.push(vec![item]);
                used = item.0;
            } else {
                line.push(item);
                used = needed;
            }
        }
        let height = 2.0 * PAD_Y + lines.len() as f32 * LINE + (lines.len() - 1) as f32 * GAP_Y;
        let rect = Rect::from_min_size(origin, Vec2::new(width, height));
        paint_glass(ui.painter(), rect, Elevation::Subtle, None, None, pal);

        let mut y = origin.y + PAD_Y;
        for line in &lines {
            let mut x = origin.x + PAD_X;
            for &(item_width, index) in line {
                if index == 3 {
                    // `ml-auto`: flush right on its line.
                    let pos = Pos2::new(
                        origin.x + width - PAD_X - item_width,
                        y + (LINE - holding.size().y) / 2.0,
                    );
                    ui.painter().galley(pos, holding.clone(), pal.ink_muted);
                } else {
                    let (label, fill, ring) = swatches[index];
                    let swatch = Rect::from_min_size(Pos2::new(x, y + 4.0), Vec2::splat(12.0));
                    ui.painter()
                        .rect_filled(swatch, CornerRadius::same(6), fill);
                    if let Some(ring) = ring {
                        ui.painter().rect_stroke(
                            swatch,
                            CornerRadius::same(6),
                            Stroke::new(1.0, ring),
                            StrokeKind::Outside,
                        );
                    }
                    let text = galley(ui, label, TextSpec::SM, pal.ink_muted);
                    let pos = Pos2::new(x + 20.0, y + (LINE - text.size().y) / 2.0);
                    ui.painter().galley(pos, text, pal.ink_muted);
                }
                x += item_width + GAP_X;
            }
            y += LINE + GAP_Y;
        }
        height
    }

    fn board(&self, ui: &Ui, rect: Rect, pal: &Palette) {
        paint_glass(ui.painter(), rect, Elevation::Standard, None, None, pal);
        let inner_width = rect.width() - 2.0 * BOARD_PAD;
        let mut y = rect.top() + BOARD_PAD;
        for row in LAYOUT {
            let row_height = row_key_height(inner_width, row);
            let unit = (inner_width - KEY_GAP * (row.len() - 1) as f32) / ROW_UNITS;
            let mut x = rect.left() + BOARD_PAD;
            for key in row {
                let key_rect =
                    Rect::from_min_size(Pos2::new(x, y), Vec2::new(unit * key.width, row_height));
                x += unit * key.width + KEY_GAP;
                if !key.invisible {
                    self.key(ui, key, key_rect, pal);
                }
            }
            y += row_height + KEY_GAP;
        }
    }

    fn key(&self, ui: &Ui, key: &KeyDef, rect: Rect, pal: &Palette) {
        let ctx = ui.ctx();
        let id = Id::unique(("key", key.code));
        let active = self.keys.is_active(key.code);
        let tested = self.keys.is_tested(key.code);
        let dy = spring(
            ctx,
            id.with("y"),
            if active { 2.0 } else { 0.0 },
            None,
            &KEY_Y_SPRING,
        );
        let scale = spring(
            ctx,
            id.with("scale"),
            if active { 0.96 } else { 1.0 },
            None,
            &KEY_SCALE_SPRING,
        );
        let (bg, fg, ring, ring_width) = if active {
            (pal.keyboard, Color32::WHITE, pal.keyboard, 2.0)
        } else if tested {
            (
                with_alpha(pal.keyboard, 0.1),
                pal.keyboard,
                with_alpha(pal.keyboard, 0.25),
                1.0,
            )
        } else {
            (pal.ink_a(0.035), pal.ink_muted, pal.ink_a(0.05), 1.0)
        };
        let ease = css_ease();
        let bg = tween_color(ctx, id.with("bg"), bg, 0.15, ease);
        let fg = tween_color(ctx, id.with("fg"), fg, 0.15, ease);
        let ring = tween_color(ctx, id.with("ring"), ring, 0.15, ease);
        let shadow_alpha = tween_color(
            ctx,
            id.with("shadow"),
            if active {
                Color32::from_rgba_unmultiplied(52, 199, 89, 89)
            } else {
                Color32::TRANSPARENT
            },
            0.15,
            ease,
        );

        let drawn = Rect::from_center_size(rect.center() + Vec2::new(0.0, dy), rect.size() * scale);
        let radius = 12.0 * scale;
        let corner = CornerRadius::same(radius.round() as u8);
        paint_shadow(
            ui.painter(),
            drawn,
            radius,
            Shadow {
                dy: 2.0,
                blur: 14.0,
                color: shadow_alpha,
            },
        );
        ui.painter().rect_filled(drawn, corner, bg);
        ui.painter().rect_stroke(
            drawn,
            corner,
            Stroke::new(ring_width, ring),
            StrokeKind::Outside,
        );
        let spec = TextSpec::px(13.0 * scale, BODY_LINE_HEIGHT).semibold();
        let label = galley(ui, key.label, spec, fg);
        ui.painter()
            .galley(drawn.center() - label.size() / 2.0, label, fg);
    }
}

/// A key's height in a row: keys keep their aspect ratio (`aspect-ratio: width`), so
/// rows with more gaps have slightly shorter keys, exactly as the CSS grid did.
fn row_key_height(inner_width: f32, row: &[KeyDef]) -> f32 {
    (inner_width - KEY_GAP * (row.len() - 1) as f32) / ROW_UNITS
}

fn board_height(board_width: f32) -> f32 {
    let inner = board_width - 2.0 * BOARD_PAD;
    let rows: f32 = LAYOUT.iter().map(|row| row_key_height(inner, row)).sum();
    2.0 * BOARD_PAD + rows + KEY_GAP * (LAYOUT.len() - 1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_with_more_keys_are_slightly_shorter() {
        let inner = 1100.0 - 2.0 * BOARD_PAD;
        let fn_row = row_key_height(inner, LAYOUT[0]);
        let space_row = row_key_height(inner, LAYOUT[5]);
        assert!(fn_row < space_row);
        assert!((fn_row - (inner - 8.0 * 19.0) / 18.5).abs() < 1e-4);
    }
}
