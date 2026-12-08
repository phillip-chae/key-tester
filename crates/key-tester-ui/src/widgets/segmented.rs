//! A pill-style radio group with a sliding active indicator
//! (`components/ui/segmented-control.tsx`).

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo};

use super::glass::{Elevation, paint_glass};
use super::icon::{Icon, paint_icon};
use super::overlay::{paint_default_outline, title_tooltip};
use crate::anim::{PILL_SPRING, spring};
use crate::text::{BODY_LINE_HEIGHT, TextSpec, galley};
use crate::theme::Palette;
use crate::widgets::button::color_transition;

#[derive(Clone, Copy, Debug)]
pub struct SegmentedOption<'a, T> {
    pub value: T,
    pub label: &'a str,
    pub icon: Option<(Icon, f32)>,
}

/// `glass-subtle inline-flex gap-1 p-1`; each item `px-3 py-1.5 text-[13px] font-medium`
/// (`px-2.5` when icon-only).
#[derive(Clone, Copy, Debug)]
pub struct SegmentedControl<'a, T> {
    pub options: &'a [SegmentedOption<'a, T>],
    pub icon_only: bool,
}

const OUTER_PAD: f32 = 4.0;
const GAP: f32 = 4.0;
const ITEM_PAD_Y: f32 = 6.0;
const ICON_GAP: f32 = 6.0;

fn text_spec() -> TextSpec {
    TextSpec::px(13.0, BODY_LINE_HEIGHT).medium()
}

impl<'a, T: Copy + PartialEq> SegmentedControl<'a, T> {
    pub fn new(options: &'a [SegmentedOption<'a, T>], icon_only: bool) -> Self {
        Self { options, icon_only }
    }

    fn item_pad_x(&self) -> f32 {
        if self.icon_only { 10.0 } else { 12.0 }
    }

    fn item_sizes(&self, ui: &Ui) -> Vec<Vec2> {
        let text_height = text_spec().line_height;
        self.options
            .iter()
            .map(|option| {
                let icon_w = option.icon.map_or(0.0, |(_, s)| s);
                let icon_h = option.icon.map_or(0.0, |(_, s)| s);
                let (label_w, content_h) = if self.icon_only {
                    (0.0, icon_h)
                } else {
                    let w = galley(ui, option.label, text_spec(), Color32::PLACEHOLDER)
                        .size()
                        .x;
                    (w, text_height.max(icon_h))
                };
                let gap = if option.icon.is_some() && !self.icon_only {
                    ICON_GAP
                } else {
                    0.0
                };
                Vec2::new(
                    icon_w + gap + label_w + 2.0 * self.item_pad_x(),
                    content_h + 2.0 * ITEM_PAD_Y,
                )
            })
            .collect()
    }

    /// The control's natural size.
    pub fn size(&self, ui: &Ui) -> Vec2 {
        let items = self.item_sizes(ui);
        let width: f32 =
            items.iter().map(|s| s.x).sum::<f32>() + GAP * (items.len().saturating_sub(1)) as f32;
        let height = items.iter().map(|s| s.y).fold(0.0, f32::max);
        Vec2::new(width + 2.0 * OUTER_PAD, height + 2.0 * OUTER_PAD)
    }

    /// Shows the control with its top-left at `pos`. Returns the newly chosen value.
    pub fn show(&self, ui: &mut Ui, id: Id, pos: Pos2, value: T, pal: &Palette) -> Option<T> {
        let size = self.size(ui);
        let outer = Rect::from_min_size(pos, size);
        paint_glass(ui.painter(), outer, Elevation::Subtle, None, None, pal);

        let items = self.item_sizes(ui);
        let item_h = size.y - 2.0 * OUTER_PAD;
        let mut x = outer.left() + OUTER_PAD;
        let mut rects = Vec::with_capacity(items.len());
        for item in &items {
            rects.push(Rect::from_min_size(
                Pos2::new(x, outer.top() + OUTER_PAD),
                Vec2::new(item.x, item_h),
            ));
            x += item.x + GAP;
        }

        // The sliding pill (motion `layoutId`): springs from the old item to the new one.
        if let Some(active) = self.options.iter().position(|o| o.value == value) {
            let target = rects[active];
            let left = spring(
                ui.ctx(),
                id.with("pill-x"),
                target.left(),
                None,
                &PILL_SPRING,
            );
            let width = spring(
                ui.ctx(),
                id.with("pill-w"),
                target.width(),
                None,
                &PILL_SPRING,
            );
            let pill = Rect::from_min_size(
                Pos2::new(left, target.top()),
                Vec2::new(width, target.height()),
            );
            ui.painter().rect_filled(
                pill,
                CornerRadius::same((pill.height() / 2.0).round() as u8),
                pal.ink,
            );
        }

        let mut chosen = None;
        for (index, (option, rect)) in self.options.iter().zip(&rects).enumerate() {
            let item_id = id.with(index);
            let response = ui.interact(*rect, item_id, Sense::click());
            let selected = option.value == value;
            let label = option.label.to_owned();
            response
                .widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, &label));
            let target = if selected {
                pal.canvas
            } else if response.hovered() {
                pal.ink
            } else {
                pal.ink_muted
            };
            let fg = color_transition(ui, item_id.with("fg"), target);

            let icon_w = option.icon.map_or(0.0, |(_, s)| s);
            let label_galley = (!self.icon_only).then(|| galley(ui, option.label, text_spec(), fg));
            let gap = if option.icon.is_some() && label_galley.is_some() {
                ICON_GAP
            } else {
                0.0
            };
            let content_w = icon_w + gap + label_galley.as_ref().map_or(0.0, |g| g.size().x);
            let mut cx = rect.center().x - content_w / 2.0;
            if let Some((icon, size)) = option.icon {
                paint_icon(
                    ui.painter(),
                    Pos2::new(cx + size / 2.0, rect.center().y),
                    icon,
                    size,
                    fg,
                );
                cx += size + gap;
            }
            if let Some(g) = label_galley {
                let gp = Pos2::new(cx, rect.center().y - g.size().y / 2.0);
                ui.painter().galley(gp, g, fg);
            }
            if response.has_focus() {
                paint_default_outline(ui, *rect, rect.height() / 2.0, pal);
            }
            if self.icon_only {
                title_tooltip(ui, &response, option.label, pal);
            }
            if response.clicked() {
                chosen = Some(option.value);
            }
        }
        chosen
    }
}
