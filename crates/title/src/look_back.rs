//! What a title's look-back rig does beyond the team's `<BackwardCamera>`
//! (`docs/ghidra/functions/psp-pulse-usa/look-back.md`, "The rig's per-title terms").
//!
//! The Quake's lift axis is not here: it is the one the other external cameras
//! take, [`crate::weapons::QuakeHit::rides_wave`].

use crate::pre_race::Sourced;

/// The look-back rig's code literals and behaviour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookBackRig {
    /// How far the eye rises along the ship's up, in world units. A literal in the
    /// executable: the authored `<BackwardCamera height>` is read by no title.
    pub rise: Sourced<f32>,
    /// Whether the field widens with forward speed, as the chase rigs' does.
    pub speed_widen: Sourced<bool>,
}

impl LookBackRig {
    /// Both terms read off the title's own executable.
    #[must_use]
    pub const fn measured(rise: f32, speed_widen: bool) -> Self {
        Self {
            rise: Sourced::measured(rise),
            speed_widen: Sourced::measured(speed_widen),
        }
    }
}
