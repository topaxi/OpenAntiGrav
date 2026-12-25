//! `EndRace Rewards`' reveal of the loyalty row, `EndRaceRewards_Update`'s own
//! (`0x088dd2b8`, `docs/ui/endrace-screens.md`, "The loyalty row is revealed").
//! The row is empty while the screen waits, then each bonus reason slides up and
//! fades in turn, and only then do the points, the total and the bar appear.
//! Nothing counts up.

/// Ticks each bonus reason is shown: the original's timer climbs 20 a second and
/// moves on once it is past 10.
const REASON_TICKS: u32 = 31;
/// Ticks before the first reason where a medal was awarded (1.5 s).
const MEDAL_WAIT_TICKS: u32 = 90;

/// How far the reveal has got.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reveal {
    /// The bonus reasons as string ids, one per unit earned, in the order the
    /// original shows them.
    reasons: Vec<&'static str>,
    wait: u32,
    ticks: u32,
    /// The width of the `"<team> Loyalty:"` line in the screen's own font, at a
    /// scale of 1: the original puts the line after it, not where the layout
    /// says. `None` leaves the authored position.
    pub line_width: Option<f32>,
}

/// What the loyalty row shows on one tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    /// Nothing yet.
    Waiting,
    /// One reason, `timer` units up (of the layout's) and faded by `25 * timer`.
    Reason { id: &'static str, timer: f32 },
    /// The points, the total and the bar.
    Done,
}

impl Reveal {
    /// A reveal over `reasons`; the original waits 1.5 s only after a medal.
    #[must_use]
    pub fn new(reasons: Vec<&'static str>, medal: bool) -> Self {
        Self {
            reasons,
            wait: if medal { MEDAL_WAIT_TICKS } else { 0 },
            ticks: 0,
            line_width: None,
        }
    }

    /// One 60 Hz tick of the screen being up.
    pub fn tick(&mut self) {
        self.ticks = self.ticks.saturating_add(1);
    }

    /// What to show now. A default reveal (no reasons, no wait) is finished.
    #[must_use]
    pub fn stage(&self) -> Stage {
        if self.reasons.is_empty() && self.wait == 0 {
            return Stage::Done;
        }
        let Some(since) = self.ticks.checked_sub(self.wait + 1) else {
            return Stage::Waiting;
        };
        match self.reasons.get((since / REASON_TICKS) as usize) {
            Some(&id) => Stage::Reason {
                id,
                #[allow(clippy::cast_precision_loss, reason = "at most REASON_TICKS")]
                timer: (since % REASON_TICKS + 1) as f32 / 3.0,
            },
            None => Stage::Done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage_at(reveal: &Reveal, ticks: u32) -> Stage {
        let mut reveal = reveal.clone();
        for _ in 0..ticks {
            reveal.tick();
        }
        reveal.stage()
    }

    #[test]
    fn a_medal_waits_before_the_reasons_and_each_reason_has_its_turn() {
        let reveal = Reveal::new(vec!["A", "B"], true);
        assert_eq!(stage_at(&reveal, 90), Stage::Waiting);
        assert!(matches!(
            stage_at(&reveal, 91),
            Stage::Reason { id: "A", .. }
        ));
        assert!(matches!(
            stage_at(&reveal, 121),
            Stage::Reason { id: "A", .. }
        ));
        assert!(matches!(
            stage_at(&reveal, 122),
            Stage::Reason { id: "B", .. }
        ));
        assert_eq!(stage_at(&reveal, 153), Stage::Done);
    }

    #[test]
    fn without_a_medal_the_first_reason_is_at_once() {
        let reveal = Reveal::new(vec!["A"], false);
        assert!(matches!(
            stage_at(&reveal, 1),
            Stage::Reason { id: "A", .. }
        ));
        assert_eq!(stage_at(&reveal, 32), Stage::Done);
        assert_eq!(Reveal::default().stage(), Stage::Done);
    }
}
