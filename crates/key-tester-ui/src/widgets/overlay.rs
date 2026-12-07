//! Floating layers: the popover, the confirm dialog, tooltips, and focus rings.
//!
//! Dismissal follows the Radix primitives the original used: a popover closes on a
//! pointer press outside it or on Escape (handled by the app when it processes raw
//! input, so a press that closes the popover is seen in order with the click that
//! follows); a dialog is modal, closes on a press outside it, on Escape, or with its
//! buttons.

use egui::emath::TSTransform;
use egui::{
    Align, Area, Color32, Context, CornerRadius, Id, LayerId, Order, Pos2, Rect, Response, Role,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
};

use super::button::{Button, ButtonSize, ButtonVariant, color_transition};
use super::glass::{Elevation, paint_glass};
use super::icon::{Icon, paint_icon};
use crate::anim::{CubicBezier, tween};
use crate::text::{TextSpec, galley, job};
use crate::theme::Palette;

// --- Focus rings -------------------------------------------------------------------

fn focus_visible_id() -> Id {
    Id::unique("key-tester-focus-visible")
}

/// Tracks the browser's `:focus-visible` heuristic: rings show after keyboard
/// navigation and hide again after a pointer press. Call once at the start of a frame.
pub fn update_focus_visible(ctx: &Context) {
    let (tabbed, pressed) = ctx.input(|i| {
        let tabbed = i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Tab,
                    pressed: true,
                    ..
                }
            )
        });
        (tabbed, i.pointer.any_pressed())
    });
    if tabbed || pressed {
        ctx.data_mut(|d| d.insert_temp(focus_visible_id(), tabbed && !pressed));
    }
}

/// Whether keyboard focus should currently be drawn.
pub fn focus_visible(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(focus_visible_id()))
        .unwrap_or(false)
}

/// `focus-visible:ring-2 ring-ink/25 ring-offset-2 ring-offset-canvas`.
pub fn paint_focus_ring(ui: &Ui, rect: Rect, radius: f32, pal: &Palette) {
    if !focus_visible(ui.ctx()) {
        return;
    }
    let painter = ui.painter();
    let offset = rect.expand(1.0);
    painter.rect_stroke(
        offset,
        CornerRadius::same((radius + 1.0).round() as u8),
        Stroke::new(2.0, pal.canvas),
        StrokeKind::Middle,
    );
    let ring = rect.expand(3.0);
    painter.rect_stroke(
        ring,
        CornerRadius::same((radius + 3.0).round() as u8),
        Stroke::new(2.0, pal.ink_a(0.25)),
        StrokeKind::Middle,
    );
}

/// The browser's default focus outline, for controls the original did not style.
pub fn paint_default_outline(ui: &Ui, rect: Rect, radius: f32, pal: &Palette) {
    if !focus_visible(ui.ctx()) {
        return;
    }
    let (inner, outer) = match pal.theme {
        key_tester_core::ResolvedTheme::Light => {
            (Color32::from_rgb(0x10, 0x10, 0x10), Color32::WHITE)
        }
        key_tester_core::ResolvedTheme::Dark => {
            (Color32::WHITE, Color32::from_rgb(0x10, 0x10, 0x10))
        }
    };
    let painter = ui.painter();
    painter.rect_stroke(
        rect.expand(1.0),
        CornerRadius::same((radius + 1.0).round() as u8),
        Stroke::new(2.0, inner),
        StrokeKind::Middle,
    );
    painter.rect_stroke(
        rect.expand(2.5),
        CornerRadius::same((radius + 2.5).round() as u8),
        Stroke::new(1.0, outer),
        StrokeKind::Middle,
    );
}

// --- Shared layer helpers -------------------------------------------------------------

/// An entrance animation: opacity, scale about `origin`, and a vertical offset.
fn entrance(ctx: &Context, id: Id, seconds: f64, from_scale: f32, from_dy: f32) -> (f32, f32, f32) {
    let t = tween(ctx, id, 1.0, seconds, CubicBezier::GLASS);
    (t, from_scale + (1.0 - from_scale) * t, from_dy * (1.0 - t))
}

fn transform_about(origin: Pos2, scale: f32, dy: f32) -> TSTransform {
    TSTransform::from_translation(origin.to_vec2() + Vec2::new(0.0, dy))
        * TSTransform::from_scaling(scale)
        * TSTransform::from_translation(-origin.to_vec2())
}

// --- Popover ---------------------------------------------------------------------------

/// Open/closed state of a popover, kept by the owner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PopoverState {
    open: bool,
    /// Bumped on every opening so the entrance animation restarts.
    generation: u32,
}

impl PopoverState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool) {
        if open && !self.open {
            self.generation = self.generation.wrapping_add(1);
        }
        self.open = open;
    }

    pub fn toggle(&mut self) {
        self.set_open(!self.open);
    }
}

/// `PopoverContent`: `glass-heavy w-72 p-5`, below its trigger, right-aligned to it,
/// 10 points away; `animate-popover-in`.
#[derive(Debug)]
pub struct Popover;

impl Popover {
    pub const WIDTH: f32 = 288.0;
    pub const PADDING: f32 = 20.0;
    const OFFSET: f32 = 10.0;

    /// Shows an open popover of `content_height` (inside the padding) anchored to
    /// `trigger`. `content` paints into the given inner rect. Returns the popover rect.
    pub fn show(
        ctx: &Context,
        id: Id,
        state: &PopoverState,
        trigger: Rect,
        content_height: f32,
        pal: &Palette,
        content: impl FnOnce(&mut Ui, Rect),
    ) -> Rect {
        let viewport = ctx.content_rect();
        let size = Vec2::new(Self::WIDTH, content_height + 2.0 * Self::PADDING);
        let mut min = Pos2::new(trigger.right() - size.x, trigger.bottom() + Self::OFFSET);
        // Radix shifts the content to stay inside the viewport.
        min.x = min.x.clamp(
            viewport.left(),
            (viewport.right() - size.x).max(viewport.left()),
        );
        let rect = Rect::from_min_size(min, size);
        let anim_id = id.with(("enter", state.generation));
        let (opacity, scale, dy) = entrance(ctx, anim_id, 0.18, 0.96, -4.0);
        let layer = LayerId::new(Order::Foreground, id);
        Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.multiply_opacity(opacity);
                // Clicks on the popover background stay in the popover.
                let _ = ui.interact(rect, id.with("bg"), Sense::click());
                paint_glass(ui.painter(), rect, Elevation::Heavy, None, None, pal);
                let inner = rect.shrink(Self::PADDING);
                ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| content(ui, inner));
                ui.allocate_rect(rect, Sense::hover());
            });
        // Transform origin: the corner nearest the trigger (top right).
        let origin = Pos2::new(rect.right(), rect.top());
        ctx.transform_layer_shapes_after_rounding(layer, transform_about(origin, scale, dy));
        rect
    }
}

// --- Confirm dialog ----------------------------------------------------------------------

/// What the user chose in a [`ConfirmDialog`] this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAction {
    /// Still open.
    None,
    /// Closed with Cancel or the close button.
    Dismissed,
    Confirmed,
}

/// The history panel's "Clear history?" dialog (`DialogContent`: modal, `glass-heavy
/// w-[calc(100%-2rem)] max-w-md p-6`, centred, over a `bg-black/40` overlay).
///
/// Escape and presses outside the dialog are handled by the owner when it processes
/// raw input (see the module docs).
#[derive(Debug)]
pub struct ConfirmDialog<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub cancel_label: &'a str,
    pub confirm_label: &'a str,
}

impl ConfirmDialog<'_> {
    const MAX_WIDTH: f32 = 448.0;
    const PADDING: f32 = 24.0;
    const TITLE_HEIGHT: f32 = 28.0;

    /// Shows the open dialog. `generation` changes each time it opens (restarting the
    /// entrance animation); `just_opened` moves focus to the first button, as Radix
    /// does. Returns the user's choice and the dialog's rect.
    pub fn show(
        &self,
        ctx: &Context,
        id: Id,
        generation: u32,
        just_opened: bool,
        pal: &Palette,
    ) -> (DialogAction, Rect) {
        let viewport = ctx.content_rect();
        let width = (viewport.width() - 32.0).min(Self::MAX_WIDTH);
        let text_width = width - 2.0 * Self::PADDING;
        let mut action = DialogAction::None;

        // `animate-overlay-in` (0.2s ease-out) and `animate-dialog-in` (0.25s).
        let overlay_t = tween(
            ctx,
            id.with(("overlay-in", generation)),
            1.0,
            0.2,
            CubicBezier::EASE_OUT,
        );
        let (opacity, scale, dy) =
            entrance(ctx, id.with(("dialog-in", generation)), 0.25, 0.96, 8.0);

        let overlay_id = id.with("overlay");
        let overlay_layer = LayerId::new(Order::Foreground, overlay_id);
        Area::new(overlay_id)
            .order(Order::Foreground)
            .fixed_pos(viewport.min)
            .movable(false)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.memory_mut(|m| m.set_modal_layer(overlay_layer));
                let alpha = (0.4 * 255.0 * overlay_t).round() as u8;
                ui.painter()
                    .rect_filled(viewport, 0.0, Color32::from_black_alpha(alpha));
                // Swallow clicks on the overlay so nothing underneath reacts.
                let _ = ui.interact(viewport, overlay_id.with("hit"), Sense::click());
                ui.allocate_rect(viewport, Sense::hover());
            });

        let painter = ctx.layer_painter(overlay_layer);
        let title_galley = painter.layout_job(job(
            self.title,
            TextSpec::XL.semibold(),
            pal.ink,
            None,
            Align::LEFT,
        ));
        let desc_galley = painter.layout_job(job(
            self.description,
            TextSpec::SM,
            pal.ink_muted,
            Some(text_width),
            Align::LEFT,
        ));
        let desc_h = desc_galley.size().y;
        let height = 2.0 * Self::PADDING + Self::TITLE_HEIGHT + 8.0 + desc_h + 24.0 + 40.0;
        let rect = Rect::from_center_size(viewport.center(), Vec2::new(width, height));

        let content_id = id.with("content");
        let content_layer = LayerId::new(Order::Foreground, content_id);
        Area::new(content_id)
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.multiply_opacity(opacity);
                let _ = ui.interact(rect, content_id.with("bg"), Sense::click());
                paint_glass(ui.painter(), rect, Elevation::Heavy, None, None, pal);
                let inner = rect.shrink(Self::PADDING);
                ui.painter().galley(inner.min, title_galley, pal.ink);
                let desc_pos = Pos2::new(inner.left(), inner.top() + Self::TITLE_HEIGHT + 8.0);
                ui.painter().galley(desc_pos, desc_galley, pal.ink_muted);

                // `mt-6 flex justify-end gap-2`: ghost Cancel, destructive confirm.
                let buttons_top = desc_pos.y + desc_h + 24.0;
                let confirm = Button::new(ButtonVariant::Destructive, ButtonSize::Md)
                    .label(self.confirm_label);
                let cancel =
                    Button::new(ButtonVariant::Ghost, ButtonSize::Md).label(self.cancel_label);
                let confirm_size = confirm.size(ui);
                let cancel_size = cancel.size(ui);
                let confirm_rect = Rect::from_min_size(
                    Pos2::new(inner.right() - confirm_size.x, buttons_top),
                    confirm_size,
                );
                let cancel_rect = Rect::from_min_size(
                    Pos2::new(confirm_rect.left() - 8.0 - cancel_size.x, buttons_top),
                    cancel_size,
                );
                let cancel_id = id.with("cancel");
                if just_opened {
                    ui.memory_mut(|m| m.request_focus(cancel_id));
                }
                if cancel.show(ui, cancel_id, cancel_rect, pal).clicked() {
                    action = DialogAction::Dismissed;
                }
                if confirm
                    .show(ui, id.with("confirm"), confirm_rect, pal)
                    .clicked()
                {
                    action = DialogAction::Confirmed;
                }
                // `absolute right-4 top-4 rounded-full p-1.5` around a 16px ×.
                let close_rect = Rect::from_min_size(
                    Pos2::new(rect.right() - 16.0 - 28.0, rect.top() + 16.0),
                    Vec2::splat(28.0),
                );
                if close_button(ui, id.with("close"), close_rect, "Close", 16.0, pal).clicked() {
                    action = DialogAction::Dismissed;
                }
                ui.allocate_rect(rect, Sense::hover());
            });
        ctx.set_sublayer(overlay_layer, content_layer);
        ctx.transform_layer_shapes_after_rounding(
            content_layer,
            transform_about(rect.center(), scale, dy),
        );
        (action, rect)
    }
}

/// A small round icon button that tints on hover (the dialog's × and the history
/// entries' delete buttons).
pub fn close_button(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    label: &str,
    icon_size: f32,
    pal: &Palette,
) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let name = label.to_owned();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    let hovered = response.hovered();
    let bg = color_transition(
        ui,
        id.with("bg"),
        pal.ink_a(if hovered { 0.06 } else { 0.0 }),
    );
    let fg = color_transition(
        ui,
        id.with("fg"),
        if hovered { pal.ink } else { pal.ink_muted },
    );
    ui.painter().rect_filled(
        rect,
        CornerRadius::same((rect.height() / 2.0).round() as u8),
        bg,
    );
    paint_icon(ui.painter(), rect.center(), Icon::X, icon_size, fg);
    if response.has_focus() {
        paint_focus_ring(ui, rect, rect.height() / 2.0, pal);
    }
    response
}

// --- Tooltips ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct TooltipSlot {
    hover_start: Option<f64>,
    /// After a press, stays hidden until the pointer leaves.
    suppressed: bool,
    shown_since: Option<f64>,
}

fn tooltip_slot(ui: &Ui, response: &Response, delay: f64) -> Option<f64> {
    let id = response.id.with("tooltip");
    let ctx = ui.ctx();
    let time = ctx.input(|i| i.time);
    let mut slot = ctx
        .data(|d| d.get_temp::<TooltipSlot>(id))
        .unwrap_or_default();
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on() || response.clicked();
    let keyboard_focus = response.has_focus() && focus_visible(ctx);
    if !hovered {
        slot.hover_start = None;
        slot.suppressed = false;
    } else if slot.hover_start.is_none() {
        slot.hover_start = Some(time);
    }
    if pressed {
        slot.suppressed = true;
    }
    let due = slot.hover_start.is_some_and(|start| time - start >= delay);
    let visible = !slot.suppressed && (due || keyboard_focus);
    if visible {
        slot.shown_since.get_or_insert(time);
    } else {
        slot.shown_since = None;
        if let Some(start) = slot.hover_start
            && !slot.suppressed
        {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                (start + delay - time).max(0.0),
            ));
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, slot));
    slot.shown_since
}

/// A Radix tooltip below `response` (`glass-subtle px-3 py-1.5 text-xs font-medium`),
/// shown after 200 ms of hovering or on keyboard focus.
pub fn tooltip(ui: &Ui, response: &Response, text: &str, pal: &Palette) {
    let Some(shown_since) = tooltip_slot(ui, response, 0.2) else {
        return;
    };
    let ctx = ui.ctx();
    let g = galley(ui, text, TextSpec::XS.medium(), pal.ink);
    let size = g.size() + Vec2::new(24.0, 12.0);
    let anchor = response.rect;
    let viewport = ctx.content_rect();
    let mut min = Pos2::new(anchor.center().x - size.x / 2.0, anchor.bottom() + 8.0);
    min.x = min.x.clamp(
        viewport.left(),
        (viewport.right() - size.x).max(viewport.left()),
    );
    let rect = Rect::from_min_size(min, size);
    let id = response.id.with("tooltip-area");
    let elapsed = ctx.input(|i| i.time) - shown_since;
    let t = CubicBezier::GLASS.eval(elapsed / 0.18) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    Area::new(id)
        .order(Order::Tooltip)
        .fixed_pos(rect.min)
        .movable(false)
        .interactable(false)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            paint_glass(ui.painter(), rect, Elevation::Subtle, None, None, pal);
            ui.painter()
                .galley(rect.min + Vec2::new(12.0, 6.0), g, pal.ink);
            ui.allocate_rect(rect, Sense::hover());
        });
    let origin = Pos2::new(rect.center().x, rect.top());
    let scale = 0.96 + 0.04 * t;
    ctx.transform_layer_shapes_after_rounding(
        LayerId::new(Order::Tooltip, id),
        transform_about(origin, scale, -4.0 * (1.0 - t)),
    );
}

/// A native `title` tooltip: plain, near the pointer, after a short hover.
pub fn title_tooltip(ui: &Ui, response: &Response, text: &str, pal: &Palette) {
    if tooltip_slot(ui, response, 0.6).is_none() || response.has_focus() && !response.hovered() {
        return;
    }
    let ctx = ui.ctx();
    let Some(pointer) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let (bg, fg, border) = match pal.theme {
        key_tester_core::ResolvedTheme::Light => (
            Color32::WHITE,
            Color32::from_rgb(0x1d, 0x1d, 0x1f),
            Color32::from_gray(0xb4),
        ),
        key_tester_core::ResolvedTheme::Dark => (
            Color32::from_rgb(0x2b, 0x2b, 0x2b),
            Color32::from_gray(0xee),
            Color32::from_gray(0x55),
        ),
    };
    let g = galley(ui, text, TextSpec::XS, fg);
    let size = g.size() + Vec2::new(12.0, 6.0);
    let viewport = ctx.content_rect();
    let mut min = pointer + Vec2::new(0.0, 20.0);
    min.x = min.x.clamp(
        viewport.left(),
        (viewport.right() - size.x).max(viewport.left()),
    );
    if min.y + size.y > viewport.bottom() {
        min.y = pointer.y - 8.0 - size.y;
    }
    let rect = Rect::from_min_size(min, size);
    Area::new(response.id.with("title-tooltip"))
        .order(Order::Tooltip)
        .fixed_pos(rect.min)
        .movable(false)
        .interactable(false)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0, border),
                StrokeKind::Inside,
            );
            ui.painter().galley(rect.min + Vec2::new(6.0, 3.0), g, fg);
            ui.allocate_rect(rect, Sense::hover());
        });
}
