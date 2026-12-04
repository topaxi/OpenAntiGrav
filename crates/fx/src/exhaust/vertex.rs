//! [`TrailVertex`]: what a ribbon uploads, and the PSP ribbon's constructor of one.

use oag_core::math::Vec3;
use oag_mesh::mesh::GpuVertex;

/// One vertex of either ribbon (the PSP/PS2 one and HD's tube).
///
/// The five fields the `exhaust trail` pipeline reads, [`GpuVertex`]'s first five at the
/// same offsets, so the shader is handed the same values and a ribbon uploads nothing it
/// does not fetch: the field of eight is rewritten every frame
/// (`docs/rendering/frame-thread-cpu.md`, "The ribbon's vertex").
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TrailVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Alpha is the glow mask on the PSP ribbon and the opacity on HD's tube.
    pub colour: [f32; 4],
    pub texcoord: [f32; 2],
    /// HD's tube carries its red mix here.
    pub lit: f32,
}

// The pipeline's attributes are the ones `GpuVertex` declares for these fields.
const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(TrailVertex, position) == offset_of!(GpuVertex, position));
    assert!(offset_of!(TrailVertex, normal) == offset_of!(GpuVertex, normal));
    assert!(offset_of!(TrailVertex, colour) == offset_of!(GpuVertex, colour));
    assert!(offset_of!(TrailVertex, texcoord) == offset_of!(GpuVertex, texcoord));
    assert!(offset_of!(TrailVertex, lit) == offset_of!(GpuVertex, lit));
    assert!(size_of::<TrailVertex>() == offset_of!(GpuVertex, anim));
};

/// One PSP ribbon vertex: the rgb already carries `authored colour x ramp x fade`,
/// and the alpha channel is inert under the ribbon's pure-additive blend
/// ([`super::TRAIL_BLEND`]).
pub(super) fn rib_vertex(p: Vec3, rgb: [f32; 3], u: f32, v: f32, glow: f32) -> TrailVertex {
    TrailVertex {
        position: p.to_array(),
        normal: [0.0, 0.0, 1.0],
        // Alpha is the **glow mask**, not an opacity: [`super::TRAIL_BLEND`]'s colour
        // factors are both One, so it never reaches the colour result - it is
        // stamped into the target's alpha for the bloom. See [`super::TRAIL_GLOW_GAIN`].
        colour: [rgb[0], rgb[1], rgb[2], glow],
        texcoord: [u, v],
        // Emissive, like the flare: no light rig.
        lit: 0.0,
    }
}
