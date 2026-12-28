//! A craft the player has turned on a selection screen: the pose is ours (no original turns
//! Pulse's), so how it is drawn is too. Plain data for every renderer.

/// A turn below this many radians is the authored pose: under a tenth of a degree moves no
/// pixel, and an eased turn only ever approaches zero.
const AT_REST: f32 = 1.0e-3;

/// Whether the craft has left the pose its screen authors. Such a craft is drawn at full depth
/// precision (`docs/rendering/batch-cull.md`, "Hulls").
#[must_use]
pub fn is_turned(turn: [f32; 2]) -> bool {
    turn[0].abs().max(turn[1].abs()) >= AT_REST
}

/// The grey floor under a craft turned by `turn` radians, `full` at a quarter turn: nothing at
/// rest, growing with the angle so it never jumps in.
#[must_use]
pub fn turned_floor(turn: [f32; 2], full: f32) -> f32 {
    if !is_turned(turn) {
        return 0.0;
    }
    let angle = turn[0].hypot(turn[1]);
    full * (angle / std::f32::consts::FRAC_PI_2).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_craft_that_has_eased_home_is_at_rest_again() {
        assert!(!is_turned([0.0; 2]) && !is_turned([2.0e-6, -4.0e-4]));
        assert!(is_turned([0.0, 0.03]) && is_turned([-0.03, 0.0]));
        assert_eq!(turned_floor([1.0e-6, 0.0], 0.5), 0.0);
        assert!(turned_floor([0.3, 0.0], 0.5) < turned_floor([0.9, 0.0], 0.5));
        assert_eq!(turned_floor([3.0, 0.0], 0.5), 0.5);
    }
}
