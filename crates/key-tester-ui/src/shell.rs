//! The app frame (`components/layout`): sidebar, top bar and theme toggle.

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo};
use key_tester_core::{ThemePreference, Tool};

use crate::anim::{PILL_SPRING, spring, tween_color};
use crate::pages::{css_ease, tool_icon};
use crate::text::{SM_RATIO, TextSpec, galley};
use crate::theme::{Palette, with_alpha};
use crate::widgets::{
    Badge, BadgeTone, Elevation, Icon, SegmentedControl, SegmentedOption, paint_default_outline,
    paint_glass, paint_icon,
};

/// Width of the desktop sidebar when open.
pub(crate) const SIDEBAR_WIDTH: f32 = 256.0;
/// Width of the mobile overlay sidebar (`w-72`).
pub(crate) const MOBILE_SIDEBAR_WIDTH: f32 = 288.0;
const SIDEBAR_PAD: f32 = 16.0;
const NAV_GAP: f32 = 4.0;
const NAV_PAD_X: f32 = 14.0;
const NAV_PAD_Y: f32 = 10.0;
/// A nav item's height: `py-2.5` around the text line, or around the badge, which
/// inherits `text-sm`'s line-height ratio (11px × 20/14) plus its `py-1`.
fn nav_item_height(tool: Tool) -> f32 {
    let content = if tool.is_new() {
        11.0 * SM_RATIO + 8.0
    } else {
        20.0
    };
    content + 2.0 * NAV_PAD_Y
}

/// Height of the sidebar's content: title, nav and version line, inside `p-4`.
pub(crate) fn sidebar_natural_height() -> f32 {
    let nav: f32 = Tool::ALL.iter().map(|t| nav_item_height(*t)).sum::<f32>()
        + NAV_GAP * (Tool::ALL.len() - 1) as f32;
    2.0 * SIDEBAR_PAD + 28.0 + 24.0 + nav + 16.0 + 16.0
}

/// Paints the sidebar card (`glass flex flex-col p-4`) at `rect` and returns the tool
/// the user clicked. The version line sits at the bottom (`mt-auto`).
pub(crate) fn sidebar(
    ui: &mut Ui,
    rect: Rect,
    route: Tool,
    version: &str,
    id: Id,
    pal: &Palette,
) -> Option<Tool> {
    paint_glass(ui.painter(), rect, Elevation::Standard, None, None, pal);
    let inner = rect.shrink(SIDEBAR_PAD);
    let title = galley(ui, "Key Tester", TextSpec::XL.bold().tight(), pal.ink);
    ui.painter()
        .galley(Pos2::new(inner.left() + 8.0, inner.top()), title, pal.ink);

    let mut y = inner.top() + 28.0 + 24.0;
    let mut item_rects = Vec::with_capacity(Tool::ALL.len());
    for tool in Tool::ALL {
        let h = nav_item_height(tool);
        item_rects.push(Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), h),
        ));
        y += h + NAV_GAP;
    }

    // The active pill slides between items (motion `layoutId="nav-active-pill"`).
    let active = Tool::ALL.iter().position(|t| *t == route).unwrap_or(0);
    let target = item_rects[active];
    let pill_top = spring(
        ui.ctx(),
        id.with("pill-y"),
        target.top() - rect.top(),
        None,
        &PILL_SPRING,
    );
    let pill_h = spring(
        ui.ctx(),
        id.with("pill-h"),
        target.height(),
        None,
        &PILL_SPRING,
    );
    let pill_fill = with_alpha(pal.accent(route.accent()), 0.1);
    let pill = Rect::from_min_size(
        Pos2::new(target.left(), rect.top() + pill_top),
        Vec2::new(target.width(), pill_h),
    );
    ui.painter()
        .rect_filled(pill, CornerRadius::same(16), pill_fill);

    let mut clicked = None;
    for (tool, item) in Tool::ALL.into_iter().zip(item_rects) {
        let item_id = id.with(tool.path());
        let response = ui.interact(item, item_id, Sense::click());
        let is_active = tool == route;
        response.widget_info(|| WidgetInfo::selected(Role::Link, true, is_active, tool.label()));
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // The link's colour transitions; the active label is ink outright.
        let link = tween_color(
            ui.ctx(),
            item_id.with("fg"),
            if response.hovered() {
                pal.ink
            } else {
                pal.ink_muted
            },
            0.15,
            css_ease(),
        );
        let accent = pal.accent(tool.accent());
        let icon_color = if is_active { accent } else { link };
        let label_color = if is_active { pal.ink } else { link };
        let icon_center = Pos2::new(item.left() + NAV_PAD_X + 9.0, item.center().y);
        paint_icon(ui.painter(), icon_center, tool_icon(tool), 18.0, icon_color);
        let label = galley(ui, tool.label(), TextSpec::SM.medium(), label_color);
        let label_pos = Pos2::new(
            item.left() + NAV_PAD_X + 18.0 + 12.0,
            item.center().y - label.size().y / 2.0,
        );
        ui.painter().galley(label_pos, label, label_color);
        if tool.is_new() {
            let badge = Badge::new("New", BadgeTone::Accent(accent));
            let size = badge.size(ui, SM_RATIO);
            let pos = Pos2::new(
                item.right() - NAV_PAD_X - size.x,
                item.center().y - size.y / 2.0,
            );
            badge.paint(ui, pos, SM_RATIO, pal);
        }
        if response.has_focus() {
            paint_default_outline(ui, item, 16.0, pal);
        }
        if response.clicked() {
            clicked = Some(tool);
        }
    }

    let version_text = format!("v{version}");
    let version = galley(ui, version_text, TextSpec::XS, pal.ink_muted);
    let pos = Pos2::new(inner.left() + NAV_PAD_X, inner.bottom() - version.size().y);
    ui.painter().galley(pos, version, pal.ink_muted);
    clicked
}

/// The theme switch (`ThemeToggle`): an icon-only segmented control.
pub(crate) fn theme_toggle_options() -> [SegmentedOption<'static, ThemePreference>; 3] {
    [
        SegmentedOption {
            value: ThemePreference::Light,
            label: "Light theme",
            icon: Some((Icon::Sun, 15.0)),
        },
        SegmentedOption {
            value: ThemePreference::Dark,
            label: "Dark theme",
            icon: Some((Icon::Moon, 15.0)),
        },
        SegmentedOption {
            value: ThemePreference::System,
            label: "Match system",
            icon: Some((Icon::Monitor, 15.0)),
        },
    ]
}

pub(crate) fn theme_toggle_size(ui: &Ui) -> Vec2 {
    SegmentedControl::new(&theme_toggle_options(), true).size(ui)
}

pub(crate) fn theme_toggle(
    ui: &mut Ui,
    pos: Pos2,
    preference: ThemePreference,
    pal: &Palette,
) -> Option<ThemePreference> {
    let options = theme_toggle_options();
    SegmentedControl::new(&options, true).show(
        ui,
        Id::unique("theme-toggle-pill"),
        pos,
        preference,
        pal,
    )
}

/// The mobile backdrop's colour at a given visibility (`bg-black/40`).
pub(crate) fn backdrop_color(opacity: f32) -> Color32 {
    Color32::from_black_alpha((0.4 * 255.0 * opacity.clamp(0.0, 1.0)).round() as u8)
}
