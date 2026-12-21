//! The renderer's visual effects, split out of `oag-render` on 2026-10-05.
//!
//! Everything here draws something the simulation caused but never reads back:
//! it is render-only, like the rest of the renderer, and no gameplay crate may
//! depend on it (`just check-deps`). It sits above `oag-gpu` and `oag-mesh`,
//! whose vertex type every effect emits, and below `oag-render`, which owns the
//! scene's draw loop and the cameras and calls into these.
//!
//! Each effect keeps the shape the exhaust set: a wgpu-free half that is the
//! recovered state machine and is testable on a CPU, and a pipeline half.
//!
//! - [`psys`] plays any authored `.pob` particle effect; [`sparks`] is the
//!   collision-spark adapter over it.
//! - [`exhaust`] is the engine flare and trail.
//! - [`mist`], [`cloud`] and [`ranrot`] are the weather: the mist sheet, the
//!   cloud field and the generator the field reseeds with.
//! - [`beam`] is the Leach beam, [`flash`] the screen flash,
//!   [`cockpit_hit`] the static a weapon hit throws over the cockpit view and
//!   [`weapon_quads`] the Cannon's hand-built quads.
//! - [`lens_flare`] is Pure's sun flare, [`sun_flare`] the 2048-lineage one.
//! - [`mod_shader`] draws a mod's own WGSL fragment on the surfaces a mod can name.
//! - [`hull_overlay`] and [`absorb_shell`] are the weapon-absorb effect drawn
//!   over a hull.

pub mod absorb_shell;
pub mod beam;
pub mod cloud;
pub mod cockpit_hit;
pub mod exhaust;
pub mod fat_line;
pub mod flash;
pub mod hull_overlay;
pub mod leach_strip;
pub mod lens_flare;
pub mod magstrip;
pub mod mist;
pub mod mod_shader;
pub mod pipeline;
pub mod psys;
pub mod ranrot;
pub mod rocket_smoke;
pub mod sparks;
pub mod sun_flare;
pub mod weapon_quads;
