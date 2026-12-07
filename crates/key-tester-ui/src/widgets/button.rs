//! The pill button (`components/ui/button.tsx`).

use egui::{Color32, CornerRadius, Id, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};

use super::glass::{Elevation, Shadow, paint_glass, paint_shadow};
use super::icon::{Icon, paint_icon};
use super::overlay::paint_focus_ring;
use crate::anim::{CubicBezier, tween, tween_color};
use crate::text::{BODY_LINE_HEIGHT, TextSpec, galley};
use crate::theme::{Palette, with_alpha};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Solid ink pill.
    Primary,
    /// Subtle glass pill (the default).
    #[default]
    Secondary,
    /// Transparent until hovered.
    Ghost,
    /// Red tint.
    Destructive,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    #[default]
    Md,
    Lg,
    /// A 40×40 icon-only button.
    Icon,
}

impl ButtonSize {
    fn height(self) -> f32 {
        match self {
            ButtonSize::Sm => 32.0,
            ButtonSize::Md | ButtonSize::Icon => 40.0,
            ButtonSize::Lg => 48.0,
        }
    }

    fn padding_x(self) -> f32 {
        match self {
            ButtonSize::Sm => 12.0,
            ButtonSize::Md => 16.0,
            ButtonSize::Lg => 24.0,
            ButtonSize::Icon => 0.0,
        }
    }

    fn gap(self) -> f32 {
        match self {
            ButtonSize::Sm => 6.0,
            _ => 8.0,
        }
    }

    fn text(self) -> TextSpec {
        match self {
            ButtonSize::Sm => TextSpec::px(13.0, BODY_LINE_HEIGHT),
            ButtonSize::Md | ButtonSize::Icon => TextSpec::SM,
            ButtonSize::Lg => TextSpec::px(15.0, BODY_LINE_HEIGHT),
        }
        .medium()
    }
}

/// Duration and curve of the button's `transition-all`.
const TRANSITION_SECONDS: f64 = 0.2;

/// A button with an optional leading icon and an optional label.
#[derive(Clone, Debug)]
pub struct Button<'a> {
    pub variant: ButtonVariant,
    pub size: ButtonSize,
    pub icon: Option<(Icon, f32)>,
    pub label: Option<&'a str>,
    /// Accessible name when there is no visible label.
    pub accessible_label: Option<&'a str>,
    pub enabled: bool,
}

impl<'a> Button<'a> {
    pub fn new(variant: ButtonVariant, size: ButtonSize) -> Self {
        Self {
            variant,
            size,
            icon: None,
            label: None,
            accessible_label: None,
            enabled: true,
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: Icon, size: f32) -> Self {
        self.icon = Some((icon, size));
        self
    }

    #[must_use]
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    #[must_use]
    pub fn accessible_label(mut self, label: &'a str) -> Self {
        self.accessible_label = Some(label);
        self
    }

    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn content_width(&self, ui: &Ui) -> f32 {
        let icon = self.icon.map_or(0.0, |(_, size)| size);
        let label = self.label.map_or(0.0, |label| {
            galley(ui, label, self.size.text(), Color32::PLACEHOLDER)
                .size()
                .x
        });
        let gap = if self.icon.is_some() && self.label.is_some() {
            self.size.gap()
        } else {
            0.0
        };
        icon + gap + label
    }

    /// The button's natural size.
    pub fn size(&self, ui: &Ui) -> Vec2 {
        let height = self.size.height();
        if self.size == ButtonSize::Icon {
            return Vec2::splat(height);
        }
        Vec2::new(self.content_width(ui) + 2.0 * self.size.padding_x(), height)
    }

    /// Shows the button in `rect` (content is centred, so a wider rect gives a
    /// full-width button).
    pub fn show(self, ui: &mut Ui, id: Id, rect: Rect, pal: &Palette) -> Response {
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, id, sense);
        let name = self
            .label
            .or(self.accessible_label)
            .unwrap_or_default()
            .to_owned();
        let enabled = self.enabled;
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &name));

        let ctx = ui.ctx().clone();
        let hovered = self.enabled && response.hovered();
        let pressed = self.enabled && response.is_pointer_button_down_on();
        let ease = CubicBezier::GLASS;
        let hover_t = tween(
            &ctx,
            id.with("hover"),
            f32::from(u8::from(hovered)),
            TRANSITION_SECONDS,
            ease,
        );
        let lift = tween(
            &ctx,
            id.with("lift"),
            if hovered && !pressed { -1.0 } else { 0.0 },
            TRANSITION_SECONDS,
            ease,
        );
        let scale = tween(
            &ctx,
            id.with("scale"),
            if pressed { 0.97 } else { 1.0 },
            TRANSITION_SECONDS,
            ease,
        );
        let opacity = tween(
            &ctx,
            id.with("opacity"),
            if self.enabled { 1.0 } else { 0.4 },
            TRANSITION_SECONDS,
            ease,
        );

        let drawn =
            Rect::from_center_size(rect.center() + Vec2::new(0.0, lift), rect.size() * scale);
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(opacity);
        let radius = drawn.height() / 2.0;
        let corner = CornerRadius::same(radius.round() as u8);

        let ink = match self.variant {
            ButtonVariant::Primary => pal.canvas,
            ButtonVariant::Secondary | ButtonVariant::Ghost => pal.ink,
            ButtonVariant::Destructive => pal.danger,
        };
        let mut fg = ink;
        match self.variant {
            ButtonVariant::Primary => {
                // `hover:opacity-90` fades the whole button.
                painter.multiply_opacity(1.0 - 0.1 * hover_t);
                paint_shadow(
                    &painter,
                    drawn,
                    radius,
                    Shadow {
                        dy: 2.0,
                        blur: 10.0,
                        color: Color32::from_black_alpha(46),
                    },
                );
                painter.rect_filled(drawn, corner, pal.ink);
            }
            ButtonVariant::Secondary => {
                // `hover:brightness-110` brightens everything, text included.
                let factor = 1.0 + 0.1 * hover_t;
                let fill = brighten(pal.glass_subtle_bg, factor);
                paint_glass(
                    &painter,
                    drawn,
                    Elevation::Subtle,
                    Some(radius),
                    Some(fill),
                    pal,
                );
                fg = brighten(ink, factor);
            }
            ButtonVariant::Ghost => {
                painter.rect_filled(drawn, corner, pal.ink_a(0.06 * hover_t));
            }
            ButtonVariant::Destructive => {
                let alpha = 0.10 + 0.05 * hover_t;
                painter.rect_filled(drawn, corner, with_alpha(pal.danger, alpha));
            }
        }

        // Content, centred and scaled with the button.
        let spec = self.size.text();
        let spec = TextSpec {
            size: spec.size * scale,
            line_height: spec.line_height * scale,
            ..spec
        };
        let label_galley = self.label.map(|label| galley(ui, label, spec, fg));
        let icon_size = self.icon.map_or(0.0, |(_, size)| size * scale);
        let gap = if self.icon.is_some() && self.label.is_some() {
            self.size.gap() * scale
        } else {
            0.0
        };
        let content_w = icon_size + gap + label_galley.as_ref().map_or(0.0, |g| g.size().x);
        let mut x = drawn.center().x - content_w / 2.0;
        if let Some((icon, _)) = self.icon {
            paint_icon(
                &painter,
                egui::pos2(x + icon_size / 2.0, drawn.center().y),
                icon,
                icon_size,
                fg,
            );
            x += icon_size + gap;
        }
        if let Some(g) = label_galley {
            let pos = egui::pos2(x, drawn.center().y - g.size().y / 2.0);
            painter.galley(pos, g, fg);
        }

        if response.has_focus() {
            paint_focus_ring(ui, drawn, radius, pal);
        }
        response
    }
}

/// CSS `filter: brightness(f)` on one colour.
fn brighten(color: Color32, factor: f32) -> Color32 {
    let [red, green, blue, alpha] = color.to_srgba_unmultiplied();
    let scale = |v: u8| (f32::from(v) * factor).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(scale(red), scale(green), scale(blue), alpha)
}

/// A colour transition used by small text-only controls (`transition-colors`, 150ms).
pub(crate) fn color_transition(ui: &Ui, id: Id, target: Color32) -> Color32 {
    tween_color(
        ui.ctx(),
        id,
        target,
        0.15,
        CubicBezier::new(0.4, 0.0, 0.2, 1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_scales_channels_and_keeps_alpha() {
        let c = brighten(Color32::from_rgb(100, 200, 250), 1.1);
        assert_eq!(c, Color32::from_rgb(110, 220, 255));
        let translucent = brighten(Color32::from_rgba_unmultiplied(100, 100, 100, 128), 1.1);
        assert_eq!(translucent.a(), 128);
    }
}
