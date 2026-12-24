//! The particle quads' two blend states and the vertex cap a renderer sizes its buffer by.

use super::{MAX_INSTANCES, PARTICLE_SLOTS};
use oag_mesh::mesh::{Blend, BlendFactor};

/// The additive blend - the original's blend class 2, `BlendFunc(ADD,
/// SRC_ALPHA, FIX 0xffffff)`, used by the three bright emitters. The same
/// shape [`crate::exhaust::BLEND`] uses, and for the same reason: additive
/// keeps overlapping sparks reading as *brighter* rather than as one
/// occluding another.
pub const BLEND: Blend = Blend::ADDITIVE;

/// The over blend - the original's blend class 3, `BlendFunc(ADD, SRC_ALPHA,
/// ONE_MINUS_SRC_ALPHA)`, used by the smoke. This is what lets a *dark*
/// smoke colour darken the scene behind it; drawn additively it would be
/// nearly invisible, which is exactly how the missing smoke bug looked.
pub const BLEND_ALPHA_OVER: Blend =
    Blend::same(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha);

/// The maximum vertices the particle pipeline's buffer holds: one quad for every
/// particle a full [`super::Stage`] can hold.
///
/// Derived rather than picked. A buffer sized for one [`super::System`] would
/// silently drop whole effects off a busy grid - the truncation in
/// the pipeline's upload cuts at a vertex, so an over-long frame loses the
/// tail of the last quads and reads as an explosion that never happened.
pub const MAX_VERTICES: usize = MAX_INSTANCES * PARTICLE_SLOTS * 6;
