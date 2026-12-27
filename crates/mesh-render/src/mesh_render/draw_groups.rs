//! Drawing a model's three lists, each draw through the pipeline it picks.

use super::{Built, Cursor, CutoutPipelines, TransparentPipelines};
use oag_mesh::mesh::{DrawCall, Model};

/// Draws the whole of `model` into `pass`: [`Model::draws`], [`Model::alpha_tested_draws`] and
/// [`Model::transparent_draws`], in that order, each draw through the pipeline its own batch
/// picks ([`CutoutPipelines::select`], [`TransparentPipelines::select`]).
///
/// An opaque or cutout draw goes through its culling twin where the model honours its batches'
/// own bit ([`Model::per_batch_cull`]), the draw asks for it and the caller has the twins; a
/// blended draw's pipeline picks by that bit either way.
///
/// `set_pipeline` is issued only when the pick changes, so a model with one
/// reference (every PS3 model) pays for a single call per list. Transparent draws are
/// order-dependent, so they are never grouped by class first. The caller has
/// bound groups 0, 2 and 3 and the index buffer, and holds the `cursor` over the vertex
/// buffers; `bind` is the group 1 texture bind for one draw.
pub fn draw_model<'a>(
    pass: &mut wgpu::RenderPass<'_>,
    cursor: &mut Cursor<'_>,
    model: &Model,
    pipelines: ModelPipelines<'a>,
    bind: impl Fn(&DrawCall) -> &'a wgpu::BindGroup,
) {
    let culled = pipelines.culled.filter(|_| model.per_batch_cull);
    let twin = |draw: &DrawCall| culled.filter(|_| draw.culled);
    let mut current: Option<&super::Pipeline> = None;
    let mut draw_one = |draw: &DrawCall, pipeline: &'a super::Pipeline| {
        if !current.is_some_and(|set| std::ptr::eq(set, pipeline)) {
            pass.set_pipeline(pipeline);
            current = Some(pipeline);
        }
        pass.set_bind_group(1, bind(draw), &[]);
        cursor.draw(pass, &draw.range);
    };
    for draw in &model.draws {
        draw_one(
            draw,
            twin(draw).map_or(pipelines.opaque, |twin| twin.opaque),
        );
    }
    for draw in &model.alpha_tested_draws {
        let cutouts = twin(draw).map_or(pipelines.cutouts, |twin| twin.cutouts);
        draw_one(draw, cutouts.select(draw));
    }
    for draw in &model.transparent_draws {
        draw_one(draw, pipelines.transparent.select(draw));
    }
}

/// The pipelines [`draw_model`] draws one build's three lists through.
#[derive(Debug, Clone, Copy)]
pub struct ModelPipelines<'a> {
    pub opaque: &'a super::Pipeline,
    pub cutouts: CutoutPipelines<'a>,
    pub transparent: TransparentPipelines<'a>,
    /// The back-face culling twins, where the build has them.
    pub culled: Option<CulledTwins<'a>>,
}

/// The culling twins of [`ModelPipelines::opaque`] and [`ModelPipelines::cutouts`].
#[derive(Debug, Clone, Copy)]
pub struct CulledTwins<'a> {
    pub opaque: &'a super::Pipeline,
    pub cutouts: CutoutPipelines<'a>,
}

impl Built {
    /// Everything [`draw_model`] takes from this build.
    #[must_use]
    pub fn pipelines(&self) -> ModelPipelines<'_> {
        ModelPipelines {
            opaque: &self.pipeline,
            cutouts: self.cutout_set(),
            transparent: self.transparent_set(),
            culled: self.culled.as_ref().map(|set| CulledTwins {
                opaque: &set.pipeline,
                cutouts: CutoutPipelines {
                    default: &set.alpha_test_pipeline,
                    by_reference: &set.cutout_pipelines,
                },
            }),
        }
    }

    /// The cutout pipelines of this build, as [`draw_model`] takes them.
    #[must_use]
    pub fn cutout_set(&self) -> CutoutPipelines<'_> {
        CutoutPipelines {
            default: &self.alpha_test_pipeline,
            by_reference: &self.cutout_pipelines,
        }
    }

    /// The transparent pipelines of this build, as [`draw_model`] takes them.
    #[must_use]
    pub fn transparent_set(&self) -> TransparentPipelines<'_> {
        TransparentPipelines {
            alpha_over: &self.blend_pipeline,
            additive: &self.additive_pipeline,
            unblended: &self.unblended_pipeline,
            authored: &self.authored_pipelines,
        }
    }
}
