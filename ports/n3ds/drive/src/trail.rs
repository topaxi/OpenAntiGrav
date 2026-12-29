//! A craft's exhaust ribbon as a console draws it: every ring of `oag_fx`'s tube once, and one
//! list of indices that makes the engine's own triangles of them.
//!
//! A port draws a picture at a tick, where the ribbon has a ring for each of its samples, so the
//! list is the same for every craft and picture.

use oag_core::math::Vec3;
use oag_fx::exhaust::{LAYERS, Ribbon, TRAIL_FINS, TRAIL_SAMPLES};

/// The rings of a layer.
pub const RINGS: usize = TRAIL_SAMPLES;
/// The corners of a ring, whose last is its first at the texture's other end.
pub const AROUND: usize = TRAIL_FINS + 1;
/// The corners of a layer.
pub const LAYER_CORNERS: usize = RINGS * AROUND;
/// The indices of a layer.
pub const LAYER_INDICES: usize = (RINGS - 1) * TRAIL_FINS * 6;

/// No craft's nozzle is farther than this from the craft's place.
pub const NOZZLE_REACH: f32 = 8.0;

/// The triangles of every layer in the engine's order, over layers that follow each other.
pub static TRIANGLES: [u16; LAYERS * LAYER_INDICES] = {
    let mut indices = [0; LAYERS * LAYER_INDICES];
    let mut at = 0;
    while at < indices.len() {
        let (layer, inside) = (at / LAYER_INDICES, at % LAYER_INDICES);
        let (segment, corner) = (inside / (TRAIL_FINS * 6), inside % (TRAIL_FINS * 6));
        let a = (layer * LAYER_CORNERS + segment * AROUND + corner / 6) as u16;
        let b = a + AROUND as u16;
        indices[at] = [a, a + 1, b, a + 1, b + 1, b][corner % 6];
        at += 1;
    }
    indices
};

/// Hands the [`LAYER_CORNERS`] corners of `layer` to `corner`, each with its texture coordinate
/// and what `paint` made of its ring's colour. `false`, and none, for a ribbon that has not
/// [`RINGS`] rings.
///
/// The glow of a ring is left out: it is a mask for a bloom no port has.
#[inline]
pub fn corners<P: Copy>(
    ribbon: &Ribbon,
    layer: usize,
    mut paint: impl FnMut([f32; 3]) -> P,
    mut corner: impl FnMut(Vec3, [f32; 2], P),
) -> bool {
    let rings = ribbon.rings(layer);
    if rings.len() != RINGS {
        return false;
    }
    for ring in rings {
        let paint = paint(ring.colour);
        for (at, v) in ring.rim.into_iter().zip(ring.v) {
            corner(at, [ring.u, v], paint);
        }
    }
    true
}
