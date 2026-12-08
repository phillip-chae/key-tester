//! Fonts and CSS-like text styles.
//!
//! Text is laid out with the metrics the original's Tailwind classes produced: each
//! [`TextSpec`] carries a font size *and* a CSS line height, and egui centres glyphs in
//! the line box the same way CSS does (half-leading above and below).

use std::sync::{Arc, OnceLock};

use egui::text::{LayoutJob, TextWrapping};
use egui::{Align, Color32, FontData, FontDefinitions, FontFamily, FontId, Galley, TextFormat, Ui};

const INTER_400: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.subset.ttf");
const INTER_500: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.subset.ttf");
const INTER_600: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.subset.ttf");
const INTER_700: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.subset.ttf");
const INTER_700_TNUM: &[u8] = include_bytes!("../assets/fonts/InterTabularDigits-Bold.subset.ttf");
const LUCIDE: &[u8] = include_bytes!("../assets/fonts/lucide.subset.ttf");

/// Font weights used by the design.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
    /// Bold with tabular (fixed-width) digits — Tailwind's `font-bold tabular-nums`.
    BoldTabular,
}

const FAMILY_NAMES: [&str; 6] = [
    "inter-400",
    "inter-500",
    "inter-600",
    "inter-700",
    "inter-700-tnum",
    "lucide",
];

fn families() -> &'static [FontFamily; 6] {
    static FAMILIES: OnceLock<[FontFamily; 6]> = OnceLock::new();
    FAMILIES.get_or_init(|| FAMILY_NAMES.map(|name| FontFamily::Name(name.into())))
}

impl Weight {
    pub fn family(self) -> FontFamily {
        let index = match self {
            Weight::Regular => 0,
            Weight::Medium => 1,
            Weight::Semibold => 2,
            Weight::Bold => 3,
            Weight::BoldTabular => 4,
        };
        families()[index].clone()
    }
}

/// The icon font family.
pub fn icon_family() -> FontFamily {
    families()[5].clone()
}

/// Installs Inter and the icon font. Only the bundled fonts are used, so text looks the
/// same on every platform (the original fetched Inter from Google Fonts at runtime and
/// fell back to system fonts when offline).
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::empty();
    let faces: [(&str, &'static [u8]); 6] = [
        ("Inter-Regular", INTER_400),
        ("Inter-Medium", INTER_500),
        ("Inter-SemiBold", INTER_600),
        ("Inter-Bold", INTER_700),
        ("Inter-Bold-TabularDigits", INTER_700_TNUM),
        ("Lucide", LUCIDE),
    ];
    for (name, bytes) in faces {
        defs.font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    let chains: [(&str, &[&str]); 6] = [
        ("inter-400", &["Inter-Regular"]),
        ("inter-500", &["Inter-Medium", "Inter-Regular"]),
        ("inter-600", &["Inter-SemiBold", "Inter-Regular"]),
        ("inter-700", &["Inter-Bold", "Inter-Regular"]),
        (
            "inter-700-tnum",
            &["Inter-Bold-TabularDigits", "Inter-Bold", "Inter-Regular"],
        ),
        ("lucide", &["Lucide"]),
    ];
    for (family, chain) in chains {
        defs.families.insert(
            FontFamily::Name(family.into()),
            chain.iter().map(|s| (*s).to_owned()).collect(),
        );
    }
    // egui's own widgets ask for these two families.
    defs.families
        .insert(FontFamily::Proportional, vec!["Inter-Regular".to_owned()]);
    defs.families
        .insert(FontFamily::Monospace, vec!["Inter-Regular".to_owned()]);
    ctx.set_fonts(defs);
}

/// A text style: size and CSS line height in points, weight, tracking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSpec {
    pub size: f32,
    pub line_height: f32,
    pub weight: Weight,
    /// Extra spacing between letters, in em (Tailwind `tracking-*`).
    pub tracking_em: f32,
}

impl TextSpec {
    /// Tailwind's size scale with its default line heights.
    pub const XS: TextSpec = TextSpec::new(12.0, 16.0);
    pub const SM: TextSpec = TextSpec::new(14.0, 20.0);
    pub const LG: TextSpec = TextSpec::new(18.0, 28.0);
    pub const XL: TextSpec = TextSpec::new(20.0, 28.0);
    pub const XXL: TextSpec = TextSpec::new(24.0, 32.0);
    pub const XL5: TextSpec = TextSpec::new(48.0, 48.0);
    pub const XL6: TextSpec = TextSpec::new(60.0, 60.0);
    pub const XL7: TextSpec = TextSpec::new(72.0, 72.0);

    pub const fn new(size: f32, line_height: f32) -> Self {
        Self {
            size,
            line_height,
            weight: Weight::Regular,
            tracking_em: 0.0,
        }
    }

    /// An arbitrary size (`text-[13px]`), which in CSS inherits the parent's
    /// unitless line-height ratio.
    pub fn px(size: f32, inherited_ratio: f32) -> Self {
        Self::new(size, size * inherited_ratio)
    }

    #[must_use]
    pub const fn weight(mut self, weight: Weight) -> Self {
        self.weight = weight;
        self
    }

    #[must_use]
    pub const fn medium(self) -> Self {
        self.weight(Weight::Medium)
    }

    #[must_use]
    pub const fn semibold(self) -> Self {
        self.weight(Weight::Semibold)
    }

    #[must_use]
    pub const fn bold(self) -> Self {
        self.weight(Weight::Bold)
    }

    /// `font-bold tabular-nums`.
    #[must_use]
    pub const fn bold_tabular(self) -> Self {
        self.weight(Weight::BoldTabular)
    }

    /// `tracking-tight` (-0.025em).
    #[must_use]
    pub const fn tight(mut self) -> Self {
        self.tracking_em = -0.025;
        self
    }

    /// `tracking-wide` (0.025em).
    #[must_use]
    pub const fn wide(mut self) -> Self {
        self.tracking_em = 0.025;
        self
    }

    pub fn font_id(&self) -> FontId {
        FontId::new(self.size, self.weight.family())
    }

    fn format(&self, color: Color32) -> TextFormat {
        TextFormat {
            font_id: self.font_id(),
            extra_letter_spacing: self.tracking_em * self.size,
            line_height: Some(self.line_height),
            color,
            ..TextFormat::default()
        }
    }
}

/// CSS's default unitless line height on `<html>` (Tailwind preflight).
pub const BODY_LINE_HEIGHT: f32 = 1.5;
/// The unitless ratio `text-sm` sets, inherited by arbitrary sizes inside it.
pub const SM_RATIO: f32 = 20.0 / 14.0;

/// A layout job for `text`, wrapped at `max_width` if given, lines aligned by `align`.
///
/// With centred or right alignment egui positions lines relative to the galley's
/// origin, so callers paint at `pos - galley.rect.min` to put the box at `pos`.
pub fn job(
    text: impl Into<String>,
    spec: TextSpec,
    color: Color32,
    max_width: Option<f32>,
    align: Align,
) -> LayoutJob {
    let mut job = LayoutJob::single_section(text.into(), spec.format(color));
    if let Some(max_width) = max_width {
        job.wrap = TextWrapping {
            max_width,
            ..TextWrapping::default()
        };
    }
    job.halign = align;
    job
}

/// Lays out a single line (no wrapping).
pub fn galley(ui: &Ui, text: impl Into<String>, spec: TextSpec, color: Color32) -> Arc<Galley> {
    ui.painter()
        .layout_job(job(text, spec, color, None, Align::LEFT))
}

/// Lays out text wrapped at `max_width`, each line aligned by `align`.
pub fn wrapped_galley(
    ui: &Ui,
    text: impl Into<String>,
    spec: TextSpec,
    color: Color32,
    max_width: f32,
    align: Align,
) -> Arc<Galley> {
    ui.painter()
        .layout_job(job(text, spec, color, Some(max_width), align))
}

/// Width of a single line of text.
pub fn text_width(ui: &Ui, text: impl Into<String>, spec: TextSpec) -> f32 {
    galley(ui, text, spec, Color32::PLACEHOLDER).size().x
}
