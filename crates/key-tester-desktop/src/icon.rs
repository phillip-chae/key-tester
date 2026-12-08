//! The app icon, drawn from the original favicon (`crates/key-tester-web/static/favicon.svg`): a blue rounded square
//! holding four key caps. Rasterized here (4×4 supersampling) so no image decoder is
//! needed at run time.

/// `<rect>`s of the favicon in its 64×64 view box: x, y, size, radius, RGB, opacity.
const SHAPES: [(f32, f32, f32, f32, [u8; 3], f32); 5] = [
    (4.0, 4.0, 56.0, 16.0, [0x0a, 0x84, 0xff], 1.0),
    (16.0, 16.0, 14.0, 4.0, [0xff, 0xff, 0xff], 0.95),
    (34.0, 16.0, 14.0, 4.0, [0xff, 0xff, 0xff], 0.6),
    (16.0, 34.0, 14.0, 4.0, [0xff, 0xff, 0xff], 0.6),
    (34.0, 34.0, 14.0, 4.0, [0xff, 0xff, 0xff], 0.95),
];
const VIEW_BOX: f32 = 64.0;
const SAMPLES: u32 = 4;

fn inside(x: f32, y: f32, (left, top, size, radius): (f32, f32, f32, f32)) -> bool {
    if x < left || y < top || x > left + size || y > top + size {
        return false;
    }
    let cx = x.clamp(left + radius, left + size - radius);
    let cy = y.clamp(top + radius, top + size - radius);
    (x - cx).powi(2) + (y - cy).powi(2) <= radius * radius
}

/// The icon as straight-alpha RGBA, `size × size` pixels.
pub fn rgba(size: u32) -> Vec<u8> {
    let scale = VIEW_BOX / size as f32;
    let step = 1.0 / SAMPLES as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            // Premultiplied accumulation, composited back to front ("source over").
            let mut color = [0.0_f32; 3];
            let mut alpha = 0.0_f32;
            for &(left, top, side, radius, rgb, opacity) in &SHAPES {
                let mut hits = 0;
                for sy in 0..SAMPLES {
                    for sx in 0..SAMPLES {
                        let x = (px as f32 + (sx as f32 + 0.5) * step) * scale;
                        let y = (py as f32 + (sy as f32 + 0.5) * step) * scale;
                        if inside(x, y, (left, top, side, radius)) {
                            hits += 1;
                        }
                    }
                }
                let a = opacity * hits as f32 / (SAMPLES * SAMPLES) as f32;
                for (channel, value) in color.iter_mut().zip(rgb) {
                    *channel = f32::from(value) / 255.0 * a + *channel * (1.0 - a);
                }
                alpha = a + alpha * (1.0 - a);
            }
            for channel in color {
                let straight = if alpha > 0.0 { channel / alpha } else { 0.0 };
                out.push((straight * 255.0).round().clamp(0.0, 255.0) as u8);
            }
            out.push((alpha * 255.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    out
}

/// The window icon (title bar and task bar on Windows and Linux; macOS uses the bundle icon).
pub fn window_icon() -> Option<winit::window::Icon> {
    const SIZE: u32 = 64;
    match winit::window::Icon::from_rgba(rgba(SIZE), SIZE, SIZE) {
        Ok(icon) => Some(icon),
        Err(err) => {
            log::warn!("could not create the window icon: {err}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(image: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * size + x) * 4) as usize;
        [image[i], image[i + 1], image[i + 2], image[i + 3]]
    }

    #[test]
    fn draws_the_favicon() {
        let image = rgba(64);
        assert_eq!(image.len(), 64 * 64 * 4);
        // Outside the rounded square: transparent.
        assert_eq!(pixel(&image, 64, 1, 1)[3], 0);
        assert_eq!(pixel(&image, 64, 5, 5)[3], 0, "rounded corner");
        // The blue square.
        assert_eq!(pixel(&image, 64, 32, 8), [0x0a, 0x84, 0xff, 255]);
        // A bright key cap (white at 95% over blue) and a dim one (60%).
        let bright = pixel(&image, 64, 22, 22);
        let dim = pixel(&image, 64, 40, 22);
        assert_eq!(bright[3], 255);
        assert!(bright[0] > dim[0] && dim[0] > 0x0a, "{bright:?} {dim:?}");
    }
}
