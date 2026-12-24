//! The absorb overlay's model. It lowers the hull's looks into the mesh shader's rows, so it
//! sits with the GPU half; the laws it draws by are [`oag_fx::hull_overlay`].

use oag_core::math::Vec3;
use oag_fx::hull_overlay::{REPEAT, stamps_mask};
use oag_mesh::mesh::{Model, ModelTexture};
use std::sync::Arc;

/// The overlay model for `hull`: the same vertices and triangles, textured
/// with `texture` through the projection, unlit and white so the per-frame
/// tint is the whole colour - on `ships` (see [`oag_fx::hull_overlay::overlaid_meshes`]), and
/// transparent black everywhere else.
///
/// `scale` is [`oag_fx::hull_overlay::projection_scale`] of the file `hull` was built from. The
/// texture coordinates carry no [`oag_fx::hull_overlay::scroll`]; the caller adds it per frame.
#[must_use]
pub fn build(
    hull: &Model,
    scale: f32,
    ships: &[std::ops::Range<u32>],
    texture: Arc<ModelTexture>,
) -> Model {
    let mut model = hull.clone();
    // The overlay keeps the hull's slot words and reads its glow, so the looks go in first.
    oag_mesh_render::mesh_render::encode::lower(&mut model);
    model.label = format!("{} (absorb overlay)", hull.label);
    for (index, vertex) in model.vertices.iter_mut().enumerate() {
        let input = Vec3::from_array(vertex.position) / scale;
        vertex.texcoord = [REPEAT * input.x, -REPEAT * input.z];
        let lit = ships.iter().any(|range| range.contains(&(index as u32)));
        // Alpha is the mask write: 1 replaces the mask under [`BLEND`], 0 keeps it.
        let stamps = lit && stamps_mask(vertex.glow);
        vertex.colour = match (lit, stamps) {
            (false, _) => [0.0; 4],
            (true, true) => [1.0; 4],
            (true, false) => [1.0, 1.0, 1.0, 0.0],
        };
        vertex.lit = 0.0;
        vertex.anim = 0;
    }
    for draw in model
        .draws
        .iter_mut()
        .chain(&mut model.alpha_tested_draws)
        .chain(&mut model.transparent_draws)
    {
        draw.texture = Some(0);
        draw.blend = None;
    }
    // One texture, and nothing else the hull's own materials carried.
    model.textures = vec![Some(texture)];
    model.lightmaps.clear();
    model.material_slots.clear();
    model.material_specular_exponent.clear();
    model.looks.clear();
    model.glow_from_program = false;
    model.material_variants.clear();
    model.material_anim.clear();
    model.anim_tracks.clear();
    model.materials.clear();
    model.vertex_colour_is_light = false;
    // The overlay's own stencil stamp is `BLEND`'s, not the hull's batches'.
    model.stamps_glow = false;
    model.flame = None;
    model
}
