//! A title's particle shader programs, where they differ from a plain `texel * colour` product.

use crate::effects::Origin;

/// What a title's particle programs do to the particle's colour.
///
/// 2048's draw is `texel^2 * min(colour * kColourScale, 1)`: the vertex program scales and its
/// output clamps, and the fragment program decodes the texel alone to the linear scene, the
/// particle's colour being linear already
/// (`docs/ghidra/functions/vita-2048-eu-v104/particle-colour.md`, "The program on a running
/// draw").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleProgram {
    /// `kColourScale` on the colour of an emitter of colour mode 3 (`+0xbc`); every other batch,
    /// a sprite template's included, takes `1.0`.
    pub mode3_gain: f32,
    /// How the law was established.
    pub origin: Origin,
}
