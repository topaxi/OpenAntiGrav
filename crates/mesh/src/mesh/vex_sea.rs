//! Pure's open sea on a `.vex` circuit: the `sea` nodes, which the `mesh` class walk does not
//! reach, appended to the track model on a texture slot of their own and drawn by
//! `pure_sea.wesl` (`docs/rendering/water.md`, "Pure: the `sea` node"); `graphics.water =
//! enhanced` redraws them with `super::vex_water`.
//!
//! Appended after the track model's bounds are fixed: the camera's far plane and the shadow
//! fit are set from those, and a sea kilometres across would move both.

use crate::mesh::material::{Material, Surface};
use std::sync::Arc;

use oag_vex::vex::EmbeddedTexture;

use super::*;
use crate::mesh::rcs::lay;

/// `program[1]` of the sea's entry, the number `pure_sea.wesl` branches on. The other water
/// families are 1 to 10.
pub const SEA_KIND: f32 = 11.0;

/// The two surface layers' material colour (`docs/rendering/water.md`, "The four passes"), the
/// same value as `pure_sea.wesl`'s `SURFACE`.
pub(super) const SURFACE_COLOUR: [f32; 3] = [107.0 / 255.0, 216.0 / 255.0, 1.0];

/// The label of the sea's own texture slot.
const LABEL: &str = "sea.blob";

/// The glow mask value the sea leaves on every pixel it covers: the stencil reference of the
/// last pass.
const GLOW: f32 = 4.0 / 255.0;

/// One of the sea's pictures: the disc's own chain where every level was read.
fn picture(label: &str, texture: &EmbeddedTexture) -> Arc<ModelTexture> {
    let (width, height) = (u32::from(texture.width), u32::from(texture.height));
    let label = label.to_string();
    Arc::new(
        if texture.levels.len() + 1 == usize::from(texture.mip_count.max(1)) {
            ModelTexture::chain(label, width, height, texture.levels_rgba())
        } else {
            ModelTexture::rgba8(
                label,
                width,
                height,
                texture.to_rgba(),
                Some(u32::from(texture.mip_count).max(1)),
            )
        },
    )
}

/// Appends the open sea of `data` to `model`, the track model built from the same bytes. A
/// file with no `sea` node leaves the model alone; one whose sea will not decode says so and
/// draws none.
pub(super) fn append(model: &mut Model, label: &str, data: &[u8]) {
    let sea = match oag_vex::sea::read(data) {
        Ok(Some(sea)) => sea,
        Ok(None) => return,
        Err(why) => {
            log::warn!("{label}: the sea is not drawn ({why})");
            return;
        }
    };
    let part = match build_class(label, data, None, |c| c.sea, None) {
        Ok(part) => part,
        Err(why) => {
            log::warn!("{label}: the sea is not drawn ({why:#})");
            return;
        }
    };
    let entry = lay(
        &mut model.materials,
        &[Material::of(Surface::Water {
            tint: [sea.floor, 0.0, 0.0],
            reflection: 0.0,
            power: 0.0,
            kind: SEA_KIND,
        })],
    );
    let Some(entry) = entry.and_then(|at| u32::try_from(at + 1).ok()) else {
        log::warn!("{label}: the sea is not drawn (the emissive table is full)");
        return;
    };

    let slot = model.textures.len();
    model.textures.push(Some(picture(LABEL, &sea.surface)));
    model.pad_masks.resize(slot + 1, None);
    model.pad_masks[slot] = Some(picture("sea.mask.blob", &sea.mask));
    model.wave_maps.resize(slot + 1, None);
    model.wave_maps[slot] = Some(picture("sea.glint.blob", &sea.glint));

    let vertex_base = model.vertices.len() as u32;
    let index_base = model.indices.len() as u32;
    model
        .vertices
        .extend(part.vertices.into_iter().map(|vertex| GpuVertex {
            anim: 0,
            xform: 0,
            slots: slots::DEFAULT | (entry << slots::MATERIAL_SHIFT),
            glow: 0.0,
            ..vertex
        }));
    let vertices = vertex_base..u32::try_from(model.vertices.len()).unwrap_or(u32::MAX);
    let look = crate::mesh::Look::of(
        &mut model.looks,
        Material::of(Surface::Lit).glowing(crate::mesh::material::Glow::Constant(GLOW)),
        vertices,
    );
    model
        .indices
        .extend(part.indices.iter().map(|i| i + vertex_base));
    // Every batch is opaque in the original's own passes, whatever its material asks for.
    let batches = part
        .draws
        .into_iter()
        .chain(part.alpha_tested_draws)
        .chain(part.transparent_draws);
    model.draws.extend(batches.map(|draw| DrawCall {
        range: (draw.range.start + index_base)..(draw.range.end + index_base),
        texture: Some(slot),
        blend: None,
        blend_state: None,
        alpha_test_ref: None,
        depth_point: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        // Every sea vertex leaves the same glow, so each batch takes the one look.
        look: look.clone(),
        ..draw
    }));
    model.sort_by_layer();
}

/// Drops the cull bit of every solid draw of `model` but the open sea's, so that honouring the
/// bits culls the sea alone.
pub fn keep_only_its_culling(model: &mut Model) {
    let sea = slot_of(model);
    for draw in model.draws.iter_mut().chain(&mut model.alpha_tested_draws) {
        draw.culled &= draw.texture == sea && sea.is_some();
    }
}

/// The texture slot [`append`] gave the sea of `model`.
pub(super) fn slot_of(model: &Model) -> Option<usize> {
    model
        .textures
        .iter()
        .position(|slot| slot.as_ref().is_some_and(|t| t.label == LABEL))
}

/// The draws of `model` that are the open sea.
#[must_use]
pub fn draws(model: &Model) -> usize {
    let Some(slot) = slot_of(model) else { return 0 };
    model
        .draws
        .iter()
        .filter(|draw| draw.texture == Some(slot))
        .count()
}

/// Takes the sea back out of `model`, its draws and its texture slot, for a consumer that
/// cannot draw its passes. Returns the draws removed.
pub fn remove(model: &mut Model) -> usize {
    let Some(slot) = slot_of(model) else { return 0 };
    let removed = draws(model);
    model.draws.retain(|draw| draw.texture != Some(slot));
    if slot + 1 == model.textures.len() {
        model.textures.pop();
        model.pad_masks.truncate(slot);
        model.wave_maps.truncate(slot);
    }
    removed
}

/// Holds the sea at its first layer, unscrolled and unlit: `graphics.water = off`. **Chosen,
/// not measured**: the original has no such setting.
pub fn still(model: &mut Model) {
    for entry in &mut model.materials {
        if let Surface::Water { tint, kind, .. } = &mut entry.surface
            && *kind == SEA_KIND
        {
            tint[1] = 1.0;
        }
    }
}
