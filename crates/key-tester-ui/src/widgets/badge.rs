//! Small pill labels ("NEW", "ESTIMATE").

use egui::{Color32, CornerRadius, Pos2, Rect, Ui, Vec2};

use crate::text::{TextSpec, galley};
use crate::theme::{Palette, with_alpha};

/// `neutral`: muted text on a faint ink fill. `accent`: the given colour on a 10% tint
/// of itself (the original's `bg-current/10`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadgeTone {
    Neutral,
    Accent(Color32),
}

/// `rounded-full px-2.5 py-1 text-[11px] font-semibold uppercase tracking-wide`.
#[derive(Clone, Debug)]
pub struct Badge<'a> {
    pub text: &'a str,
    pub tone: BadgeTone,
}

const PAD_X: f32 = 10.0;
const PAD_Y: f32 = 4.0;

impl<'a> Badge<'a> {
    pub fn new(text: &'a str, tone: BadgeTone) -> Self {
        Self { text, tone }
    }

    fn spec(inherited_ratio: f32) -> TextSpec {
        TextSpec::px(11.0, inherited_ratio).semibold().wide()
    }

    /// Size of the badge. `inherited_ratio` is the unitless line height of the
    /// surrounding text (the badge's arbitrary font size inherits it, as in CSS).
    pub fn size(&self, ui: &Ui, inherited_ratio: f32) -> Vec2 {
        let g = galley(
            ui,
            self.text.to_uppercase(),
            Self::spec(inherited_ratio),
            Color32::PLACEHOLDER,
        );
        Vec2::new(g.size().x + 2.0 * PAD_X, g.size().y + 2.0 * PAD_Y)
    }

    /// Paints the badge with its top-left corner at `pos`; returns its rect.
    pub fn paint(&self, ui: &Ui, pos: Pos2, inherited_ratio: f32, pal: &Palette) -> Rect {
        let (fg, bg) = match self.tone {
            BadgeTone::Neutral => (pal.ink_muted, pal.ink_a(0.06)),
            BadgeTone::Accent(color) => (color, with_alpha(color, 0.1)),
        };
        let g = galley(
            ui,
            self.text.to_uppercase(),
            Self::spec(inherited_ratio),
            fg,
        );
        let rect = Rect::from_min_size(
            pos,
            Vec2::new(g.size().x + 2.0 * PAD_X, g.size().y + 2.0 * PAD_Y),
        );
        let radius = CornerRadius::same((rect.height() / 2.0).round() as u8);
        ui.painter().rect_filled(rect, radius, bg);
        ui.painter().galley(pos + Vec2::new(PAD_X, PAD_Y), g, fg);
        rect
    }
}
