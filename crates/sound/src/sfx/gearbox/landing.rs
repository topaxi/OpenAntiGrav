//! 2048's landing cue and the gearbox's height cut: both watch the craft's height over the
//! ground (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "The landing cues").

/// The cue is posted at this height or less, once armed.
pub const FIRE_HEIGHT: f32 = 3.5;
/// Strictly between these two heights the cue and the cut arm.
pub const ARM_ABOVE: f32 = 3.0;
pub const ARM_BELOW: f32 = 4.5;
/// The armed cut fires at this height or more.
pub const CUT_HEIGHT: f32 = 5.5;

/// The player's three flags (`+0x76ba`, `+0x76bb`, `+0x76b8`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Landing {
    cue_armed: bool,
    cut_armed: bool,
    cut: bool,
}

impl Landing {
    /// One update at `height`: whether the landing cue is posted. The order is the original's:
    /// the post, then the cut, then the arm.
    pub fn step(&mut self, height: f32) -> bool {
        let post = self.cue_armed && height <= FIRE_HEIGHT;
        if post {
            self.cue_armed = false;
        }
        if self.cut_armed && height >= CUT_HEIGHT {
            self.cut = true;
            self.cut_armed = false;
        }
        if height > ARM_ABOVE && height < ARM_BELOW {
            self.cut = false;
            self.cut_armed = true;
            self.cue_armed = true;
        }
        post
    }

    /// Whether the craft has left the ground far enough to silence its gearbox.
    #[must_use]
    pub fn cut(&self) -> bool {
        self.cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn posts(heights: &[f32]) -> Vec<usize> {
        let mut law = Landing::default();
        heights
            .iter()
            .enumerate()
            .filter_map(|(at, &h)| law.step(h).then_some(at))
            .collect()
    }

    #[test]
    fn a_craft_riding_level_posts_nothing_and_one_that_lands_posts_once() {
        assert_eq!(posts(&[4.0; 40]), Vec::<usize>::new());
        assert_eq!(posts(&[4.0, 8.0, 10.0, 7.0, 2.9, 2.0, 2.5]), [4]);
    }

    #[test]
    fn a_fall_that_never_passed_the_window_posts_nothing() {
        assert_eq!(posts(&[10.0, 2.0, 2.0]), Vec::<usize>::new());
    }

    #[test]
    fn a_craft_held_low_inside_the_window_posts_every_update() {
        assert_eq!(posts(&[3.2, 3.2, 3.2]), [1, 2]);
    }

    #[test]
    fn the_cut_starts_at_five_and_a_half_and_ends_back_in_the_window() {
        let mut law = Landing::default();
        law.step(4.0);
        law.step(5.4);
        assert!(!law.cut());
        law.step(5.5);
        assert!(law.cut());
        law.step(4.5);
        assert!(law.cut(), "4.5 is outside the window");
        law.step(4.0);
        assert!(!law.cut());
    }
}
