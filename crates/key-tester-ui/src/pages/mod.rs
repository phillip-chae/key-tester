//! The five tool pages and the pieces they share (`PageHeader`, `HistoryPanel`, the
//! clickable test pads).

pub(crate) mod click_speed;
pub(crate) mod keyboard;
pub(crate) mod polling;
pub(crate) mod reaction;
pub(crate) mod refresh;

use std::sync::Arc;

use egui::emath::TSTransform;
use egui::{Align, Color32, CornerRadius, Galley, Id, LayerId, Pos2, Rect, Ui, UiBuilder, Vec2};
use key_tester_core::history::format_uuid_v4;
use key_tester_core::persist::PersistedState;
use key_tester_core::{History, HistoryEntry, Timestamp, Tool};

use crate::anim::{CubicBezier, Visibility, tween_color};
use crate::input::{InputEvent, TimedInput};
use crate::text::{BODY_LINE_HEIGHT, TextSpec, galley, wrapped_galley};
use crate::theme::{Palette, with_alpha};
use crate::timefmt::{HourCycle, format_local_time};
use crate::widgets::{
    Button, ButtonSize, ButtonVariant, ConfirmDialog, DialogAction, Elevation, Icon, paint_glass,
    paint_icon, title_tooltip,
};

/// Persisted data plus the services pages need to change it.
pub(crate) struct Store {
    pub state: PersistedState,
    /// Set whenever `state` changes; the host saves and clears it.
    pub dirty: bool,
    pub rng: fastrand::Rng,
    /// `Date.now()`: milliseconds since the Unix epoch.
    pub wall_clock: Box<dyn Fn() -> i64 + Send>,
    pub hour_cycle: HourCycle,
}

impl Store {
    pub fn history(&self, tool: Tool) -> &History {
        static EMPTY: History = History::EMPTY;
        self.state.histories.get(tool).unwrap_or(&EMPTY)
    }

    /// Appends a result, like the original's `setHistory(prev => [...prev, entry])`.
    pub fn record(&mut self, tool: Tool, value: f64) {
        let mut bytes = [0u8; 16];
        for b in &mut bytes {
            *b = self.rng.u8(..);
        }
        let entry = HistoryEntry {
            id: format_uuid_v4(bytes),
            value,
            date: (self.wall_clock)(),
        };
        if let Some(history) = self.state.histories.get_mut(tool) {
            history.push(entry);
            self.dirty = true;
        }
    }

    pub fn delete(&mut self, tool: Tool, id: &str) {
        if let Some(history) = self.state.histories.get_mut(tool) {
            history.delete(id);
            self.dirty = true;
        }
    }

    pub fn clear(&mut self, tool: Tool) {
        if let Some(history) = self.state.histories.get_mut(tool) {
            history.clear();
            self.dirty = true;
        }
    }
}

/// What a page needs while it draws.
pub(crate) struct Env<'a> {
    pub pal: Palette,
    pub now: Timestamp,
    pub store: &'a mut Store,
    /// Rects that cover the page this frame (popover, dialog, mobile sidebar). Pads
    /// ignore presses there.
    pub blockers: &'a mut Vec<Rect>,
    /// Whether the viewport is at least Tailwind's `lg` (1024 px) wide.
    pub wide: bool,
}

/// A page's vertical gaps (`gap-5`; the keyboard page uses `gap-6`).
pub(crate) const PAGE_GAP: f32 = 20.0;

// --- Page header ------------------------------------------------------------------------

/// The header row: `PageHeader` on the left and an optional control on the right,
/// wrapping onto two lines when narrow (`flex flex-wrap items-start justify-between
/// gap-4`). Returns the row's height and where the control goes.
pub(crate) fn page_header(
    ui: &Ui,
    tool: Tool,
    origin: Pos2,
    width: f32,
    control: Option<Vec2>,
    pal: &Palette,
) -> (f32, Option<Pos2>) {
    const ICON_BOX: f32 = 48.0;
    const ICON_GAP: f32 = 16.0;
    const ROW_GAP: f32 = 16.0;
    let title_spec = TextSpec::XXL.semibold();
    let desc_spec = TextSpec::SM;
    let natural_text = galley(ui, tool.label(), title_spec, pal.ink).size().x.max(
        galley(ui, tool.description(), desc_spec, pal.ink_muted)
            .size()
            .x,
    );
    let natural = ICON_BOX + ICON_GAP + natural_text;
    let one_line = control.is_none_or(|c| natural + ROW_GAP + c.x <= width);
    let header_width = natural.min(width);
    let text_width = (header_width - ICON_BOX - ICON_GAP).max(0.0);

    let title = wrapped_galley(
        ui,
        tool.label(),
        title_spec,
        pal.ink,
        text_width.ceil() + 0.5,
        Align::LEFT,
    );
    let desc = wrapped_galley(
        ui,
        tool.description(),
        desc_spec,
        pal.ink_muted,
        text_width.ceil() + 0.5,
        Align::LEFT,
    );
    let text_left = origin.x + ICON_BOX + ICON_GAP;
    let desc_top = origin.y + title.size().y + 4.0;
    let header_height = ICON_BOX.max(title.size().y + 4.0 + desc.size().y);

    let accent = pal.accent(tool.accent());
    let icon_rect = Rect::from_min_size(origin, Vec2::splat(ICON_BOX));
    ui.painter()
        .rect_filled(icon_rect, CornerRadius::same(16), with_alpha(accent, 0.1));
    paint_icon(
        ui.painter(),
        icon_rect.center(),
        tool_icon(tool),
        22.0,
        accent,
    );
    ui.painter()
        .galley(Pos2::new(text_left, origin.y), title, pal.ink);
    ui.painter()
        .galley(Pos2::new(text_left, desc_top), desc, pal.ink_muted);

    match control {
        None => (header_height, None),
        Some(size) if one_line => (
            header_height.max(size.y),
            Some(Pos2::new(origin.x + width - size.x, origin.y)),
        ),
        Some(size) => (
            header_height + ROW_GAP + size.y,
            Some(Pos2::new(origin.x, origin.y + header_height + ROW_GAP)),
        ),
    }
}

/// The page's Lucide icon.
pub(crate) fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::ReactionTimer => Icon::Zap,
        Tool::KeyboardTester => Icon::Keyboard,
        Tool::ClickSpeed => Icon::MousePointerClick,
        Tool::PollingRate => Icon::Activity,
        Tool::RefreshRate => Icon::Monitor,
    }
}

// --- History panel ----------------------------------------------------------------------

/// Local state of a history panel (its confirm dialog).
#[derive(Clone, Debug, Default)]
pub(crate) struct HistoryPanelState {
    pub confirm_open: bool,
    generation: u32,
    just_opened: bool,
    /// The dialog's rect last frame, for outside-press dismissal.
    pub dialog_rect: Option<Rect>,
}

impl HistoryPanelState {
    pub fn open_confirm(&mut self) {
        self.confirm_open = true;
        self.generation = self.generation.wrapping_add(1);
        self.just_opened = true;
    }

    pub fn close_confirm(&mut self) {
        self.confirm_open = false;
        self.dialog_rect = None;
    }

    /// Radix dismissal: a press outside the open dialog, or Escape, closes it.
    pub fn handle_input(&mut self, input: &TimedInput) {
        if !self.confirm_open {
            return;
        }
        match &input.event {
            InputEvent::PointerButton {
                pos, pressed: true, ..
            } if self.dialog_rect.is_some_and(|rect| !rect.contains(*pos)) => {
                self.close_confirm();
            }
            InputEvent::KeyDown { code, .. } if code == "Escape" => self.close_confirm(),
            _ => {}
        }
    }
}

const PANEL_PAD: f32 = 20.0;
const ENTRY_PAD_X: f32 = 16.0;
const ENTRY_HEIGHT: f32 = 12.0 + 22.5 + 16.0 + 12.0;
const ENTRY_GAP: f32 = 8.0;
const DELETE_SIZE: f32 = 26.0;
const HEADER_HEIGHT: f32 = 28.0;
const EMPTY_HEIGHT: f32 = 40.0 + 20.0;
const CLEAR_HEIGHT: f32 = 32.0;

fn value_spec() -> TextSpec {
    TextSpec::px(15.0, BODY_LINE_HEIGHT).semibold()
}

fn clear_button(enabled: bool) -> Button<'static> {
    Button::new(ButtonVariant::Destructive, ButtonSize::Sm)
        .icon(Icon::Trash2, 14.0)
        .label("Clear History")
        .enabled(enabled)
}

fn count_label(tool: Tool, history: &History) -> String {
    format!("{} {}", history.len(), tool.history_unit_label())
}

/// The panel's width: like the original, it shrinks to fit its content (it is a
/// flex item with no width of its own inside its `w-80` wrapper).
pub(crate) fn history_panel_width(ui: &Ui, tool: Tool, history: &History, store: &Store) -> f32 {
    let header = galley(ui, "History", TextSpec::LG.semibold(), Color32::PLACEHOLDER)
        .size()
        .x
        + galley(
            ui,
            count_label(tool, history),
            TextSpec::XS,
            Color32::PLACEHOLDER,
        )
        .size()
        .x;
    let list = if history.is_empty() {
        galley(ui, "No results yet.", TextSpec::SM, Color32::PLACEHOLDER)
            .size()
            .x
    } else {
        history
            .entries()
            .iter()
            .map(|entry| {
                let value = galley(
                    ui,
                    tool.format_history_value(entry.value),
                    value_spec(),
                    Color32::PLACEHOLDER,
                )
                .size()
                .x;
                let time = galley(
                    ui,
                    format_local_time(entry.date, store.hour_cycle),
                    TextSpec::XS,
                    Color32::PLACEHOLDER,
                )
                .size()
                .x;
                2.0 * ENTRY_PAD_X + value.max(time) + DELETE_SIZE
            })
            .fold(0.0, f32::max)
    };
    let button = clear_button(true).size(ui).x;
    2.0 * PANEL_PAD + header.max(list).max(button)
}

/// The height the panel needs to show every entry (the list never scrolls on its own;
/// the page grows instead, as in the original).
pub(crate) fn history_panel_height(history: &History) -> f32 {
    let n = history.len();
    let list = if n == 0 {
        EMPTY_HEIGHT
    } else {
        n as f32 * ENTRY_HEIGHT + (n - 1) as f32 * ENTRY_GAP
    };
    2.0 * PANEL_PAD + HEADER_HEIGHT + 16.0 + list + 16.0 + CLEAR_HEIGHT
}

/// Draws a history panel in `rect` and its confirm dialog when open.
pub(crate) fn history_panel(
    ui: &mut Ui,
    rect: Rect,
    tool: Tool,
    env: &mut Env<'_>,
    state: &mut HistoryPanelState,
) {
    let pal = env.pal;
    let accent = pal.accent(tool.accent());
    let id = Id::unique(("history", tool.path()));
    paint_glass(ui.painter(), rect, Elevation::Standard, None, None, &pal);
    let inner = rect.shrink(PANEL_PAD);

    let history = env.store.history(tool).clone();
    let title = galley(ui, "History", TextSpec::LG.semibold(), pal.ink);
    ui.painter().galley(inner.min, title, pal.ink);
    let count = galley(ui, count_label(tool, &history), TextSpec::XS, pal.ink_muted);
    let count_pos = Pos2::new(
        inner.right() - count.size().x,
        inner.top() + (HEADER_HEIGHT - count.size().y) / 2.0,
    );
    ui.painter().galley(count_pos, count, pal.ink_muted);

    let list_top = inner.top() + HEADER_HEIGHT + 16.0;
    let mut delete = None;
    if history.is_empty() {
        let empty = galley(ui, "No results yet.", TextSpec::SM, pal.ink_muted);
        let pos = Pos2::new(inner.center().x - empty.size().x / 2.0, list_top + 40.0);
        ui.painter().galley(pos, empty, pal.ink_muted);
    } else {
        let mut y = list_top;
        for entry in history.newest_first() {
            let entry_rect = Rect::from_min_size(
                Pos2::new(inner.left(), y),
                Vec2::new(inner.width(), ENTRY_HEIGHT),
            );
            y += ENTRY_HEIGHT + ENTRY_GAP;
            if !ui.clip_rect().intersects(entry_rect) {
                continue;
            }
            ui.painter()
                .rect_filled(entry_rect, CornerRadius::same(12), pal.ink_a(0.04));
            let value = galley(
                ui,
                tool.format_history_value(entry.value),
                value_spec(),
                accent,
            );
            let text_left = entry_rect.left() + ENTRY_PAD_X;
            ui.painter()
                .galley(Pos2::new(text_left, entry_rect.top() + 12.0), value, accent);
            let time = galley(
                ui,
                format_local_time(entry.date, env.store.hour_cycle),
                TextSpec::XS,
                pal.ink_muted,
            );
            ui.painter().galley(
                Pos2::new(text_left, entry_rect.top() + 12.0 + 22.5),
                time,
                pal.ink_muted,
            );

            let button_rect = Rect::from_center_size(
                Pos2::new(
                    entry_rect.right() - ENTRY_PAD_X - DELETE_SIZE / 2.0,
                    entry_rect.center().y,
                ),
                Vec2::splat(DELETE_SIZE),
            );
            let button_id = id.with(("delete", entry.id.as_str()));
            let response = delete_button(ui, button_id, button_rect, &pal);
            title_tooltip(ui, &response, "Delete entry", &pal);
            if response.clicked() {
                delete = Some(entry.id.clone());
            }
        }
    }
    if let Some(entry_id) = delete {
        env.store.delete(tool, &entry_id);
    }

    let clear_rect = Rect::from_min_max(
        Pos2::new(inner.left(), inner.bottom() - CLEAR_HEIGHT),
        inner.max,
    );
    let clear_id = id.with("clear");
    if clear_button(!history.is_empty())
        .show(ui, clear_id, clear_rect, &pal)
        .clicked()
    {
        state.open_confirm();
    }

    if state.confirm_open {
        let description = format!(
            "This will permanently delete {} recorded {}. This can't be undone.",
            history.len(),
            tool.history_unit_label()
        );
        let dialog = ConfirmDialog {
            title: "Clear history?",
            description: &description,
            cancel_label: "Cancel",
            confirm_label: "Clear",
        };
        let (action, dialog_rect) = dialog.show(
            ui.ctx(),
            id.with("dialog"),
            state.generation,
            state.just_opened,
            &pal,
        );
        state.just_opened = false;
        state.dialog_rect = Some(dialog_rect);
        env.blockers.push(ui.ctx().content_rect());
        match action {
            DialogAction::None => {}
            DialogAction::Dismissed => state.close_confirm(),
            DialogAction::Confirmed => {
                env.store.clear(tool);
                state.close_confirm();
            }
        }
        if !state.confirm_open {
            ui.memory_mut(|m| m.request_focus(clear_id));
        }
    }
}

/// The per-entry delete button: `rounded-full p-1.5 text-ink-subtle hover:bg-ink/[0.06]
/// hover:text-danger` around a 14px ×.
fn delete_button(ui: &mut Ui, id: Id, rect: Rect, pal: &Palette) -> egui::Response {
    let response = ui.interact(rect, id, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Delete entry"));
    let hovered = response.hovered();
    let bg = tween_color(
        ui.ctx(),
        id.with("bg"),
        pal.ink_a(if hovered { 0.06 } else { 0.0 }),
        0.15,
        css_ease(),
    );
    let fg = tween_color(
        ui.ctx(),
        id.with("fg"),
        if hovered { pal.danger } else { pal.ink_subtle },
        0.15,
        css_ease(),
    );
    ui.painter().rect_filled(
        rect,
        CornerRadius::same((rect.height() / 2.0).round() as u8),
        bg,
    );
    paint_icon(ui.painter(), rect.center(), Icon::X, 14.0, fg);
    if response.has_focus() {
        crate::widgets::paint_default_outline(ui, rect, rect.height() / 2.0, pal);
    }
    response
}

/// Tailwind's default transition curve.
pub(crate) fn css_ease() -> CubicBezier {
    CubicBezier::new(0.4, 0.0, 0.2, 1.0)
}

// --- Main row and pads ------------------------------------------------------------------

/// Where the test pad and the history panel go (`flex flex-1 flex-col gap-5
/// lg:flex-row`, the history wrapper `min-h-[360px] w-full lg:w-80 lg:shrink-0`).
pub(crate) struct MainRow {
    pub pad: Rect,
    pub history: Rect,
    pub height: f32,
}

const PAD_MIN_HEIGHT: f32 = 320.0;
const HISTORY_MIN_HEIGHT: f32 = 360.0;
const HISTORY_WRAPPER_WIDTH: f32 = 320.0;

/// Lays out the main row. `fill_height` is what the row gets from `flex-1`; it grows
/// past that when its content needs more.
pub(crate) fn main_row(
    origin: Pos2,
    width: f32,
    fill_height: f32,
    wide: bool,
    history_size: Vec2,
    pad_min: f32,
) -> MainRow {
    let pad_min = pad_min.max(PAD_MIN_HEIGHT);
    let history_height = history_size.y.max(HISTORY_MIN_HEIGHT);
    if wide {
        let height = fill_height.max(pad_min).max(history_height);
        let pad_width = (width - PAGE_GAP - HISTORY_WRAPPER_WIDTH).max(0.0);
        MainRow {
            pad: Rect::from_min_size(origin, Vec2::new(pad_width, height)),
            history: Rect::from_min_size(
                Pos2::new(origin.x + pad_width + PAGE_GAP, origin.y),
                Vec2::new(history_size.x, height),
            ),
            height,
        }
    } else {
        let pad_height = (fill_height - PAGE_GAP - history_height).max(pad_min);
        MainRow {
            pad: Rect::from_min_size(origin, Vec2::new(width, pad_height)),
            history: Rect::from_min_size(
                Pos2::new(origin.x, origin.y + pad_height + PAGE_GAP),
                Vec2::new(history_size.x.min(width), history_height),
            ),
            height: pad_height + PAGE_GAP + history_height,
        }
    }
}

/// Tracks presses on a test pad with DOM click semantics: a click is a primary-button
/// press and release both on the pad (and not on something covering it).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PadPointer {
    /// The pad's on-screen rect last frame.
    pub rect: Option<Rect>,
    pressed: bool,
}

impl PadPointer {
    pub fn hit(&self, pos: Pos2, blockers: &[Rect]) -> bool {
        self.rect.is_some_and(|r| r.contains(pos)) && !blockers.iter().any(|b| b.contains(pos))
    }

    /// Feeds a primary-button event; returns whether it completed a click.
    pub fn button(&mut self, pos: Pos2, pressed: bool, blockers: &[Rect]) -> bool {
        let hit = self.hit(pos, blockers);
        if pressed {
            self.pressed = hit;
            false
        } else {
            std::mem::take(&mut self.pressed) && hit
        }
    }
}

/// Paints the test pad's glass, tinted with `fill`, and records its rect.
pub(crate) fn paint_pad(
    ui: &Ui,
    rect: Rect,
    fill: Option<Color32>,
    pal: &Palette,
    pointer: &mut PadPointer,
) {
    paint_glass(ui.painter(), rect, Elevation::Standard, None, fill, pal);
    pointer.rect = Some(rect.intersect(ui.clip_rect()));
}

/// Shows the pointer cursor over a clickable pad.
pub(crate) fn pad_cursor(ui: &Ui, pointer: &PadPointer, blockers: &[Rect]) {
    let hovering = ui
        .ctx()
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| pointer.hit(p, blockers));
    if hovering {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// Runs `content` in its own layer above the pad so it can be faded and scaled as a
/// unit (motion's `initial`/`exit` pops).
pub(crate) fn pad_content(
    ui: &mut Ui,
    id: Id,
    pad: Rect,
    visibility: Visibility,
    content: impl FnOnce(&mut Ui),
) {
    let layer = LayerId::new(ui.layer_id().order, id);
    ui.ctx().set_sublayer(ui.layer_id(), layer);
    ui.scope_builder(UiBuilder::new().layer_id(layer).max_rect(pad), |ui| {
        ui.set_clip_rect(pad.intersect(ui.clip_rect()));
        ui.multiply_opacity(visibility.opacity);
        content(ui);
    });
    if (visibility.scale - 1.0).abs() > f32::EPSILON {
        let c = pad.center().to_vec2();
        let t = TSTransform::from_translation(c)
            * TSTransform::from_scaling(visibility.scale)
            * TSTransform::from_translation(-c);
        ui.ctx().transform_layer_shapes_after_rounding(layer, t);
    }
}

// --- Centred content stacks -------------------------------------------------------------

/// One item of a centred column.
pub(crate) enum StackItem<'a> {
    Icon {
        icon: Icon,
        size: f32,
        color: Color32,
    },
    Text {
        galley: Arc<Galley>,
        color: Color32,
    },
    Button {
        button: Button<'a>,
        id: Id,
    },
    /// A `h-2 w-full rounded-full` progress bar.
    Progress {
        width: f32,
        fraction: f32,
        track: Color32,
        fill: Color32,
    },
}

impl StackItem<'_> {
    fn size(&self, ui: &Ui) -> Vec2 {
        match self {
            StackItem::Icon { size, .. } => Vec2::splat(*size),
            StackItem::Text { galley, .. } => galley.rect.size(),
            StackItem::Button { button, .. } => button.size(ui),
            StackItem::Progress { width, .. } => Vec2::new(*width, 8.0),
        }
    }
}

/// A centred column (`flex flex-col items-center gap-N`, with nested blocks and
/// `mt-*` margins expressed as the space before each item).
pub(crate) struct Stack<'a> {
    gap: f32,
    items: Vec<(f32, StackItem<'a>)>,
}

impl<'a> Stack<'a> {
    pub fn new(gap: f32) -> Self {
        Self {
            gap,
            items: Vec::new(),
        }
    }

    /// Adds an item `gap` below the previous one.
    pub fn push(&mut self, item: StackItem<'a>) {
        let space = if self.items.is_empty() { 0.0 } else { self.gap };
        self.items.push((space, item));
    }

    /// Adds an item `space` below the previous one.
    pub fn push_spaced(&mut self, space: f32, item: StackItem<'a>) {
        self.items.push((space, item));
    }

    /// Paints the column centred in `area`. Returns the ids of clicked buttons.
    pub fn show(self, ui: &mut Ui, area: Rect, pal: &Palette) -> Vec<Id> {
        let sizes: Vec<Vec2> = self.items.iter().map(|(_, item)| item.size(ui)).collect();
        let total: f32 = sizes.iter().map(|s| s.y).sum::<f32>()
            + self.items.iter().map(|(space, _)| space).sum::<f32>();
        let mut y = area.center().y - total / 2.0;
        let mut clicked = Vec::new();
        for ((space, item), size) in self.items.into_iter().zip(sizes) {
            y += space;
            let rect = Rect::from_min_size(Pos2::new(area.center().x - size.x / 2.0, y), size);
            match item {
                StackItem::Icon { icon, size, color } => {
                    paint_icon(ui.painter(), rect.center(), icon, size, color);
                }
                StackItem::Text { galley, color } => {
                    let pos = rect.min - galley.rect.min.to_vec2();
                    ui.painter().galley(pos, galley, color);
                }
                StackItem::Button { button, id } => {
                    if button.show(ui, id, rect, pal).clicked() {
                        clicked.push(id);
                    }
                }
                StackItem::Progress {
                    fraction,
                    track,
                    fill,
                    ..
                } => {
                    let corner = CornerRadius::same(4);
                    ui.painter().rect_filled(rect, corner, track);
                    let width = rect.width() * fraction.clamp(0.0, 1.0);
                    if width > 0.0 {
                        let filled = Rect::from_min_size(rect.min, Vec2::new(width, rect.height()));
                        // `overflow-hidden rounded-full` on the track clips the fill.
                        let clipped = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                        clipped.rect_filled(filled, corner, fill);
                    }
                }
            }
            y += size.y;
        }
        clicked
    }
}

/// Centred, wrapped text (`text-center`, wrapping at `max_width`).
pub(crate) fn centered_text(
    ui: &Ui,
    text: impl Into<String>,
    spec: TextSpec,
    color: Color32,
    max_width: f32,
) -> StackItem<'static> {
    StackItem::Text {
        galley: wrapped_galley(ui, text, spec, color, max_width, Align::Center),
        color,
    }
}

/// `text-xs text-ink-subtle` note under a page.
pub(crate) fn footnote(ui: &Ui, origin: Pos2, width: f32, text: &str, pal: &Palette) -> f32 {
    let g = wrapped_galley(ui, text, TextSpec::XS, pal.ink_subtle, width, Align::LEFT);
    let height = g.size().y;
    ui.painter().galley(origin, g, pal.ink_subtle);
    height
}

/// Height of [`footnote`] without painting it.
pub(crate) fn footnote_height(ui: &Ui, width: f32, text: &str) -> f32 {
    wrapped_galley(
        ui,
        text,
        TextSpec::XS,
        Color32::PLACEHOLDER,
        width,
        Align::LEFT,
    )
    .size()
    .y
}

/// A page's content width for wrapped pad text: the pad minus its `p-8`.
pub(crate) fn pad_inner(pad: Rect) -> Rect {
    pad.shrink(32.0)
}

/// `max-w-xs`.
pub(crate) const MAX_W_XS: f32 = 320.0;
