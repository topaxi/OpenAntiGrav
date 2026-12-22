//! A title's stereo 3D eye law: the (A, B) pair a camera kind is offset by per eye
//! (`docs/rendering/stereo.md`, "The law lane 5b implements"). The law that scales a pair by
//! `3D Power` and the screen width is `oag_raceplay::stereo`'s; this is the data it reads.

use crate::Origin;

/// One camera kind's base pair, before `3D Power` and the screen width scale it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyeBase {
    /// The view's x offset per eye, in world units at a scale of 1.
    pub a: f32,
    /// The projection shift before the `65 / 900` factor.
    pub b: f32,
}

/// What a title's stereo 3D draws a race with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoLaw {
    /// The race camera's pair (HD 02.51's mode 2).
    pub race: EyeBase,
    /// The front end's animated menu backdrop's pair (HD 02.51's mode 1), or `None` for a flat
    /// backdrop.
    pub backdrop: Option<EyeBase>,
    /// The ship-select screen's 3D craft's pair, or `None` for a title whose picker draws no
    /// craft mesh.
    pub craft: Option<EyeBase>,
    /// Where the pair came from.
    pub origin: Origin,
}

/// The pairs are authored constants, never NaN, so equality is total.
impl Eq for EyeBase {}
impl Eq for StereoLaw {}
