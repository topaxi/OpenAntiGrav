//! A Pure craft in a player's paint, drawn where Ship Select shows the disc's own drawings of it
//! (`docs/gameplay/player-skins.md`, "Pure's Ship Select").
//!
//! The disc's three pictures are white outlines the screen tints, drawn from the side, the top and
//! a three-quarter view. Each is replaced by the race hull in the player's paint, unshaded, seen
//! from the same side and fitted to the outline's extent.

use anyhow::{Context, Result};
use oag_core::math::{Mat4, Vec3, Vec4};
use oag_hud::sprite::DecodedImage;
use oag_mesh::mesh::Model;
use oag_mesh_render::capture::{On, capture_flat_on};

use super::Still;

/// Whether the disc's outline is drawn over the player's paint.
const OUTLINE_ON_TOP: bool = false;

/// The disc's pictures are this size.
const SIZE: (u32, u32) = (256, 128);

/// How many samples a side each pixel is drawn with.
const SAMPLES: u32 = 4;

/// The side a picture shows the craft from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    ThreeQuarter,
    Side,
    Top,
}

impl View {
    /// The view of a still, by its own name: `<team>3D.mip`, `<team>side.mip`, `<team>top.mip`.
    fn of(src: &str) -> Option<Self> {
        let stem = src
            .rsplit('\\')
            .next()?
            .rsplit_once('.')?
            .0
            .to_ascii_lowercase();
        if stem.ends_with("3d") {
            Some(Self::ThreeQuarter)
        } else if stem.ends_with("side") {
            Some(Self::Side)
        } else if stem.ends_with("top") {
            Some(Self::Top)
        } else {
            None
        }
    }

    /// The rotation that brings the hull to this view, and how strongly it recedes.
    fn pose(self) -> (Mat4, f32) {
        use std::f32::consts::FRAC_PI_2;
        let (yaw, pitch, recede) = match self {
            Self::ThreeQuarter => (-0.85, 0.42, 0.035),
            Self::Side => (-FRAC_PI_2, 0.0, 0.0),
            Self::Top => (-FRAC_PI_2, FRAC_PI_2, 0.0),
        };
        (
            Mat4::from_rotation_x(pitch) * Mat4::from_rotation_y(yaw),
            recede,
        )
    }
}

/// The extent of the drawn part of the disc's picture, `[x0, y0, x1, y1]`.
fn outline(picture: &[u8], width: u32) -> Option<[f32; 4]> {
    let mut found: Option<[f32; 4]> = None;
    for (at, texel) in picture.as_chunks::<4>().0.iter().enumerate() {
        if texel[3] < 96 {
            continue;
        }
        let (x, y) = ((at as u32 % width) as f32, (at as u32 / width) as f32);
        let [x0, y0, x1, y1] = found.unwrap_or([x, y, x, y]);
        found = Some([x0.min(x), y0.min(y), x1.max(x + 1.0), y1.max(y + 1.0)]);
    }
    found
}

/// The camera that draws `hull` from `view` so that it fills `into` of a [`SIZE`] picture.
fn camera(hull: &Model, view: View, into: [f32; 4]) -> Option<Mat4> {
    let (turn, recede) = view.pose();
    let centre = Vec3::from_array(hull.centre);
    let mut extent: Option<[f32; 4]> = None;
    for vertex in &hull.vertices {
        let at = turn.transform_point3(Vec3::from_array(vertex.position) - centre);
        let w = 1.0 - recede * at.z;
        let (u, v) = (at.x / w, at.y / w);
        let [u0, v0, u1, v1] = extent.unwrap_or([u, v, u, v]);
        extent = Some([u0.min(u), v0.min(v), u1.max(u), v1.max(v)]);
    }
    let [u0, v0, u1, v1] = extent.filter(|[u0, v0, u1, v1]| u1 > u0 && v1 > v0)?;
    let [x0, y0, x1, y1] = into;
    let (width, height) = (SIZE.0 as f32, SIZE.1 as f32);
    // Picture pixels from the projected plane, then clip space from picture pixels.
    let (sx, sy) = ((x1 - x0) / (u1 - u0), (y1 - y0) / (v1 - v0));
    let (a, b) = (2.0 * sx / width, 2.0 * (x0 - u0 * sx) / width - 1.0);
    let (c, d) = (2.0 * sy / height, 1.0 - 2.0 * (y1 + v0 * sy) / height);
    let project = Mat4::from_cols(
        Vec4::new(a, 0.0, 0.0, 0.0),
        Vec4::new(0.0, c, 0.0, 0.0),
        Vec4::new(-b * recede, -d * recede, -0.03, -recede),
        Vec4::new(b, d, 0.5, 1.0),
    );
    Some(project * turn)
}

/// The mean of each `SAMPLES` square of the two renders: a sample the hull covers reads the same
/// over black and over white.
fn resolve(on_black: &[u8], on_white: &[u8]) -> Vec<u8> {
    let (width, height) = SIZE;
    let mut out = vec![0; (width * height * 4) as usize];
    for (at, texel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (at as u32 % width, at as u32 / width);
        let mut sum = [0u32; 3];
        let mut covered = 0;
        for sy in 0..SAMPLES {
            for sx in 0..SAMPLES {
                let from = ((y * SAMPLES + sy) * width * SAMPLES + x * SAMPLES + sx) as usize * 4;
                if on_black[from..from + 3] != on_white[from..from + 3] {
                    continue;
                }
                covered += 1;
                for (channel, total) in sum.iter_mut().enumerate() {
                    *total += u32::from(on_black[from + channel]);
                }
            }
        }
        for (channel, total) in sum.iter().enumerate() {
            texel[channel] = total.checked_div(covered).unwrap_or(0) as u8;
        }
        texel[3] = (covered * 255 / (SAMPLES * SAMPLES)) as u8;
    }
    out
}

/// `over` laid on `under`, both straight alpha, `over` multiplied by `tint`.
fn lay_over(under: &mut [u8], over: &[u8], tint: [f32; 4]) {
    for (under, over) in under
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(over.as_chunks::<4>().0)
    {
        let top = f32::from(over[3]) / 255.0 * tint[3];
        let bottom = f32::from(under[3]) / 255.0 * (1.0 - top);
        let total = top + bottom;
        if total <= 0.0 {
            continue;
        }
        for channel in 0..3 {
            let mixed =
                f32::from(over[channel]) * tint[channel] * top + f32::from(under[channel]) * bottom;
            under[channel] = (mixed / total).round() as u8;
        }
        under[3] = (total * 255.0).round() as u8;
    }
}

/// `hull` in the three views of `stills`, each under the still's own name. `tint` is the colour
/// the screen draws its outlines in. A still whose view its name does not say is left out, and the
/// disc's stands.
///
/// # Errors
///
/// A still that will not decode or a render that fails.
pub fn paint(
    device: On<'_>,
    hull: &Model,
    stills: &[Still],
    tint: [f32; 4],
) -> Result<Vec<DecodedImage>> {
    let mut shots = Vec::new();
    let mut views = Vec::new();
    for (src, blob) in stills {
        let Some(view) = View::of(src) else {
            continue;
        };
        let disc =
            oag_texture::decode::decode_sniffed(blob).with_context(|| format!("decoding {src}"))?;
        let Some(into) = outline(&disc.rgba, disc.width) else {
            continue;
        };
        let camera = camera(hull, view, into).with_context(|| format!("{src}: a flat hull"))?;
        views.extend([(camera, [0.0; 3]), (camera, [1.0; 3])]);
        shots.push((src, disc));
    }
    let size = (SIZE.0 * SAMPLES, SIZE.1 * SAMPLES);
    let frames = capture_flat_on(device, hull, size, &views)?;
    let mut painted = Vec::new();
    for ((src, disc), pair) in shots.into_iter().zip(frames.as_chunks::<2>().0) {
        let mut rgba = resolve(&pair[0], &pair[1]);
        if OUTLINE_ON_TOP && (disc.width, disc.height) == SIZE {
            lay_over(&mut rgba, &disc.rgba, tint);
        }
        painted.push(DecodedImage {
            src: src.clone(),
            width: SIZE.0,
            height: SIZE.1,
            rgba,
            quad_extent: None,
            quad_centre: None,
            blend: None,
        });
    }
    Ok(painted)
}

#[cfg(test)]
mod tests;
