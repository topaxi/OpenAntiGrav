//! The Cannon's two hand-built textured quads: the bolt streak, drawn every
//! tick a round is alive, and the muzzle flash, drawn only for its first
//! [`geometry::FLASH_WINDOW_SECONDS`].
//!
//! **Not a particle effect.** `Cannon_DrawRound` builds these from two raw
//! GU display lists bound to `Cannon_bolt.mip`/`Cannon_muzzle_flash.mip`, no
//! `Data\Psys\*.POB` involved - see
//! `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, the
//! 2026-09-17 section, for the full read this module implements.
//!
//! [`geometry`] is the vertex maths and [`random`] the render-local roll the
//! flash needs; the pipeline is `oag_fx_render::weapon_quads`.

pub mod geometry;
pub mod random;
#[cfg(test)]
mod tests;

/// How many live rounds this pipeline's buffers are sized for.
///
/// Duplicated from `oag_weapons::projectile::MAX_PROJECTILES` rather than
/// imported, the same reason [`crate::exhaust::MAX_TRAILS`] is: this crate
/// must not depend on the simulation. A `const _: () = assert!(...)` on the
/// game crate's side is where the two are compared - see
/// `crates/raceplay/src/weapons/visuals.rs`.
pub const MAX_ROUNDS: usize = 128;

/// Vertices per round's bolt (two six-vertex quads) and per flash (one).
pub const BOLT_VERTICES_PER_ROUND: usize = 12;
pub const FLASH_VERTICES_PER_ROUND: usize = 6;

/// An RGBA8 image for one of the two textures, with its dimensions.
///
/// Re-exported from [`crate::exhaust`] rather than duplicated: both quads
/// take an `oag_texture`-decoded `.mip` the same way the exhaust flare does.
pub use crate::exhaust::FlareTexture;
