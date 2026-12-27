//! The uniform block `shaders/spot_light.wesl` reads: a circuit's authored spot lights and their
//! cookie (`docs/rendering/hd-spot-lights.md`).

/// How many lights one block holds. A circuit past this many keeps the first ones.
pub const MAX_SPOTS: usize = 32;

/// The cookie's side, one of the levels the disc's own `.gtf` chain carries.
pub const COOKIE_SIZE: usize = 64;

const VEC4S_PER_LIGHT: usize = 7;

/// Byte offset of the word whose bit `i` says light `i` passes this view's frustum test; a light
/// with a clear bit lights nothing.
pub const VISIBILITY_OFFSET: u64 = 4;

/// Byte offset of the word a craft's hull reads its two lights from, packed as a chunk's list is
/// ([`oag_mesh::mesh::spot_bound`]), zero for none. The track's table leaves it zero.
pub const HULL_OFFSET: u64 = 8;

/// Byte offset of the four words that say which light has a shadow map this view: four bits a
/// light, the map's rank plus one, zero for a light nothing shadows ([`pack_maps`]).
pub const MAPS_OFFSET: u64 = 16;

/// Words ahead of the first light.
pub const HEADER_WORDS: usize = 8;

/// How many lights have a shadow map in one view, as the original's
/// (`docs/ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md`, "The maps").
pub const LAMP_MAPS: usize = 8;

/// The layer of the scene's depth array the lamp maps are squares of, after the `mapped` tier's
/// two (`shaders/spot_light.wesl` holds the same number).
pub const LAMP_LAYER: u32 = 2;

/// Where `rank`'s map sits in a layer `size` texels wide: `(x, side)`, every square on the top
/// row. At 2,048 texels the sides are the original's 1024, 512, 256, 128 and four of 32.
#[must_use]
pub const fn lamp_square(rank: usize, size: u32) -> (u32, u32) {
    if rank < 4 {
        let side = size >> (rank + 1);
        (size - 2 * side, side)
    } else {
        let side = size / 64;
        (size - (LAMP_MAPS - rank) as u32 * side, side)
    }
}

/// The words at [`MAPS_OFFSET`] for the lights in `ranked`, the light at index `k` holding the
/// map of rank `k`.
#[must_use]
pub fn pack_maps(ranked: &[u8]) -> [u32; 4] {
    let mut out = [0; 4];
    for (rank, &light) in ranked.iter().take(LAMP_MAPS).enumerate() {
        let light = usize::from(light);
        if let Some(word) = out.get_mut(light / 8) {
            *word |= (rank as u32 + 1) << (4 * (light % 8));
        }
    }
    out
}

/// Bytes of the block: the header, [`MAX_SPOTS`] lights and the cookie.
pub const SPOT_TABLE_BYTES: u64 =
    (HEADER_WORDS * 4 + MAX_SPOTS * VEC4S_PER_LIGHT * 16 + COOKIE_SIZE * COOKIE_SIZE * 2) as u64;

/// A cookie texel as the original samples it: its sampler decodes sRGB before filtering
/// (`docs/rendering/hd-spot-lights.md`, "The cookie is decoded"), kept in 16 bits so the
/// darks survive.
fn linear(texel: u8) -> u16 {
    let c = f32::from(texel) / 255.0;
    let l = if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    };
    (l * 65_535.0).round() as u16
}

/// One light as the block states it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpotEntry {
    pub position: [f32; 3],
    pub outer: f32,
    pub inverse_range: f32,
    /// As the circuit's program constant holds it, any `Lighting.Spotlight colour scale`
    /// already applied.
    pub colour: [f32; 3],
    /// `Lighting.Spotlight specular scale`.
    pub specular_scale: f32,
    /// World to cookie, row-vector convention.
    pub proj: [[f32; 4]; 4],
}

/// The block's words for `lights` and a [`COOKIE_SIZE`] square one-channel `cookie`.
///
/// # Panics
///
/// When `cookie` is not [`COOKIE_SIZE`] squared bytes.
#[must_use]
pub fn words(lights: &[SpotEntry], cookie: &[u8]) -> Vec<u32> {
    assert_eq!(cookie.len(), COOKIE_SIZE * COOKIE_SIZE, "the cookie's size");
    let mut out = vec![0u32; SPOT_TABLE_BYTES as usize / 4];
    let count = lights.len().min(MAX_SPOTS);
    out[0] = count as u32;
    // Every light in view until a race says otherwise (`VISIBILITY_OFFSET`).
    out[VISIBILITY_OFFSET as usize / 4] = u32::MAX;
    for (k, light) in lights.iter().take(count).enumerate() {
        let [x, y, z] = light.position;
        let [r, g, b] = light.colour;
        let mut vecs = [[0.0f32; 4]; VEC4S_PER_LIGHT];
        vecs[0] = [x, y, z, light.outer];
        vecs[1] = [r, g, b, light.specular_scale];
        vecs[2] = [light.inverse_range, 0.0, 0.0, 0.0];
        vecs[3..].copy_from_slice(&light.proj);
        let base = HEADER_WORDS + k * VEC4S_PER_LIGHT * 4;
        for (i, v) in vecs.iter().flatten().enumerate() {
            out[base + i] = v.to_bits();
        }
    }
    let base = HEADER_WORDS + MAX_SPOTS * VEC4S_PER_LIGHT * 4;
    for (i, &[first, second]) in cookie.as_chunks::<2>().0.iter().enumerate() {
        out[base + i] = u32::from(linear(first)) | u32::from(linear(second)) << 16;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_squares_are_the_originals_sides_and_overlap_nowhere() {
        let squares: Vec<_> = (0..LAMP_MAPS).map(|rank| lamp_square(rank, 2048)).collect();
        let sides: Vec<_> = squares.iter().map(|&(_, side)| side).collect();
        assert_eq!(sides, [1024, 512, 256, 128, 32, 32, 32, 32]);
        for pair in squares.windows(2) {
            assert_eq!(pair[0].0 + pair[0].1, pair[1].0, "{squares:?}");
        }
        assert_eq!(squares[7], (2016, 32));
    }

    #[test]
    fn a_light_reads_its_maps_rank_plus_one() {
        // Light 9 ranks first and light 1 second.
        assert_eq!(pack_maps(&[9, 1]), [2 << 4, 1 << 4, 0, 0]);
        assert_eq!(pack_maps(&[]), [0; 4]);
    }
}
