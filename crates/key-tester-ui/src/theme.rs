//! Colour tokens of the "Liquid Glass" design (the original `index.css` custom properties).

use egui::Color32;
use key_tester_core::{ResolvedTheme, ToolAccent};

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// `rgba(r, g, b, a)` with a CSS alpha in `0.0..=1.0`.
fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, alpha(a))
}

fn alpha(a: f32) -> u8 {
    (a.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A token colour with CSS opacity applied (`bg-ink/[0.04]`, `bg-tool-timer/10`, …).
pub fn with_alpha(color: Color32, a: f32) -> Color32 {
    let [r, g, b, base] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, alpha(a * f32::from(base) / 255.0))
}

/// Linear interpolation between two colours in gamma space (how CSS transitions blend).
pub fn lerp_color(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let a = from.to_srgba_unmultiplied();
    let b = to.to_srgba_unmultiplied();
    let mix = |i: usize| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8;
    Color32::from_rgba_unmultiplied(mix(0), mix(1), mix(2), mix(3))
}

/// All colours for one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub theme: ResolvedTheme,
    pub canvas: Color32,
    pub ink: Color32,
    pub ink_muted: Color32,
    pub ink_subtle: Color32,
    pub timer: Color32,
    pub keyboard: Color32,
    pub click: Color32,
    pub polling: Color32,
    pub refresh: Color32,
    pub danger: Color32,
    pub glass_subtle_bg: Color32,
    pub glass_bg: Color32,
    pub glass_heavy_bg: Color32,
    pub glass_highlight: Color32,
    pub glass_hairline: Color32,
    pub glass_shadow: Color32,
}

impl Palette {
    // Colours are written as the CSS hex values they come from.
    #[allow(clippy::unreadable_literal)]
    pub fn for_theme(theme: ResolvedTheme) -> Self {
        match theme {
            ResolvedTheme::Light => Self {
                theme,
                canvas: rgb(0xf5f5f7),
                ink: rgb(0x1d1d1f),
                ink_muted: rgb(0x6e6e73),
                ink_subtle: rgb(0x98989d),
                timer: rgb(0x007aff),
                keyboard: rgb(0x34c759),
                click: rgb(0xff9500),
                polling: rgb(0xaf52de),
                refresh: rgb(0xff2d55),
                danger: rgb(0xff3b30),
                glass_subtle_bg: rgba(255, 255, 255, 0.55),
                glass_bg: rgba(255, 255, 255, 0.65),
                glass_heavy_bg: rgba(255, 255, 255, 0.8),
                glass_highlight: rgba(255, 255, 255, 0.95),
                glass_hairline: rgba(255, 255, 255, 0.35),
                glass_shadow: rgba(0, 0, 0, 0.1),
            },
            ResolvedTheme::Dark => Self {
                theme,
                canvas: rgb(0x000000),
                ink: rgb(0xf5f5f7),
                ink_muted: rgb(0x98989d),
                ink_subtle: rgb(0x6e6e73),
                timer: rgb(0x0a84ff),
                keyboard: rgb(0x30d158),
                click: rgb(0xff9f0a),
                polling: rgb(0xbf5af2),
                refresh: rgb(0xff375f),
                danger: rgb(0xff453a),
                glass_subtle_bg: rgba(44, 44, 46, 0.5),
                glass_bg: rgba(30, 30, 32, 0.62),
                glass_heavy_bg: rgba(22, 22, 24, 0.78),
                glass_highlight: rgba(255, 255, 255, 0.16),
                glass_hairline: rgba(255, 255, 255, 0.08),
                glass_shadow: rgba(0, 0, 0, 0.55),
            },
        }
    }

    pub fn accent(&self, accent: ToolAccent) -> Color32 {
        match accent {
            ToolAccent::Timer => self.timer,
            ToolAccent::Keyboard => self.keyboard,
            ToolAccent::Click => self.click,
            ToolAccent::Polling => self.polling,
            ToolAccent::Refresh => self.refresh,
        }
    }

    /// `--color-success` is the keyboard green.
    pub fn success(&self) -> Color32 {
        self.keyboard
    }

    /// `ink` at a CSS opacity.
    pub fn ink_a(&self, a: f32) -> Color32 {
        with_alpha(self.ink, a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::unreadable_literal)]
    fn alpha_helpers() {
        // `Color32` is premultiplied, so compare against the same colour built directly.
        let c = with_alpha(rgb(0x007aff), 0.1);
        assert_eq!(c, Color32::from_rgba_unmultiplied(0, 0x7a, 0xff, 26));
        assert_eq!(
            lerp_color(Color32::BLACK, Color32::WHITE, 0.5),
            Color32::from_gray(128)
        );
        assert_eq!(
            lerp_color(Color32::BLACK, Color32::WHITE, 2.0),
            Color32::WHITE
        );
    }
}
