//! [`AnimTrack`]: one entry of [`crate::mesh::Model::anim_tracks`].
//!
//! Split out of `mesh.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use oag_vex::vex;

use super::rcs;

impl crate::mesh::Model {
    /// Every vertex's texture coordinate as authored, no clock: a pad class's materials carry
    /// keyframes the original never plays (`docs/formats/pads.md`, "A pad's texture does not
    /// animate").
    pub(super) fn without_texture_clock(mut self) -> Self {
        for vertex in &mut self.vertices {
            vertex.anim = 0;
        }
        self.anim_tracks.clear();
        self
    }
}

/// One entry of [`crate::mesh::Model::anim_tracks`]: a UV `(scale, offset)`
/// sampled at a point in the model's animation clock, from whichever title's
/// own texture animation mechanism authored it.
///
/// Two titles, two mechanisms, one shared shader table: `mesh.wesl`'s
/// `TexAnims` already applies `uv * scale + offset` per vertex without caring
/// which - see [`crate::mesh::GpuVertex::anim`]. Pulse/Pure walk a material's
/// own `TEXOFFSET`/`TEXSCALE` keyframe block; Wipeout HD samples a material's
/// own Edge Animation Tools curve against its static `uvOffset`/`uvScale`
/// parameters - see [`rcs::curve_track`].
#[derive(Debug, Clone)]
pub enum AnimTrack {
    /// A Pulse/Pure `TEXOFFSET`/`TEXSCALE` block, `oag_vex::vex` already
    /// decodes.
    Psp(vex::TexTransform),
    /// A Wipeout HD material's own animated curve, plus whatever of its
    /// static `uvOffset`/`uvScale` the curve does not drive.
    Rcs(rcs::curve_track::UvCurveTrack),
    /// A Wipeout 2048 material's plain texture scroll: `(u, v)` texture units
    /// per second, wrapping at one - see [`rcs::psp2`]'s `glow` module for
    /// which materials get one and what is chosen about it.
    Scroll([f32; 2]),
    /// [`Self::Scroll`] for a program that also multiplies `v` by the material's own scale:
    /// `(u, v * v_scale)` plus the clock (`rcs::psp2`'s `glow::vertex_clock`).
    ScaledScroll { v_scale: f32, rate: [f32; 2] },
    /// A Wipeout 2048 `fc07_lambert_alpha_uvanim_5x5colume` material's flipbook: a 5 by 5 sheet
    /// stepped through at `frame_rate` frames per second, a column a frame and a row every five
    /// (`docs/formats/2048-material-params.md`, "The flipbook").
    Flipbook { frame_rate: f32 },
    /// A Wipeout HD material's curve driving one scalar parameter rather than
    /// its UV, carried as `offset = (v, v)` with scale 1. No vertex's `anim`
    /// names it; a material's glow-table entry does (`rcs::chevron_pulse`).
    Param(rcs::curve_track::ParamCurveTrack),
    /// One scalar parameter held at a value, carried as `Param` is: a material whose curve for
    /// it is unread (`rcs::psp2`'s `chevron`).
    Held(f32),
}

impl AnimTrack {
    /// This frame's `(scale, offset)`, the same shape either variant
    /// produces. See [`vex::TexTransform::sample`] and
    /// [`rcs::curve_track::UvCurveTrack::sample`].
    #[must_use]
    pub fn sample(&self, seconds: f32) -> ([f32; 2], [f32; 2]) {
        match self {
            Self::Psp(track) => track.sample(seconds),
            Self::Rcs(track) => track.sample(seconds),
            Self::Param(track) => {
                let v = track.sample(seconds);
                ([1.0, 1.0], [v, v])
            }
            Self::Held(v) => ([1.0, 1.0], [*v, *v]),
            Self::Flipbook { frame_rate } => flipbook(*frame_rate, seconds),
            Self::Scroll(rate) => ([1.0, 1.0], scrolled(*rate, seconds)),
            Self::ScaledScroll { v_scale, rate } => ([1.0, *v_scale], scrolled(*rate, seconds)),
        }
    }
}

/// The offset of a `(u, v)` rate per second at `seconds`, wrapped to one tile.
fn scrolled(rate: [f32; 2], seconds: f32) -> [f32; 2] {
    rate.map(|r| (r * seconds).rem_euclid(1.0))
}

/// The sheet's edge in frames; the program's `0.2` scale and row step.
const FLIPBOOK_EDGE: f32 = 5.0;

/// The flipbook's `(scale, offset)` at `seconds`: the program takes `n = frameRate * time`,
/// the pair `floor(n, n / 5)`, and samples `(uv + pair) / 5`; the sampler wraps, so only the
/// column and row modulo 5 reach the picture.
fn flipbook(frame_rate: f32, seconds: f32) -> ([f32; 2], [f32; 2]) {
    let n = frame_rate * seconds;
    let column = n.floor().rem_euclid(FLIPBOOK_EDGE);
    let row = (n / FLIPBOOK_EDGE).floor().rem_euclid(FLIPBOOK_EDGE);
    let step = 1.0 / FLIPBOOK_EDGE;
    ([step; 2], [column * step, row * step])
}
