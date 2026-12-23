//! The halo a laid Mine wears on Wipeout HD: `HD_Mine_halo.vex`, a sphere shell that swells and
//! fades about three times in two seconds until the mine's last second, then holds one size and
//! flickers (`docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md`, "The law").
//!
//! It turns to no camera and carries no particle effect: the shell's rim program does the facing.

use oag_core::math::{Mat4, Vec3};
use oag_tables::weapons::Weapon;

use super::Race;

/// `Speed` per second of age while a mine has a second or more to live, and after.
const SPEED: f32 = 1.5;
const LAST_SPEED: f32 = 10.0;
/// The seconds of life left at which the shell stops swelling.
const LAST_SECONDS: f32 = 1.0;
/// The swell the shell holds through its last second.
const LAST_SWELL: f32 = 0.35;
/// The shell's scale is `SWELL * SPAN + BASE`.
const SPAN: f32 = 3.0;
const BASE: f32 = 0.7;

/// The shell's uniform scale and its material's `Speed`, for a mine `age` seconds old with `left`
/// seconds of life left.
///
/// ```text
/// left >= 1:  Speed = 1.5 age,  scale = 3 fmod(Speed, 1) + 0.7
/// left <  1:  Speed = 10 age,   scale = 3 * 0.35 + 0.7
/// ```
#[must_use]
pub(crate) fn halo(age: f32, left: f32) -> (f32, f32) {
    let last = left < LAST_SECONDS;
    let speed = age * if last { LAST_SPEED } else { SPEED };
    let swell = if last { LAST_SWELL } else { speed % 1.0 };
    (swell * SPAN + BASE, speed)
}

impl Race {
    /// Each laid Mine's halo: its matrix, the mine's own pose scaled by [`halo`], and its
    /// material's `Speed`. In the order of [`Self::mine_model_matrices`]. The shell is only drawn
    /// where the title names one, so this asks nothing of the title.
    pub(crate) fn mine_halo_draws(&self) -> impl Iterator<Item = (Mat4, f32)> + '_ {
        let slots = self.core.sim.world.projectiles.slots.iter();
        slots
            .filter(|laid| laid.kind == Some(Weapon::Mine))
            .map(|laid| {
                let (scale, speed) = halo(laid.age, laid.lifetime);
                let pose = Mat4::from_scale_rotation_translation(
                    Vec3::splat(scale),
                    laid.orientation,
                    laid.position,
                );
                // The ramp repeats every whole `Speed`, so the fraction alone goes to the shader.
                (pose, speed % 1.0)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::halo;

    fn near(got: (f32, f32), want: (f32, f32)) {
        assert!(
            (got.0 - want.0).abs() < 1e-4 && (got.1 - want.1).abs() < 1e-4,
            "{got:?} against {want:?}"
        );
    }

    #[test]
    fn a_mines_halo_swells_from_0_7_to_3_7_every_two_thirds_of_a_second() {
        near(halo(0.0, 9.0), (0.7, 0.0));
        near(halo(0.5, 8.5), (0.7 + 3.0 * 0.75, 0.75));
        near(halo(0.6, 8.4), (0.7 + 3.0 * 0.9, 0.9));
        near(halo(0.7, 8.3), (0.7 + 3.0 * 0.05, 1.05));
    }

    #[test]
    fn a_mines_last_second_holds_the_halo_at_one_size_and_scrolls_it_faster() {
        near(halo(8.0, 1.0), (0.7, 12.0));
        near(halo(8.01, 0.99), (1.75, 80.1));
        near(halo(8.9, 0.1), (1.75, 89.0));
    }
}
