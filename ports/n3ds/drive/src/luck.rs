//! Where a race's seed comes from. The desktop draws a fresh one for every race and keeps the
//! opposing field across RESTART RACE and RACE AGAIN (`crates/game/src/race_seed.rs`,
//! `crates/game/src/app/session/race_again.rs`). The ports do the same with their own clock;
//! this crate reads none.

use crate::field::Choice;

/// The seed of a race nobody picked: a test run's, and what the recorded hashes stand on.
pub const TEST_SEED: u64 = 1;

/// Deals a race its seed. `fixed` is a run driven by test words or files.
#[derive(Debug, Clone, Copy)]
pub struct Dealer {
    pub fixed: bool,
}

impl Dealer {
    /// A race started from the menu, or the next circuit: a fresh field and fresh luck.
    pub fn start(self, choice: &mut Choice, clock: u64) {
        choice.seed = self.draw(clock);
        choice.roster_seed = None;
    }

    /// RESTART RACE, RACE AGAIN or a tournament's next leg: the same field, fresh luck.
    pub fn again(self, choice: &mut Choice, clock: u64) {
        choice.roster_seed = Some(choice.roster());
        choice.seed = self.draw(clock);
    }

    fn draw(self, clock: u64) -> u64 {
        if self.fixed { TEST_SEED } else { clock }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_menu_starts_draw_two_seeds_and_a_test_run_keeps_one() {
        let dealer = Dealer { fixed: false };
        let mut first = Choice::default();
        dealer.start(&mut first, 1000);
        let mut second = first.clone();
        dealer.start(&mut second, 2000);
        assert_ne!(first.seed, second.seed);
        assert_ne!(first.roster(), second.roster());

        let mut test = Choice::default();
        Dealer { fixed: true }.start(&mut test, 1000);
        assert_eq!(test.seed, TEST_SEED);
        assert_eq!(test.roster(), TEST_SEED);
    }

    #[test]
    fn a_race_again_keeps_the_field_and_draws_new_luck() {
        let dealer = Dealer { fixed: false };
        let mut choice = Choice::default();
        dealer.start(&mut choice, 1000);
        dealer.again(&mut choice, 2000);
        dealer.again(&mut choice, 3000);
        assert_eq!(choice.seed, 3000);
        assert_eq!(choice.roster(), 1000);
    }
}
