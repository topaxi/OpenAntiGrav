//! The launcher's vector icons as documents and sizes. The launcher draws them, and the crate's
//! `build.rs` draws them again for [`super::baked`], so this file stands alone.

/// Screen pixels per grid unit the route look is sized for on the desktop.
pub const PIXELS: f32 = 4.0;

/// The densities `build.rs` bakes the icons at: a console's one pixel a grid unit.
#[allow(dead_code)] // Read by `build.rs` and the test of its table.
pub const BAKED: [f32; 1] = [1.0];

/// The disc's raster size at [`PIXELS`], a good deal over its size on screen.
const DISC_PIXELS: u32 = 48;

pub const DISC_SVG: &str = include_str!("../../../../../assets/ui/launcher-disc.svg");

/// The raster sizes a primitive is kept at on a screen of [`PIXELS`] pixels a grid unit.
/// The sheet has no mip levels, so a draw takes the smallest that is not magnified there.
pub const SIZES: [u32; 5] = [16, 40, 96, 224, 512];
/// Texels of margin around a primitive, so a sample at its edge never reaches a neighbour.
pub const PAD: u32 = 2;
/// A ring's stroke, as a share of its radius.
const RING: f32 = 0.34;

/// A route primitive's raster size `size`, given at [`PIXELS`], for a screen of `pixels` a
/// grid unit.
pub fn sized(size: u32, pixels: f32) -> u32 {
    ((size as f32 * pixels / PIXELS).round() as u32).max(8)
}

/// The side the disc is drawn at for a screen of `pixels` a grid unit.
pub fn disc_side(pixels: f32) -> u32 {
    ((DISC_PIXELS as f32 * pixels / PIXELS).round() as u32).max(1)
}

/// The sheet key of the primitive `name` at `size`.
pub fn key(name: &str, size: u32) -> String {
    format!("route:{name}:{size}")
}

/// Every route primitive at every size: its sheet key, the side of its raster and its drawing.
pub fn primitives(pixels: f32) -> Vec<(String, u32, String)> {
    let mut out = Vec::new();
    for size in SIZES.map(|size| sized(size, pixels)) {
        let side = size + 2 * PAD;
        let (c, r) = (side as f32 / 2.0, size as f32 / 2.0);
        let ring = r * RING;
        let shapes = [
            ("disc", format!("<circle cx='{c}' cy='{c}' r='{r}'/>")),
            (
                "ring",
                format!(
                    "<circle cx='{c}' cy='{c}' r='{}' fill='none' stroke='#fff' stroke-width='{ring}'/>",
                    r - ring / 2.0
                ),
            ),
            ("slope", format!("<path d='M0 0H{side}L0 {side}Z'/>")),
        ];
        for (name, body) in shapes {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{side}' height='{side}' fill='#fff'>{body}</svg>"
            );
            out.push((key(name, size), side, svg));
        }
    }
    out
}
