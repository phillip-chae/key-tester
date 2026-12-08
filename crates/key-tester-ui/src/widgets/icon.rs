//! Lucide icons, drawn from the bundled icon font (same glyphs as `lucide-react`).

use egui::{Align2, Color32, FontId, Painter, Pos2};

use crate::text::icon_family;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Activity,
    CircleX,
    Hourglass,
    Keyboard,
    Monitor,
    Moon,
    MousePointerClick,
    PanelLeft,
    Play,
    RotateCcw,
    Settings2,
    Sun,
    Timer,
    Trash2,
    X,
    Zap,
}

impl Icon {
    /// Private-use code point of the glyph in `lucide.ttf` (lucide-static 1.27).
    pub const fn glyph(self) -> char {
        match self {
            Icon::Activity => '\u{e038}',
            Icon::CircleX => '\u{e084}',
            Icon::Hourglass => '\u{e296}',
            Icon::Keyboard => '\u{e284}',
            Icon::Monitor => '\u{e11d}',
            Icon::Moon => '\u{e11e}',
            Icon::MousePointerClick => '\u{e120}',
            Icon::PanelLeft => '\u{e12a}',
            Icon::Play => '\u{e13c}',
            Icon::RotateCcw => '\u{e148}',
            Icon::Settings2 => '\u{e245}',
            Icon::Sun => '\u{e178}',
            Icon::Timer => '\u{e1e0}',
            Icon::Trash2 => '\u{e18e}',
            Icon::X => '\u{e1b2}',
            Icon::Zap => '\u{e1b4}',
        }
    }
}

/// Paints an icon `size` points square, centred on `center`. Each glyph fills exactly
/// one em (the 24-unit viewBox), so the font size is the icon size.
pub fn paint_icon(painter: &Painter, center: Pos2, icon: Icon, size: f32, color: Color32) {
    painter.text(
        center,
        Align2::CENTER_CENTER,
        icon.glyph(),
        FontId::new(size, icon_family()),
        color,
    );
}
