//! The GPU half of the visual effects: one `Pipeline` per effect over what
//! [`oag_fx`] computes, and the shaders under `shaders/`.
//!
//! It sits above `oag-fx`, `oag-gpu` and `oag-mesh` and below `oag-render`, with
//! no normal dependency on a title package. No gameplay crate may depend on it.
//!
//! A pipeline is stated as plain data ([`pipeline::desc`]) and built by
//! `pipeline::lower`, the crate's only call that creates one.
//! [`mod_shader`] draws a mod's own WGSL fragment on the surfaces a mod can name.

pub mod beam;
pub mod cloud;
pub mod cockpit_hit;
pub mod exhaust;
pub mod falls;
pub mod flash;
pub mod hull_overlay;
pub mod lens_flare;
pub mod mist;
pub mod mod_shader;
pub mod pipeline;
pub mod psys;
pub mod sun_flare;
pub mod texture;
pub mod weapon_quads;
