//! The blend equations `Model::transparent_draws` is drawn with, their lowering to the GPU, and
//! the choice between them.
//!
//! Split out of [`super`] rather than living beside the pipelines it describes,
//! because it is the one part of that module that is a *decode* - two of these
//! constants are `Gfx_BuildBatchStateList`'s own `Gu_BlendFunc` calls, and the
//! third path exists because Wipeout HD's materials author a factor pair
//! instead of naming a class.

use oag_mesh::mesh::{Blend, BlendFactor, BlendTerm};

/// [`Blend::ALPHA_OVER`] as the GPU states it.
pub const TRANSPARENT_BLEND: wgpu::BlendState = lower_blend_state(Blend::ALPHA_OVER);

/// [`Blend::ADDITIVE`] as the GPU states it.
pub const ADDITIVE_BLEND: wgpu::BlendState = lower_blend_state(Blend::ADDITIVE);

/// The GPU's factor of the same name.
#[must_use]
pub const fn lower_blend_factor(factor: BlendFactor) -> wgpu::BlendFactor {
    match factor {
        BlendFactor::Zero => wgpu::BlendFactor::Zero,
        BlendFactor::One => wgpu::BlendFactor::One,
        BlendFactor::Src => wgpu::BlendFactor::Src,
        BlendFactor::Dst => wgpu::BlendFactor::Dst,
        BlendFactor::SrcAlpha => wgpu::BlendFactor::SrcAlpha,
        BlendFactor::OneMinusSrcAlpha => wgpu::BlendFactor::OneMinusSrcAlpha,
    }
}

/// The state a pipeline is built with: both terms add.
#[must_use]
pub const fn lower_blend_state(blend: Blend) -> wgpu::BlendState {
    const fn term(term: BlendTerm) -> wgpu::BlendComponent {
        wgpu::BlendComponent {
            src_factor: lower_blend_factor(term.src),
            dst_factor: lower_blend_factor(term.dst),
            operation: wgpu::BlendOperation::Add,
        }
    }
    wgpu::BlendState {
        color: term(blend.colour),
        alpha: term(blend.alpha),
    }
}

#[cfg(test)]
mod tests;

/// The pipelines a [`oag_mesh::mesh::Model::transparent_draws`] loop chooses between, borrowed
/// from wherever a caller keeps them.
///
/// **A borrowed view rather than a field group**, because the three callers that
/// draw a `Model` - the viewer, the offscreen capture and the race - each own
/// these as their own fields and are otherwise unrelated. What it buys is that
/// [`Self::select`] is written once: the choice used to be a `match` on
/// `DrawCall::blend` copied into all three, and a fourth case added to one of
/// them would silently not exist in the others.
#[derive(Debug, Clone, Copy)]
pub struct TransparentPipelines<'a> {
    /// [`super::Built::blend_pipeline`].
    pub alpha_over: &'a [super::Pipeline; 2],
    /// [`super::Built::additive_pipeline`].
    pub additive: &'a [super::Pipeline; 2],
    /// [`super::Built::unblended_pipeline`].
    pub unblended: &'a [super::Pipeline; 2],
    /// [`super::Built::authored_pipelines`].
    pub authored: &'a [((Blend, bool), [super::Pipeline; 2])],
}

impl<'a> TransparentPipelines<'a> {
    /// The pipeline one transparent draw is submitted through.
    ///
    /// **A file's own equation wins over a class.** `DrawCall::blend_state` is
    /// set only where the model's file authors a factor pair - Wipeout HD's
    /// material table - and there the pair *is* the answer; `DrawCall::blend`
    /// then says no more than that the draw is transparent. Pulse's batches
    /// leave it `None` and fall through to the recovered classes, which is the
    /// path every existing picture takes.
    ///
    /// A state with no pipeline cannot happen for a model this `Built` was made
    /// from - [`super::build`] creates one per distinct state it finds - and falls back
    /// to [`Self::alpha_over`] rather than panicking, for the caller that pairs
    /// a `Built` with a different model.
    #[must_use]
    pub fn select(&self, draw: &oag_mesh::mesh::DrawCall) -> &'a super::Pipeline {
        let set = match Pick::of(draw) {
            Pick::Authored(key) => self
                .authored
                .iter()
                .find(|(seen, _)| *seen == key)
                .map_or(self.alpha_over, |(_, pipelines)| pipelines),
            Pick::Additive => self.additive,
            Pick::Unblended => self.unblended,
            Pick::AlphaOver => self.alpha_over,
        };
        &set[usize::from(draw.culled)]
    }
}

/// Which set of [`TransparentPipelines`] a transparent draw is submitted through, before its
/// two-sidedness picks the twin. The one rule [`TransparentPipelines::select`] and
/// `reach::Blended::of` (which pipelines a model builds) both read, so what is built and what
/// is drawn cannot drift apart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Pick {
    Authored((Blend, bool)),
    Additive,
    Unblended,
    AlphaOver,
}

impl Pick {
    pub(super) fn of(draw: &oag_mesh::mesh::DrawCall) -> Self {
        match draw.blend_state {
            Some(state) => Self::Authored((state, draw.writes_depth)),
            None => match draw.blend {
                Some(oag_vex::vex::BlendClass::Additive) => Self::Additive,
                Some(oag_vex::vex::BlendClass::None) => Self::Unblended,
                Some(oag_vex::vex::BlendClass::AlphaOver) | None => Self::AlphaOver,
            },
        }
    }
}

/// The transparent pipelines again, specialised to the draws of a circuit's blended list that
/// name no emissive row and no weapon role (`specialise::plain_transparent_draws`), as
/// [`super::Prepass::plain`] is for its opaque list. Each such draw's `slots` are a subset of
/// what these pipelines are told, so the picture is the model-wide pipelines'.
#[derive(Debug, Clone)]
pub struct PlainBlend {
    /// Per entry of `Model::transparent_draws`, whether it draws through these.
    pub draws: Vec<bool>,
    pub alpha_over: [super::Pipeline; 2],
    pub additive: [super::Pipeline; 2],
    pub unblended: [super::Pipeline; 2],
    pub authored: Vec<((Blend, bool), [super::Pipeline; 2])>,
}

impl PlainBlend {
    /// These pipelines as a set to [`TransparentPipelines::select`] from.
    #[must_use]
    pub fn pipelines(&self) -> TransparentPipelines<'_> {
        TransparentPipelines {
            alpha_over: &self.alpha_over,
            additive: &self.additive,
            unblended: &self.unblended,
            authored: &self.authored,
        }
    }

    /// Whether transparent draw `index` draws through these.
    #[must_use]
    pub fn takes(&self, index: usize) -> bool {
        self.draws.get(index) == Some(&true)
    }
}
