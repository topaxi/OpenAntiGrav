//! A selection screen's craft drawn the way the original draws it where that shows: its
//! batches in the original's order, into the original's coarse integer depth.
//!
//! Pulse PSP's `Team Selection` draws the craft into 480 depth steps, so batches tie, and draws
//! a gloss batch's environment-mapped extra pass first, replacing, with its ordinary pass added
//! last on an equal depth. Where the ordinary pass of one batch lands on the step of another
//! batch's extra pass, the two add to white: the glints along the inner wing
//! (`docs/ui/selection-screens.md`, "Where the glints come from"). Drawn at float precision in
//! this renderer's own order, every such pixel resolves to one batch and the glints are gone.
//!
//! The order, measured in a recorded GE list of the screen:
//!
//! 1. the alpha-tested batches, `GEQUAL`, written;
//! 2. the extra pass of every opaque gloss batch, replacing, `GREATER`, written;
//! 3. every other opaque batch, `GREATER`, written;
//! 4. the gloss batches' ordinary pass, added, `EQUAL`, not written;
//! 5. the extra pass of a transparent gloss batch (the canopy), added, `GREATER`, not written;
//! 6. the transparent batches, blended, `GREATER`, not written.
//!
//! Steps 5 and 6 are drawn `GEQUAL` here, so the glass wins its ties: at the original's 480x272
//! a lost tie only dims the canopy, at a large size it opens and closes whole triangles.

use oag_mesh::mesh::{DrawCall, Model};
use oag_mesh_render::mesh_render::stepped::{Recipe, Role, Steps};
use oag_mesh_render::mesh_render::{ADDITIVE_BLEND, Built, Pipeline, TRANSPARENT_BLEND};
use oag_title::{MenuHullDepth, Platform};
use oag_vex::vex::BlendClass;

/// The steps a title's selection screen draws its craft into on a disc of `platform`, `None`
/// where it is drawn at this renderer's own precision.
pub fn steps(depth: &MenuHullDepth, platform: Platform) -> Option<Steps> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a viewport's depth scale and centre are 16-bit"
    )]
    depth.rule.applies(platform).then_some(Steps {
        scale: depth.scale as f32,
        centre: depth.centre as f32,
    })
}

/// One model of the craft as the draw needs it: its draws, what they bind, and its uniforms.
pub(super) struct Side<'a> {
    pub model: &'a Model,
    pub built: &'a Built,
    pub uniforms: &'a wgpu::BindGroup,
}

/// Whether a shine draw is the extra pass of an opaque batch or of a transparent one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Twin {
    Opaque,
    Transparent,
}

/// The stepped pipelines of one craft and its extra pass, one per draw.
pub(super) struct Order {
    cutouts: Vec<Pipeline>,
    /// Per hull draw: its pipeline, and whether it is a gloss batch's ordinary pass.
    opaque: Vec<(Pipeline, bool)>,
    transparent: Vec<Pipeline>,
    shine: Vec<(Pipeline, Twin)>,
}

impl Order {
    /// The pipelines for `hull` and its extra pass `shine` at `steps`, `None` when either model
    /// keeps no recipe.
    pub(super) fn build(
        device: &wgpu::Device,
        hull: (&Model, &Built),
        shine: (&Model, &Built),
        steps: Steps,
    ) -> Option<Self> {
        let (hull, hull_built) = hull;
        let (shine, shine_built) = shine;
        let at = |recipe: &Recipe, role, cull| recipe.pipeline(device, steps, role, cull);
        let hull_recipe = hull_built.stepped.as_ref()?;
        let shine_recipe = shine_built.stepped.as_ref()?;
        let glossed = |draw: &DrawCall| shine.draws.iter().any(|s| s.range == draw.range);
        // The opaque roles cull like their batch: the extra pass is the same batch drawn again.
        let culls = |draw: &DrawCall| hull.per_batch_cull && draw.culled;
        let cutouts = hull
            .alpha_tested_draws
            .iter()
            .map(|draw| {
                let role = Role::Cutout {
                    alpha_test_ref: draw.alpha_test_ref,
                };
                at(hull_recipe, role, draw.culled)
            })
            .collect();
        let opaque = hull
            .draws
            .iter()
            .map(|draw| {
                if glossed(draw) {
                    (at(hull_recipe, Role::AddOnEqual, culls(draw)), true)
                } else {
                    (at(hull_recipe, Role::Opaque, culls(draw)), false)
                }
            })
            .collect();
        let transparent = hull
            .transparent_draws
            .iter()
            .map(|draw| at(hull_recipe, Role::Over(blend_of(draw)), draw.culled))
            .collect();
        let shine = shine
            .draws
            .iter()
            .map(|draw| {
                if hull.transparent_draws.iter().any(|t| t.range == draw.range) {
                    let role = Role::Over(oag_render::shine::BLEND);
                    (at(shine_recipe, role, culls(draw)), Twin::Transparent)
                } else {
                    (at(shine_recipe, Role::Replace, culls(draw)), Twin::Opaque)
                }
            })
            .collect();
        Some(Self {
            cutouts,
            opaque,
            transparent,
            shine,
        })
    }

    /// Draws the craft into a pass whose depth was cleared, viewport and scissor set.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, hull: &Side<'_>, shine: &Side<'_>) {
        let model = hull.model;
        let cutouts = model.alpha_tested_draws.iter().zip(&self.cutouts);
        draw_side(pass, hull, cutouts);
        let replaced = shine.model.draws.iter().zip(&self.shine);
        let replaced = replaced.filter(|(_, (_, twin))| *twin == Twin::Opaque);
        draw_side(pass, shine, replaced.map(|(draw, (p, _))| (draw, p)));
        let opaque = || model.draws.iter().zip(&self.opaque);
        let rest = opaque().filter(|(_, (_, glossed))| !glossed);
        let added = opaque().filter(|(_, (_, glossed))| *glossed);
        let in_order = rest.chain(added).map(|(draw, (p, _))| (draw, p));
        draw_side(pass, hull, in_order);
        let canopy = shine.model.draws.iter().zip(&self.shine);
        let canopy = canopy.filter(|(_, (_, twin))| *twin == Twin::Transparent);
        draw_side(pass, shine, canopy.map(|(draw, (p, _))| (draw, p)));
        let transparent = model.transparent_draws.iter().zip(&self.transparent);
        draw_side(pass, hull, transparent);
    }
}

/// The blend a transparent draw takes, as `TransparentPipelines::select` picks it for a model
/// built over [`TRANSPARENT_BLEND`].
fn blend_of(draw: &DrawCall) -> wgpu::BlendState {
    draw.blend_state.map_or(
        match draw.blend {
            Some(BlendClass::Additive) => ADDITIVE_BLEND,
            Some(BlendClass::None) => wgpu::BlendState::REPLACE,
            Some(BlendClass::AlphaOver) | None => TRANSPARENT_BLEND,
        },
        oag_mesh_render::mesh_render::lower_blend_state,
    )
}

/// Binds `side` and draws `draws` through their pipelines.
fn draw_side<'a>(
    pass: &mut wgpu::RenderPass<'_>,
    side: &Side<'_>,
    draws: impl Iterator<Item = (&'a DrawCall, &'a Pipeline)>,
) {
    let built = side.built;
    pass.set_bind_group(0, side.uniforms, &[0]);
    pass.set_bind_group(2, &built.fog_bind, &[0]);
    pass.set_bind_group(3, &built.anim_bind, &[]);
    pass.set_index_buffer(built.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    let mut cursor = built.geometry.cursor(pass);
    let binds = &built.texture_binds;
    for (draw, pipeline) in draws {
        let slot = draw.texture.map_or(0, |t| t + 1);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &binds[if slot < binds.len() { slot } else { 0 }], &[]);
        cursor.draw(pass, &draw.range);
    }
}
