//! The blur over a race parked under 2048's pause screen, stepped on the menus' 60 Hz tick.

use oag_post::wo_composite::law;

/// The original steps the blur once per frame it draws, and a 2048 race draws 30 a second
/// (`docs/ghidra/functions/vita-2048-eu-v104/ai-controls.md`); the menus step at 60. So a
/// tick takes half the original's step, and the blur comes in over the same 1.1 s. The pause
/// screen's own frame rate is not measured.
const STEPS_PER_TICK: f32 = 30.0 / 60.0;

/// `amount` after one tick: half of [`law::SCENE_BLUR_STEP`] up to 1 while the page blurs the
/// race, and 0 at once when it does not ([`law::scene_blur_step`]).
pub(crate) fn scene_blur_tick(amount: f32, blurs: bool) -> f32 {
    if blurs {
        (amount + law::SCENE_BLUR_STEP * STEPS_PER_TICK).min(1.0)
    } else {
        law::scene_blur_step(amount, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blur_comes_in_over_the_originals_34_frames_and_goes_at_once() {
        let mut a = 0.0;
        let mut ticks = 0;
        while a < 1.0 {
            a = scene_blur_tick(a, true);
            ticks += 1;
        }
        assert_eq!(ticks, 67, "34 of the original's frames at 30 a second");
        assert_eq!(scene_blur_tick(a, false), 0.0);
    }
}
