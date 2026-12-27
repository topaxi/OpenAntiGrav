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

/// Bytes of the block: the count, [`MAX_SPOTS`] lights and the cookie.
pub const SPOT_TABLE_BYTES: u64 =
    (16 + MAX_SPOTS * VEC4S_PER_LIGHT * 16 + COOKIE_SIZE * COOKIE_SIZE * 2) as u64;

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
        let base = 4 + k * VEC4S_PER_LIGHT * 4;
        for (i, v) in vecs.iter().flatten().enumerate() {
            out[base + i] = v.to_bits();
        }
    }
    let base = 4 + MAX_SPOTS * VEC4S_PER_LIGHT * 4;
    for (i, &[first, second]) in cookie.as_chunks::<2>().0.iter().enumerate() {
        out[base + i] = u32::from(linear(first)) | u32::from(linear(second)) << 16;
    }
    out
}
