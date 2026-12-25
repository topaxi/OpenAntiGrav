//! What a Novice opponent on this project's driver fires with in an Eliminator won on kills
//! (`docs/gameplay/race-modes.md`, "A Novice of ours fires in an Eliminator").
//!
//! **Chosen, not measured.** Novice's appetite for weapons is zero everywhere
//! (`oag_ai::Difficulty::aggression`), and in this mode nothing else ends the race: a craft that
//! never fires keeps its first pickup, takes no other pad and scores no kill. So the level fires
//! here at [`NOVICE_TRIGGER_SHARE`] of each pilot's own trigger, under the 0.45 of
//! `oag_ai::Difficulty::Skilled`. It covers every weapon the driver aims or drops: a floor for
//! some of them alone leaves the others filling the slots.
//!
//! A score Eliminator has its own share (`crate::score_pace`), and the original's driver its own
//! law.

use super::*;

/// The share of a pilot's own trigger span a Novice opponent fires at.
const NOVICE_TRIGGER_SHARE: f32 = 0.2;

/// The trigger span of an opponent flying `own` at `difficulty`, where this rule decides it:
/// `None` at every other level and wherever the race is not `won_on_kills`.
pub(crate) fn floor(
    won_on_kills: bool,
    difficulty: oag_ai::Difficulty,
    own: &oag_ai::Pilot,
) -> Option<oag_ai::Span> {
    (won_on_kills && difficulty == oag_ai::Difficulty::Novice).then(|| {
        oag_ai::Span::new(
            own.trigger.low * NOVICE_TRIGGER_SHARE,
            own.trigger.high * NOVICE_TRIGGER_SHARE,
        )
    })
}

impl RaceSim {
    /// The pilot `slot`'s weapon decisions read: [`Self::ai_pilots`]' own, with
    /// [`floor`]'s trigger while this project's driver flies the opponents.
    pub(crate) fn firing_pilot(&self, slot: usize) -> oag_ai::Pilot {
        let pilot = self.ai_pilots[slot];
        match self.trigger_floor[slot] {
            Some(trigger) if !self.original_ai_active() => oag_ai::Pilot { trigger, ..pilot },
            _ => pilot,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_ai::{Difficulty, Pilot};

    #[test]
    fn only_a_novice_in_a_race_won_on_kills_has_a_floor() {
        for (_, level) in Difficulty::ALL {
            assert_eq!(floor(false, level, &Pilot::BALANCED), None);
            assert_eq!(
                floor(true, level, &Pilot::BALANCED).is_some(),
                level == Difficulty::Novice
            );
        }
    }

    #[test]
    fn a_novice_fires_less_readily_than_the_next_level() {
        for own in [Pilot::BALANCED, Pilot::AGGRESSIVE] {
            let novice = floor(true, Difficulty::Novice, &own).expect("a Novice has a floor");
            let skilled = Difficulty::Skilled.temper(&own).trigger;
            assert!(novice.low > 0.0);
            assert!(novice.low < skilled.low && novice.high < skilled.high);
        }
    }
}
