//! A submesh's light-selection bound and the vertex word that names it.

/// The box a draw's vertices fill, in world space (a static submesh; a node-bound one has none).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightBound {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

/// How a light is tested against a draw's bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlap {
    /// The light's sphere against the draw's box (2048).
    SphereAgainstBox,
    /// The light's axis-aligned box against the draw's bounding sphere (Omega).
    BoxAgainstSphere,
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

/// The bound index of a draw that takes no vertex light at all: the original never runs its
/// light selection for a node-bound or skinned shape, so no program is given a record
/// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-lights.md`, "Which draws take them").
/// Far past any table index, and `mesh.wesl` tests the word it packs to.
pub const UNLIT_BOUND: usize = (1 << 22) - 1;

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
