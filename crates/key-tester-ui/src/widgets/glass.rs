//! Frosted-glass surfaces (`.glass-subtle`, `.glass`, `.glass-heavy`).
//!
//! Each level is a translucent fill, a soft drop shadow, an inner hairline and a
//! light-catching top edge. The CSS also applied `backdrop-filter: blur()`; egui has
//! no backdrop sampling, and over this app's flat canvas the blur was invisible
//! except under overlays, so it is omitted (see the migration notes).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use egui::epaint::Mesh;
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

use crate::theme::Palette;

/// Glass elevation level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elevation {
    Subtle,
    Standard,
    Heavy,
}

impl Elevation {
    /// The level's default corner radius (`--radius-glass-*`).
    pub fn radius(self) -> f32 {
        match self {
            Elevation::Subtle => 16.0,
            Elevation::Standard => 24.0,
            Elevation::Heavy => 28.0,
        }
    }

    fn shadow(self, pal: &Palette) -> Shadow {
        let (dy, blur) = match self {
            Elevation::Subtle => (2.0, 12.0),
            Elevation::Standard => (8.0, 32.0),
            Elevation::Heavy => (24.0, 64.0),
        };
        Shadow {
            dy,
            blur,
            color: pal.glass_shadow,
        }
    }

    fn fill(self, pal: &Palette) -> Color32 {
        match self {
            Elevation::Subtle => pal.glass_subtle_bg,
            Elevation::Standard => pal.glass_bg,
            Elevation::Heavy => pal.glass_heavy_bg,
        }
    }
}

/// A CSS `box-shadow: 0 <dy> <blur> <color>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub dy: f32,
    pub blur: f32,
    pub color: Color32,
}

/// Paints a CSS outer drop shadow (`box-shadow: 0 <dy> <blur> <color>`).
///
/// Like CSS, the shadow is only drawn *outside* the element's rounded box, so it
/// never darkens a translucent element's own background. Its intensity is the
/// rounded box blurred by a Gaussian of σ = blur / 2, evaluated per vertex of a mesh
/// that rings the element (the integral is from Evan Wallace's "Fast Rounded
/// Rectangle Shadows"). The geometry depends only on size, radius and shadow, so it is
/// cached and translated into place.
pub fn paint_shadow(painter: &Painter, rect: Rect, radius: f32, shadow: Shadow) {
    if shadow.color.a() == 0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let geometry = shadow_geometry(
        rect.size(),
        radius.min(rect.width() / 2.0).min(rect.height() / 2.0),
        shadow,
    );
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(geometry.positions.len());
    for (offset, coverage) in geometry.positions.iter().zip(&geometry.coverage) {
        mesh.colored_vertex(rect.min + *offset, shadow.color.gamma_multiply(*coverage));
    }
    mesh.indices.clone_from(&geometry.indices);
    painter.add(mesh);
}

/// A shadow's mesh relative to the element's top-left corner, with the shadow's
/// coverage (0..=1) at each vertex.
#[derive(Debug)]
struct ShadowGeometry {
    positions: Vec<Vec2>,
    coverage: Vec<f32>,
    indices: Vec<u32>,
}

type ShadowKey = [u32; 5];

fn shadow_geometry(size: Vec2, radius: f32, shadow: Shadow) -> Arc<ShadowGeometry> {
    thread_local! {
        static CACHE: RefCell<HashMap<ShadowKey, Arc<ShadowGeometry>>> = RefCell::new(HashMap::new());
    }
    // Quantized to 1/64 pt: sub-pixel differences are invisible.
    let q = |v: f32| (v * 64.0).round().max(0.0) as u32;
    let key = [
        q(size.x),
        q(size.y),
        q(radius),
        q(shadow.dy.abs()) | (u32::from(shadow.dy < 0.0) << 31),
        q(shadow.blur),
    ];
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(geometry) = cache.get(&key) {
            return Arc::clone(geometry);
        }
        if cache.len() > 512 {
            // Animated sizes create one-off entries; start over rather than grow.
            cache.clear();
        }
        let geometry = Arc::new(build_shadow_geometry(size, radius, shadow.dy, shadow.blur));
        cache.insert(key, Arc::clone(&geometry));
        geometry
    })
}

/// Points around a rounded box (clockwise from the top-left corner) with their
/// outward normals: arcs at the corners, subdivided straight edges between them.
fn rounded_outline(size: Vec2, radius: f32, edge_step: f32) -> Vec<(Pos2, Vec2)> {
    const ARC_SEGMENTS: usize = 8;
    let r = radius;
    let corners = [
        (Pos2::new(r, r), std::f32::consts::PI),
        (Pos2::new(size.x - r, r), 1.5 * std::f32::consts::PI),
        (Pos2::new(size.x - r, size.y - r), 0.0),
        (Pos2::new(r, size.y - r), 0.5 * std::f32::consts::PI),
    ];
    let mut outline = Vec::new();
    for (i, &(center, start)) in corners.iter().enumerate() {
        for s in 0..=ARC_SEGMENTS {
            let angle = start + std::f32::consts::FRAC_PI_2 * s as f32 / ARC_SEGMENTS as f32;
            let normal = Vec2::new(angle.cos(), angle.sin());
            outline.push((center + normal * r, normal));
        }
        // The straight edge to the next corner.
        let (next_center, next_start) = corners[(i + 1) % corners.len()];
        let normal = Vec2::new(next_start.cos(), next_start.sin());
        let from = center + normal * r;
        let to = next_center + normal * r;
        let steps = ((to - from).length() / edge_step).ceil().clamp(1.0, 48.0) as usize;
        for s in 1..steps {
            outline.push((from + (to - from) * (s as f32 / steps as f32), normal));
        }
    }
    outline
}

fn build_shadow_geometry(size: Vec2, radius: f32, dy: f32, blur: f32) -> ShadowGeometry {
    const RINGS: usize = 12;
    let sigma = (blur / 2.0).max(0.5);
    let extent = dy.abs() + 3.0 * sigma + 1.0;
    let outline = rounded_outline(size, radius, (sigma * 0.75).max(2.0));
    let points = outline.len();
    let lower = Pos2::new(0.0, dy);
    let upper = Pos2::new(size.x, size.y + dy);

    let mut positions = Vec::with_capacity(points * (RINGS + 1));
    let mut coverage = Vec::with_capacity(points * (RINGS + 1));
    for ring in 0..=RINGS {
        // Denser near the edge, where the falloff is steepest.
        let t = extent * (ring as f32 / RINGS as f32).powf(1.6);
        for &(point, normal) in &outline {
            let p = point + normal * t;
            positions.push(p.to_vec2());
            coverage.push(if ring == RINGS {
                0.0
            } else {
                rounded_box_shadow(lower, upper, p, sigma, radius)
            });
        }
    }
    // Two triangles per quad between neighbouring points on neighbouring rings.
    let vertex = |ring: usize, point: usize| (ring * points + point % points) as u32;
    let mut indices = Vec::with_capacity(RINGS * points * 6);
    for ring in 0..RINGS {
        for point in 0..points {
            let (here, next) = (vertex(ring, point), vertex(ring, point + 1));
            let (out_here, out_next) = (vertex(ring + 1, point), vertex(ring + 1, point + 1));
            indices.extend_from_slice(&[here, next, out_here, next, out_next, out_here]);
        }
    }
    ShadowGeometry {
        positions,
        coverage,
        indices,
    }
}

/// An approximation of the error function (max error about 5e-4).
fn erf(x: f32) -> f32 {
    let s = x.signum();
    let a = x.abs();
    let t = 1.0 + (0.278_393 + (0.230_389 + 0.078_108 * (a * a)) * a) * a;
    let t2 = t * t;
    s - s / (t2 * t2)
}

fn gaussian(x: f32, sigma: f32) -> f32 {
    const INV_SQRT_TAU: f32 = 0.398_942_3;
    (-(x * x) / (2.0 * sigma * sigma)).exp() * INV_SQRT_TAU / sigma
}

/// The blurred box's coverage along one horizontal line.
fn rounded_box_shadow_x(x: f32, y: f32, sigma: f32, corner: f32, half: Vec2) -> f32 {
    let delta = (half.y - corner - y.abs()).min(0.0);
    let curved = half.x - corner + (corner * corner - delta * delta).max(0.0).sqrt();
    let k = std::f32::consts::FRAC_1_SQRT_2 / sigma;
    let low = 0.5 + 0.5 * erf((x - curved) * k);
    let high = 0.5 + 0.5 * erf((x + curved) * k);
    high - low
}

/// Coverage at `point` of the rounded box `lower..upper` blurred with σ = `sigma`.
fn rounded_box_shadow(lower: Pos2, upper: Pos2, point: Pos2, sigma: f32, corner: f32) -> f32 {
    const SAMPLES: usize = 16;
    let center = lower + (upper - lower) / 2.0;
    let half = (upper - lower) / 2.0;
    let p = point - center;
    let start = (-3.0 * sigma).clamp(p.y - half.y, p.y + half.y);
    let end = (3.0 * sigma).clamp(p.y - half.y, p.y + half.y);
    let step = (end - start) / SAMPLES as f32;
    let mut y = start + step * 0.5;
    let mut value = 0.0;
    for _ in 0..SAMPLES {
        value +=
            rounded_box_shadow_x(p.x, p.y - y, sigma, corner, half) * gaussian(y, sigma) * step;
        y += step;
    }
    value.clamp(0.0, 1.0)
}

/// Paints a glass surface. `fill` overrides the level's background (the original's
/// `bg-tool-*/10` utilities, which beat the component class).
pub fn paint_glass(
    painter: &Painter,
    rect: Rect,
    elevation: Elevation,
    radius: Option<f32>,
    fill: Option<Color32>,
    pal: &Palette,
) {
    let radius = radius
        .unwrap_or_else(|| elevation.radius())
        .min(rect.height() / 2.0);
    paint_shadow(painter, rect, radius, elevation.shadow(pal));
    let corner = CornerRadius::same(radius.round() as u8);
    painter.rect_filled(rect, corner, fill.unwrap_or_else(|| elevation.fill(pal)));
    if elevation != Elevation::Subtle {
        painter.rect_stroke(
            rect,
            corner,
            Stroke::new(1.0, pal.glass_hairline),
            StrokeKind::Inside,
        );
    }
    paint_top_highlight(painter, rect, radius, pal.glass_highlight);
}

/// The `inset 0 1px 1px <highlight>` sheen: a thin crescent along the top edge that
/// tapers to nothing where the corners turn vertical.
fn paint_top_highlight(painter: &Painter, rect: Rect, radius: f32, color: Color32) {
    const SEGMENTS: usize = 12;
    if color.a() == 0 || rect.width() < 2.0 * radius {
        return;
    }
    let mut outline: Vec<(Pos2, Vec2)> = Vec::with_capacity(2 * SEGMENTS + 2);
    let left_center = Pos2::new(rect.left() + radius, rect.top() + radius);
    let right_center = Pos2::new(rect.right() - radius, rect.top() + radius);
    for i in 0..=SEGMENTS {
        // From pointing left (180°) up to pointing up (90°).
        let angle = std::f32::consts::PI * (1.0 - 0.5 * i as f32 / SEGMENTS as f32);
        let n = Vec2::new(angle.cos(), -angle.sin());
        outline.push((left_center + n * radius, n));
    }
    for i in 0..=SEGMENTS {
        let angle = std::f32::consts::FRAC_PI_2 * (1.0 - i as f32 / SEGMENTS as f32);
        let n = Vec2::new(angle.cos(), -angle.sin());
        outline.push((right_center + n * radius, n));
    }
    let mut mesh = Mesh::default();
    let faded = color.gamma_multiply(0.25);
    for (p, n) in &outline {
        let thickness = (-n.y).max(0.0) * 1.2;
        let outer = color.gamma_multiply((-n.y).max(0.0));
        let inner = faded.gamma_multiply((-n.y).max(0.0));
        mesh.colored_vertex(*p - *n * 0.2, outer);
        mesh.colored_vertex(*p - *n * (0.2 + thickness), inner);
    }
    for i in 0..outline.len() as u32 - 1 {
        let a = 2 * i;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_matches_a_gaussian_blur() {
        // Far inside a large box the blurred box is fully covered; on a straight edge
        // it is half covered; 3σ outside it has faded away.
        let lower = Pos2::new(0.0, 0.0);
        let upper = Pos2::new(400.0, 400.0);
        let sigma = 8.0;
        let inside = rounded_box_shadow(lower, upper, Pos2::new(200.0, 200.0), sigma, 16.0);
        let edge = rounded_box_shadow(lower, upper, Pos2::new(200.0, 0.0), sigma, 16.0);
        let outside = rounded_box_shadow(lower, upper, Pos2::new(200.0, -3.0 * sigma), sigma, 16.0);
        assert!((inside - 1.0).abs() < 0.01, "{inside}");
        assert!((edge - 0.5).abs() < 0.01, "{edge}");
        assert!(outside < 0.01, "{outside}");
        // One σ out: 1 - Φ(1) ≈ 0.159.
        let one_sigma = rounded_box_shadow(lower, upper, Pos2::new(200.0, -sigma), sigma, 16.0);
        assert!((one_sigma - 0.1587).abs() < 0.01, "{one_sigma}");
    }

    #[test]
    fn shadow_mesh_starts_at_the_element_edge() {
        let size = Vec2::new(200.0, 100.0);
        let geometry = build_shadow_geometry(size, 24.0, 8.0, 32.0);
        let rect = Rect::from_min_size(Pos2::ZERO, size);
        // Every vertex is on or outside the box: nothing is drawn under the element.
        let inside = geometry
            .positions
            .iter()
            .filter(|p| {
                rect.shrink(0.01).contains(Pos2::new(p.x, p.y))
                    && !in_rounded_corner_gap(**p, size, 24.0)
            })
            .count();
        assert_eq!(inside, 0);
        assert_eq!(geometry.positions.len(), geometry.coverage.len());
        assert!(
            geometry
                .indices
                .iter()
                .all(|&i| (i as usize) < geometry.positions.len())
        );
        // The shadow falls below: stronger under the bottom edge than over the top.
        let nearest = |y: f32| {
            let (index, _) = geometry
                .positions
                .iter()
                .enumerate()
                .filter(|(_, p)| (p.y - y).abs() < 0.01)
                .min_by(|(_, a), (_, b)| (a.x - 100.0).abs().total_cmp(&(b.x - 100.0).abs()))
                .expect("edge vertex");
            geometry.coverage[index]
        };
        let below = nearest(size.y);
        let above = nearest(0.0);
        assert!(below > above, "{below} {above}");
    }

    /// The bit of the bounding box cut off by a rounded corner.
    fn in_rounded_corner_gap(p: Vec2, size: Vec2, r: f32) -> bool {
        let cx = p.x.clamp(r, size.x - r);
        let cy = p.y.clamp(r, size.y - r);
        (p.x - cx).powi(2) + (p.y - cy).powi(2) > r * r - 0.01
    }
}
