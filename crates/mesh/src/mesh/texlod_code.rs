//! A Pulse texture's own level selection, as the value its vertices carry.

use oag_vex::vex::TextureLod;

/// A Pulse texture's level selection as the value its vertices carry
/// ([`super::ModelTexture::lod_code`], read by `texture_lod.wesl`).
///
/// - `0.0`: no per-texture input; the flat law.
/// - `-1.0`: the game emits a bias of exactly zero.
/// - otherwise [`TEXLOD_CODE_OFFSET`] plus the texture's own bias term, which the
///   shader adds the camera's term to before the GE's clamp and truncation.
///
/// `drawn_width` is the width of the picture actually uploaded: a texture pack's
/// larger replacement has that many more levels under the same footprint.
#[must_use]
pub fn texlod_vertex_code(lod: Option<TextureLod>, drawn_width: u32) -> f32 {
    let Some(lod) = lod else {
        return 0.0;
    };
    let Some(term) = bias_term(lod.density) else {
        return -1.0;
    };
    let scale = (drawn_width / u32::from(lod.width).max(1)).max(1);
    #[allow(clippy::cast_precision_loss)]
    let levels = scale.ilog2() as f32;
    TEXLOD_CODE_OFFSET + (term + levels).clamp(-32.0, 32.0)
}

/// A texture's own share of the GE bias, `log2(sqrt(density))` levels. `None` where
/// the game emits a bias of exactly 0 whatever the camera: a density of 0 or of
/// the one NaN bit pattern `0xffc00000`. Any other value with no logarithm
/// saturates the clamp at the top.
fn bias_term(density: f32) -> Option<f32> {
    if density == 0.0 || density.to_bits() == 0xFFC0_0000 {
        return None;
    }
    let term = 0.5 * density.log2();
    Some(if term.is_nan() { f32::INFINITY } else { term })
}

/// Added to a texture's bias term in [`texlod_vertex_code`], so that no term
/// collides with the two sentinels. `texture_lod.wesl` subtracts it again.
pub const TEXLOD_CODE_OFFSET: f32 = 64.0;
