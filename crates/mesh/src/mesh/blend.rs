//! The blend equation a draw states, as plain data.
//!
//! `mesh_render` lowers it to the GPU's own type when it builds a pipeline
//! (an impl in `mesh_render/blend.rs`); nothing in `mesh/` names the GPU.

/// The factors any recovered material or effect draw uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendFactor {
    /// No contribution: an alpha replace, or an alpha the draw leaves alone.
    Zero,
    One,
    /// The source colour.
    Src,
    /// The destination colour.
    Dst,
    SrcAlpha,
    OneMinusSrcAlpha,
}

/// One channel group's equation: `src * source_factor + dst * dest_factor`.
///
/// The operation is always add: the RSX's blend equation register holds
/// `GL_FUNC_ADD` at reset and no recovered material programs another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlendTerm {
    pub src: BlendFactor,
    pub dst: BlendFactor,
}

/// A blend equation: one term for the colour channels and one for alpha.
///
/// `Eq` and `Hash` because a pipeline is keyed by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Blend {
    pub colour: BlendTerm,
    pub alpha: BlendTerm,
}

impl Blend {
    /// The blend for a transparent batch of class
    /// [`oag_vex::vex::BlendClass::AlphaOver`] - `pass_mask & 0x100`.
    ///
    /// **Recovered.** `Gfx_BuildBatchStateList`'s `0x100` branch programs
    /// `Gu_Enable(GU_BLEND)` with `Gu_BlendFunc(GU_ADD, GU_SRC_ALPHA,
    /// GU_ONE_MINUS_SRC_ALPHA, 0, 0)` and disables the colour test. The colour
    /// factors here are that call.
    ///
    /// **The alpha factors are ours**: PSP blending is RGB-only, so the
    /// original's call says nothing about the alpha channel and there is
    /// nothing to copy.
    pub const ALPHA_OVER: Self = Self {
        colour: BlendTerm {
            src: BlendFactor::SrcAlpha,
            dst: BlendFactor::OneMinusSrcAlpha,
        },
        alpha: BlendTerm {
            src: BlendFactor::One,
            dst: BlendFactor::OneMinusSrcAlpha,
        },
    };

    /// The blend for a transparent batch of class [`oag_vex::vex::BlendClass::Additive`] -
    /// `pass_mask & 0x200`.
    ///
    /// **Recovered, and identical to `oag_fx::exhaust::BLEND`.**
    /// `Gfx_BuildBatchStateList`'s `0x200` branch programs
    /// `Gu_BlendFunc(GU_ADD, GU_SRC_ALPHA, GU_FIX, 0x000000, 0xffffff)` - a fixed
    /// destination factor of white, i.e. `src * srcAlpha + dst`. That is the same
    /// equation `ExhaustFlare_BuildDisplayList` programs for the engine flare, so
    /// the flare, the boost plume and every other `0x200` batch share one blend.
    ///
    /// Alpha matches the colour factors rather than following [`Self::ALPHA_OVER`]'s
    /// split: a target later read as premultiplied should not disagree with its own
    /// colour channels.
    pub const ADDITIVE: Self = Self::same(BlendFactor::SrcAlpha, BlendFactor::One);

    /// The same factor pair on colour and alpha.
    #[must_use]
    pub const fn same(src: BlendFactor, dst: BlendFactor) -> Self {
        let term = BlendTerm { src, dst };
        Self {
            colour: term,
            alpha: term,
        }
    }
}
