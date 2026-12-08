//! Which of a frame's engine lights a draw's vertices take.
//!
//! 2048's road draws do not sum every light: the original's candidate list (the engine lights, in
//! the order the producers append them) is walked per draw and only the first
//! [`ORIGINAL_CAP`] whose sphere overlaps the draw's bound are kept
//! (`FUN_810373d4`, `FUN_81037524`; `docs/ghidra/functions/vita-2048-eu-v104/engine-light.md`,
//! "The per-draw selection measured in a scratch build", confidence 85). A long road piece sits
//! within range of the whole grid, so the cap drops the cars furthest down the list there.
//!
//! The bound is static (a submesh's vertex box, [`LightBound`]) and the lights move, so the choice
//! is made on the CPU each frame ([`table`]) and read by the vertex stage through a per-vertex
//! index ([`pack_quake`]): `mesh.wesl` looks the draw's mask up in [`TABLE_VEC4S`] words of
//! [`MASK_BITS`]-bit masks and `spu_light_sum` skips an unselected light.
//!
//! A mask covers the first [`MASK_BITS`] entries of the frame's light list; an entry past them, or
//! one the caller does not offer ([`table`]'s `eligible`), always passes. A mask of zero means "no
//! selection made" and passes everything, which equals the selection when nothing overlapped (a
//! light whose sphere misses the box is out of range of every vertex in it).

use super::spu_light::SpuLight;

/// How many candidates the original keeps per draw, on 2048 and on Omega.
pub const ORIGINAL_CAP: usize = 6;

/// How a light is tested against a draw's bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlap {
    /// The light's sphere against the draw's box (2048).
    SphereAgainstBox,
    /// The light's axis-aligned box against the draw's bounding sphere (Omega).
    BoxAgainstSphere,
}

/// How many leading lights of the frame's list a mask can name.
pub const MASK_BITS: usize = 8;

/// The table's size in `vec4<u32>`, as `bindings.wesl`'s `light_select_table` declares it.
pub const TABLE_VEC4S: usize = 1024;

/// The table's size in `u32`: four masks to a word.
pub const TABLE_WORDS: usize = TABLE_VEC4S * 4;

/// How many bounds the table can hold; a bound index past it reads as unmasked.
pub const MAX_BOUNDS: usize = TABLE_WORDS * 4;

/// The table's size in bytes.
pub const TABLE_BYTES: u64 = (TABLE_WORDS * 4) as u64;

/// The box a draw's vertices fill, in world space (a static submesh; a node-bound one has none).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightBound {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

impl LightBound {
    /// Whether the light at `centre` of range `range` reaches the box, under `overlap`.
    #[must_use]
    pub fn reached_by(&self, centre: [f32; 3], range: f32, overlap: Overlap) -> bool {
        match overlap {
            Overlap::SphereAgainstBox => {
                let mut d2 = 0.0f32;
                for a in 0..3 {
                    let c = centre[a].clamp(self.lo[a], self.hi[a]);
                    d2 += (centre[a] - c) * (centre[a] - c);
                }
                d2 <= range * range
            }
            Overlap::BoxAgainstSphere => {
                // The bounding sphere of the box, as `DrawCall::bounds` takes it.
                let mid: [f32; 3] = std::array::from_fn(|a| (self.lo[a] + self.hi[a]) * 0.5);
                let radius2: f32 = (0..3)
                    .map(|a| ((self.hi[a] - self.lo[a]) * 0.5).powi(2))
                    .sum();
                let mut d2 = 0.0f32;
                for a in 0..3 {
                    let c = mid[a].clamp(centre[a] - range, centre[a] + range);
                    d2 += (mid[a] - c) * (mid[a] - c);
                }
                d2 <= radius2
            }
        }
    }
}

/// [`crate::mesh::GpuVertex::quake`] of a vertex that is `lifted` by the Quake and whose draw's
/// bound is the `bound`th of its model's [`crate::mesh::Model::light_bounds`] (`None` for no bound).
///
/// The lift is bit 0 and the bound index plus one the rest, so a vertex with neither is `0.0` as
/// it is on every other title. Exact in an `f32` up to 2^24.
#[must_use]
pub fn pack_quake(lifted: bool, bound: Option<usize>) -> f32 {
    let index = bound.map_or(0, |b| b + 1);
    (index * 2 + usize::from(lifted)) as f32
}

/// The inverse of [`pack_quake`]: whether the Quake lifts the vertex, and its bound's index.
#[must_use]
pub fn unpack_quake(quake: f32) -> (bool, Option<usize>) {
    let word = quake.max(0.0).round() as usize;
    (word & 1 == 1, (word >> 1).checked_sub(1))
}

/// The per-bound masks for this frame, packed [`MASK_BITS`] bits to a mask and four masks to a
/// word, as the shader reads them.
///
/// `eligible` names the entries of `lights` the cap applies to, in the order the original's list
/// holds them: the first `cap` of those whose sphere reaches a bound are kept. Every other entry
/// among the first [`MASK_BITS`] is set in every mask, so it always passes. The mask of a bound
/// no eligible light reaches is zero unless such an entry sets a bit.
#[must_use]
pub fn table(
    bounds: &[LightBound],
    lights: &[SpuLight],
    eligible: &[usize],
    (cap, overlap): (usize, Overlap),
) -> Vec<u32> {
    let mut out = vec![0u32; TABLE_WORDS];
    let always: u32 = (0..lights.len().min(MASK_BITS))
        .filter(|i| !eligible.contains(i))
        .fold(0, |mask, i| mask | 1 << i);
    for (b, bound) in bounds.iter().take(MAX_BOUNDS).enumerate() {
        let mut mask = always;
        let mut kept = 0;
        for &i in eligible {
            let Some(light) = lights.get(i) else { continue };
            if kept == cap {
                break;
            }
            let range = light.colour[3];
            if i < MASK_BITS
                && range > 0.0
                && bound.reached_by(
                    [light.position[0], light.position[1], light.position[2]],
                    range,
                    overlap,
                )
            {
                mask |= 1 << i;
                kept += 1;
            }
        }
        out[b / 4] |= mask << ((b % 4) * 8);
    }
    out
}

#[cfg(test)]
mod tests;
