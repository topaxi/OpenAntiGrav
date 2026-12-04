//! What [`Glow`](crate::Glow) leaves out of HD's chain.
//!
//! The chain does two jobs: it meters the scene for the exposure (the luminance ladder, the
//! adaptation, the resolve) and it draws the glow (the half and quarter copies, the gate, the
//! two blurs). Only the second is a player's choice.
//!
//! - `Drawn`: the original's passes.
//! - `Reduced`: the gate reads the scene straight into an eighth-size buffer, each texel the
//!   mean of the original's four quarter-size gate values, and the two blurs run at that size
//!   with the original's tap spacing on screen. The half and quarter copies are not needed.
//! - `Suppressed`: no gate and no blurs; the resolve reads a buffer nothing has written,
//!   which is zero.
//!
//! Outside `Drawn` the half and quarter copies still run where something else reads the
//! quarter-size scene: a Zone race's feedback term, and the zoom-streak ring while a pulse is
//! on. The ring's history then starts at the pulse's first frame rather than carrying the
//! frames before it.

use crate::Glow;

/// Whether the half and quarter copies of the scene have a reader this frame: `feedback` is
/// the resolve's `scaleFeedback`, `ring_draws` whether the zoom ring draws.
#[must_use]
pub(super) fn needs_quarter(glow: Glow, feedback: f32, ring_draws: bool) -> bool {
    glow == Glow::Drawn || feedback != 0.0 || ring_draws
}

/// Whether the zoom ring's history is stepped this frame. `Drawn` steps it every tick as the
/// original does; the others only while the ring draws.
#[must_use]
pub(super) fn steps_history(glow: Glow, ring_draws: bool) -> bool {
    glow == Glow::Drawn || ring_draws
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_full_glow_copies_the_scene_when_nothing_else_reads_it() {
        assert!(needs_quarter(Glow::Drawn, 0.0, false));
        assert!(steps_history(Glow::Drawn, false));
        for glow in [Glow::Reduced, Glow::Suppressed] {
            assert!(!needs_quarter(glow, 0.0, false));
            assert!(needs_quarter(glow, -0.4, false), "Zone's feedback reads it");
            assert!(needs_quarter(glow, 0.0, true), "the ring reads it");
            assert!(!steps_history(glow, false));
            assert!(steps_history(glow, true));
        }
    }
}
