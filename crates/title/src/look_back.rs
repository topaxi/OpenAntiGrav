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
    /// Whether the viewed craft's own engine flame and magstrip arcs leave the picture with
    /// its hull.
    pub hides_hull_fx: Sourced<bool>,
    /// Whether the viewed craft's own absorb burst leaves it too.
    pub hides_absorb: Sourced<bool>,
}

impl LookBackRig {
    /// Pulse's and Pure's. Their eye stands above the nozzles, so what else of the craft
    /// they hide was not read.
    pub const PSP: Self = Self {
        rise: Sourced::measured(5.0),
        speed_widen: Sourced::measured(true),
        hides_hull_fx: Sourced::chosen(false),
        hides_absorb: Sourced::chosen(false),
    };

    /// HD's and 2048's: no rise, and nothing of the craft left in front of the eye.
    pub const HD_FAMILY: Self = Self {
        rise: Sourced::measured(0.0),
        speed_widen: Sourced::measured(true),
        hides_hull_fx: Sourced::measured(true),
        hides_absorb: Sourced::measured(true),
    };
}
