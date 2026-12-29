//! How far a part that waits for a trigger has got: a function of the tick and of the last order
//! it was given.

/// Which way an animation goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Way {
    /// It stands.
    #[default]
    Still,
    /// From its first key to its last.
    On,
    /// From its last key to its first.
    Back,
}

/// An animation that waits for orders, since the last one it followed. As made it has had none and
/// stands at its beginning.
///
/// Ticks into the animation are not bounded by its end while it goes on: a repeat wraps them and
/// anything else stays on its last key ([`super::Path::phase`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Run {
    /// The tick of the order. In the next one it has moved.
    since: u64,
    /// How many ticks into the animation it was then.
    phase: u64,
    way: Way,
    /// Which way it was going in the tick up to `since`, so that its speed is known in the tick it
    /// turns round.
    before: Way,
}

impl Run {
    /// One that plays from its beginning, from `tick` on.
    #[must_use]
    pub fn started(tick: u64) -> Self {
        Self {
            since: tick,
            way: Way::On,
            ..Self::default()
        }
    }

    /// The tick of the last order, `None` before the first.
    #[must_use]
    pub fn since(&self) -> Option<u64> {
        (self.way != Way::Still).then_some(self.since)
    }

    /// Which way it goes, or went until it got to an end.
    #[must_use]
    pub fn way(&self) -> Way {
        self.way
    }

    /// Ticks into the animation at `tick`.
    #[must_use]
    pub fn elapsed(&self, tick: u64) -> u64 {
        let (way, ticks) = if tick >= self.since {
            (self.way, tick - self.since)
        } else {
            // Undone, not done.
            let way = match self.before {
                Way::On => Way::Back,
                Way::Back => Way::On,
                Way::Still => Way::Still,
            };
            (way, self.since - tick)
        };
        match way {
            Way::Still => self.phase,
            Way::On => self.phase.saturating_add(ticks),
            Way::Back => self.phase.saturating_sub(ticks),
        }
    }

    /// Sends it `way` from where it is at `tick`, on an animation of `ticks`. An order to go where
    /// it goes already, or has got to, changes nothing.
    pub fn turn(&mut self, way: Way, tick: u64, ticks: u64) {
        let going = match self.way {
            Way::Still => Way::Back,
            going => going,
        };
        if way == going || way == Way::Still {
            return;
        }
        let phase = self.elapsed(tick).min(ticks);
        let earlier = self.elapsed(tick.saturating_sub(1)).min(ticks);
        *self = Self {
            since: tick,
            phase,
            way,
            before: match phase.cmp(&earlier) {
                core::cmp::Ordering::Less => Way::Back,
                core::cmp::Ordering::Equal => Way::Still,
                core::cmp::Ordering::Greater => Way::On,
            },
        };
    }

    /// The order's tick, 0 before the first one.
    #[must_use]
    pub fn started_word(&self) -> u64 {
        self.since().unwrap_or(0)
    }

    /// What [`Self::started_word`] leaves out of one that has been turned: how far it was, and the
    /// two ways.
    #[must_use]
    pub fn turned_words(&self) -> [u64; 2] {
        [self.phase, self.way as u64 | (self.before as u64) << 2]
    }

    /// The run of these words. `None` for words none has: a phase past the animation's `ticks`, or
    /// a way there is not.
    #[must_use]
    pub fn from_words(since: u64, [phase, ways]: [u64; 2], ticks: u64) -> Option<Self> {
        let way = |code| match code {
            0 => Some(Way::Still),
            1 => Some(Way::On),
            2 => Some(Way::Back),
            _ => None,
        };
        let run = Self {
            since,
            phase,
            way: way(ways & 3)?,
            before: way(ways >> 2)?,
        };
        let known = run.way != Way::Still || run == Self::default();
        (known && phase <= ticks).then_some(run)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: u64 = 40;

    /// Turned at any tick, any number of times, it is where a walk of one step a tick has it, and
    /// was where that walk had been in the two ticks before.
    #[test]
    fn it_is_where_a_walk_tick_by_tick_gets_to() {
        let mut rng = oag_core::rng::Rng::new(3);
        let mut turns = 0;
        for _ in 0..300 {
            let mut run = Run::default();
            let (mut at, mut step) = (0i64, 0i64);
            let mut walked = vec![0i64];
            let often = 1 + rng.next_u32() % 30;
            for tick in 1..400u64 {
                at = (at + step).clamp(0, LONG as i64);
                walked.push(at);
                let place = |tick: u64| run.elapsed(tick).min(LONG) as i64;
                assert_eq!(place(tick), at, "at {tick}");
                assert_eq!(place(tick - 1), walked[tick as usize - 1]);
                if tick > 1 && run.since() != Some(tick) {
                    assert_eq!(place(tick - 2), walked[tick as usize - 2], "at {tick}");
                }
                if rng.next_u32().is_multiple_of(often) {
                    let on = rng.next_u32().is_multiple_of(2);
                    run.turn(if on { Way::On } else { Way::Back }, tick, LONG);
                    turns += u32::from(run.since() == Some(tick));
                    step = if on { 1 } else { -1 };
                    let words = run.turned_words();
                    assert_eq!(Run::from_words(run.started_word(), words, LONG), Some(run));
                }
            }
        }
        assert!(turns > 1000, "{turns}");
    }

    #[test]
    fn an_order_to_go_where_it_goes_already_is_nothing() {
        let mut run = Run::default();
        run.turn(Way::Back, 5, LONG);
        assert_eq!(run, Run::default(), "it is at its beginning");
        run.turn(Way::On, 7, LONG);
        let first = run;
        run.turn(Way::On, 9, LONG);
        run.turn(Way::On, 900, LONG);
        assert_eq!(run, first);
    }

    #[test]
    fn words_no_run_has_are_no_run() {
        for (since, words) in [
            (4, [LONG + 1, 1]),
            (4, [0, 3]),
            (4, [0, 1 | 3 << 2]),
            (4, [0, 0]),
        ] {
            assert_eq!(
                Run::from_words(since, words, LONG),
                None,
                "{since} {words:?}"
            );
        }
    }
}
