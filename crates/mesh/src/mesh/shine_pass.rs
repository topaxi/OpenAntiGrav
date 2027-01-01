//! The CPU half of the hull's extra pass: which batches the pass draws, and the
//! unlit-white model it draws them on. The pass itself - its blend state, its
//! per-frame environment-map coordinates - is `oag_render::shine`; this half is
//! pure mesh analysis, so the loader that builds a race's hulls (`oag-livery`)
//! reaches it without depending on the renderer.

use oag_core::math::Vec3;

use super::{Model, TextureSlots};
use crate::mesh::material::{Material, Surface};

/// The light-0 direction of the fixed environment-map basis - the `u` axis.
/// Named for the plume while it was the only known user; it is
/// `g_envmap_light_basis` column 0, which every model whose `+0x1a8` is set
/// reads, the hull included.
///
/// Recovered, not fitted: column 0 of `g_envmap_light_basis` (`0x08abf510`),
/// which `Vex_LoadModel` builds once at `0x08913078`-`0x08913248` as
/// `Rx(-1.0) * Ry(0.3)` from two read-only literals,
/// `g_envmap_light_basis_angle_x` (`0x08abf500`, `-1.0`) and
/// `g_envmap_light_basis_angle_y` (`0x08abf504`, `0.3`), both in radians.
/// Confidence **85** on the numeric vector - the `vmmul` operand order is
/// derived from PPSSPP's matrix-register semantics rather than measured - and
/// **95** on the two angles and the two rotation builds.
///
/// **The plume takes the load-time, fixed-basis path, not the runtime one.**
/// `Vex_LoadModel` and `Vex_UpdateLightLists_q` both write these lists and
/// `model+0x1a8` picks between them; `ExhaustFlare_Init` (`0x08905444`) sets
/// the boost model's parent link to the craft-class ancestor immediately
/// before loading it, so the ancestor walk matches on its first step and the
/// model takes the fixed basis. The runtime branch reads rows 0 and 1 of the
/// live view matrix and **is** a matcap; this one is not, which is why
/// `oag_render::texgen::environment_map` leaves these vectors in world space instead of
/// following the camera.
///
/// If the plume ever reads mirrored against a captured reference, the first
/// thing to try is the transposed `vmmul` reading, which is distinguishable
/// by eye: it gives `dir0.y == 0` exactly where this one gives
/// `dir1.x == 0` exactly.
///
/// See `docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`, "The two light
/// vectors are a fixed world-space pair, built once at load".
pub const ENV_BASIS_0: Vec3 = Vec3::new(0.955_336_5, -0.248_672_2, -0.159_670_4);

/// The light-1 direction - the `v` axis. Column 1 of the same basis; see [`ENV_BASIS_0`].
pub const ENV_BASIS_1: Vec3 = Vec3::new(0.0, 0.540_302_3, -0.841_471);

/// The extra pass's model for `hull`: only its [`Model::shine_draws`], on the
/// hull's own vertices and indices, unlit and white, through the second
/// texture each draw already names. `None` for a model that authors no such
/// batch; Pulse's hulls and Pure's medal cups author one.
///
/// The texture coordinates are the authored ones until `oag_render::shine::write` replaces them
/// each frame, because they depend on the ship's rotation.
#[must_use]
pub fn build(hull: &Model) -> Option<Model> {
    if hull.shine_draws.is_empty() {
        return None;
    }
    let mut model = hull.clone();
    model.label = format!("{} (shine pass)", hull.label);
    model.draws = std::mem::take(&mut model.shine_draws);
    let lightmaps = std::mem::take(&mut model.lightmaps);
    plain(&mut model);
    mask(&mut model, lightmaps);
    crate::mesh::assign_lod_codes(
        &model.textures,
        &model.indices,
        &mut model.vertices,
        &model.draws,
    );
    Some(model)
}

/// A texture slot for an extra-pass draw its ordinary pass weights by its own
/// texture's alpha ([`oag_vex::vex::Batch::weights_extra_pass_by_alpha`]): a
/// copy of the `second` (environment) texture's slot whose `lightmaps` entry is
/// the batch's `base` texture, so [`build`] can bind the base as the draw's
/// second picture. One slot per pair, reused by every batch that shares it.
pub fn masked_slot(
    textures: &mut TextureSlots,
    lightmaps: &mut TextureSlots,
    second: usize,
    base: usize,
) -> usize {
    let same = |a: &Option<std::sync::Arc<super::ModelTexture>>,
                b: &Option<std::sync::Arc<super::ModelTexture>>| match (a, b) {
        (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
        _ => false,
    };
    let (env, mask) = (textures[second].clone(), textures[base].clone());
    if let Some(slot) = (0..lightmaps.len())
        .find(|&slot| same(&textures[slot], &env) && same(&lightmaps[slot], &mask))
    {
        return slot;
    }
    textures.push(env);
    lightmaps.resize(textures.len(), None);
    lightmaps[textures.len() - 1] = mask;
    textures.len() - 1
}

/// Whether `draw` of a [`build`] result is weighted by its batch texture's alpha.
#[must_use]
pub fn is_masked(model: &Model, draw: &super::DrawCall) -> bool {
    draw.texture
        .and_then(|slot| model.lightmaps.get(slot))
        .is_some_and(Option::is_some)
}

/// Hands the draws [`masked_slot`] paired with a base texture their weight: the
/// base bound as the second picture, each such draw's vertices carrying their
/// authored coordinate in `lightmap_texcoord` (the environment map overwrites
/// `texcoord` every frame) and the glow-table entry whose
/// `Program::ShineMask` mode `shade.wesl` multiplies the picture by
/// that texture's alpha under.
pub fn mask(model: &mut Model, lightmaps: TextureSlots) {
    let masked = |slot: Option<usize>| {
        slot.and_then(|s| lightmaps.get(s))
            .is_some_and(Option::is_some)
    };
    if !model.draws.iter().any(|d| masked(d.texture)) {
        return;
    }
    model.materials = vec![Material::of(Surface::ShineMask)];
    let packed = super::slots::DEFAULT | (1 << super::slots::MATERIAL_SHIFT);
    for draw in model.draws.iter().filter(|d| masked(d.texture)) {
        for &index in &model.indices[draw.range.start as usize..draw.range.end as usize] {
            let vertex = &mut model.vertices[index as usize];
            vertex.lightmap_texcoord = vertex.texcoord;
            vertex.slots = packed;
        }
    }
    model.lightmaps = lightmaps;
}

/// Drops the weights from a circuit model whose extra pass is to draw unweighted:
/// [`oag_render::shine::build_track`] reads them off [`Model::lightmaps`], and a
/// weighted draw's slot then reads as the plain environment texture it copies.
pub fn unweight(model: &mut Model) {
    model.lightmaps.clear();
}

/// Turns `model` into the extra pass's: unlit white vertices, no animation,
/// glow or flame, and only its [`Model::draws`] left to draw.
pub fn plain(model: &mut Model) {
    for vertex in &mut model.vertices {
        // A vertex that authors a colour keeps it: the pass is lit by nothing
        // and the texture is modulated by what the vertex carries, as the
        // original's is. One that authors none (a hull's) is white.
        if vertex.lit != 0.0 {
            vertex.colour = [1.0; 4];
        }
        vertex.lit = 0.0;
        vertex.anim = 0;
        vertex.glow = 0.0;
    }
    model.alpha_tested_draws.clear();
    model.transparent_draws.clear();
    model.lightmaps.clear();
    model.material_slots.clear();
    model.material_specular_exponent.clear();
    for look in &mut model.looks {
        look.glow = crate::mesh::material::Glow::NONE;
    }
    model.glow_from_program = false;
    model.material_flip_v.clear();
    model.material_quake.clear();
    model.material_variants.clear();
    model.material_anim.clear();
    model.anim_tracks.clear();
    model.materials.clear();
    model.vertex_colour_is_light = false;
    model.stamps_glow = false;
    model.flame = None;
}

#[cfg(test)]
mod tests;
