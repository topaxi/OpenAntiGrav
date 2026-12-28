//! The camera-facing quad every billboard particle is drawn as.

use oag_core::math::Vec3;

use super::{EmitterSpec, Particle, Quad};

/// The four corners of one camera-facing quad.
#[inline]
pub(super) fn quad(
    centre: Vec3,
    right: Vec3,
    up: Vec3,
    cap: f32,
    colour: [f32; 3],
    alpha: f32,
) -> Quad {
    let corner = |sx: f32, sy: f32| centre + right * sx + up * sy;
    Quad {
        at: [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(-1.0, 1.0),
            corner(1.0, 1.0),
        ],
        uv: [[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]],
        colour: [colour[0], colour[1], colour[2], alpha],
        normal: [0.0, 0.0, 1.0],
        // The `lit` slot is repurposed by this pipeline: particles are
        // emissive (never lit by the mesh rig), so it carries the cap
        // fraction the fragment profile needs - see `sparks.wgsl`.
        lit: cap,
        shift: [Vec3::ZERO; 4],
    }
}

/// One particle's camera-facing quad, rolled if its emitter rolls and mapped
/// onto its sprite's cell of the sheet if it has one - what a billboard
/// emitter draws, shared by every blend class.
///
/// It holds no tick move yet ([`Quad::shift`]).
///
/// `cap = 0.5` collapses the shader's cap/cross profile to the plain radial
/// falloff a round sprite wants.
#[allow(clippy::too_many_arguments)]
#[inline]
pub(super) fn billboard(
    spec: &EmitterSpec,
    particle: &Particle,
    age: f32,
    half: f32,
    right: Vec3,
    up: Vec3,
    rgb: [f32; 3],
    alpha: f32,
) -> Quad {
    let mut quad = match &spec.rotation {
        Some(rotation) => rotation.quad(particle, age, half, right, up, rgb, alpha),
        None => quad(particle.position, right * half, up * half, 0.5, rgb, alpha),
    };
    if let Some(rect) = spec.sheet_rect {
        quad.map_to_cell(spec.atlas.cell(rect, particle.frame));
    }
    quad
}
