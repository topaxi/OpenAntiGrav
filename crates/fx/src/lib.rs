//! The visual effects as data: what each one is at a tick and the vertices, textures
//! and blends it draws with. No GPU type appears here; `oag-fx-render` draws it,
//! and a port draws it its own way (ADR-0133).
//!
//! Everything here shows something the simulation caused but never reads back,
//! so no gameplay crate may depend on it (`just check-deps`).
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
pub mod psys;
pub mod ranrot;
pub mod rocket_smoke;
pub mod shield;
pub mod sparks;
pub mod sun_flare;
pub mod weapon_quads;
