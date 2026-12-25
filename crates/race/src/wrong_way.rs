//! The `WrongWay` warning: when it comes up, and its blink.
//!
//! The race says each tick whether the craft faces back down the track. The warning follows that
//! only once it has held for [`DELAY`] (coming on and going off alike), and is then lit through
//! every second half of a [`BLINK_HZ`] count, dark first, so its first light is two thirds of a
//! second after it comes up. Each time it lights it sounds `WRONGWAY` and rumbles the pad. One
//! law on all five titles (`Hud_UpdateWrongWay`, Pulse `0x0881b230`;
//! `docs/gameplay/wrong-way.md`).
//!
//! Never simulation state: the race advances one [`Warning`] per slot it warns, beside the
//! simulation, and the HUD and the pad read it.

/// Seconds the craft's facing must hold before the warning follows it (`0.5`).
pub const DELAY: f32 = 0.5;

/// [`DELAY`] on the way in, in a Zone-family race of a title that waits longer there
/// (2048 `0x81156bd6`, Omega `0x0186e768`: `2.0`).
pub const ZONE_DELAY: f32 = 2.0;

/// Half-blinks a second (`1.5`): lit while `floor(seconds * 1.5)` is odd.
pub const BLINK_HZ: f32 = 1.5;

/// One craft's warning.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Warning {
    /// What the warning follows, [`DELAY`] behind the race.
    up: bool,
    /// Seconds the race has disagreed with [`Self::up`].
    held: f32,
    /// Seconds since [`Self::up`] last changed.
    age: f32,
}

impl Warning {
    /// One tick: `facing_back` is the race's word, `delay` how long it must hold to put the
    /// warning up. Whether the warning lit on this tick, which is when its cue sounds.
    pub fn advance(&mut self, facing_back: bool, delay: f32, dt: f32) -> bool {
        let was = self.lit();
        if facing_back == self.up {
            self.held = 0.0;
        } else {
            self.held += dt;
            if self.held > if facing_back { delay } else { DELAY } {
                *self = Self {
                    up: facing_back,
                    ..Self::default()
                };
            }
        }
        self.age += dt;
        self.lit() && !was
    }

    /// Whether the widget shows.
    #[must_use]
    pub fn lit(&self) -> bool {
        self.up && (self.age * BLINK_HZ) as u32 % 2 == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// The ticks of `facing` on which the warning is lit, and on which it sounds.
    fn run(delay: f32, facing: impl IntoIterator<Item = bool>) -> (Vec<usize>, Vec<usize>) {
        let mut warning = Warning::default();
        let (mut lit, mut sounded) = (Vec::new(), Vec::new());
        for (tick, facing) in facing.into_iter().enumerate() {
            if warning.advance(facing, delay, DT) {
                sounded.push(tick);
            }
            if warning.lit() {
                lit.push(tick);
            }
        }
        (lit, sounded)
    }

    #[test]
    fn a_flash_shorter_than_the_delay_shows_nothing() {
        // Half a second on, a tick off, for ten seconds: never held for longer than the delay.
        let (lit, sounded) = run(DELAY, (0..600).map(|tick| tick % 30 != 0));
        assert_eq!((lit, sounded), (vec![], vec![]));
    }

    #[test]
    fn a_craft_that_stays_turned_is_warned_after_the_delay_and_blinks() {
        let (lit, sounded) = run(DELAY, [true; 240]);
        // Half a second of delay, then two thirds dark.
        assert!((67..=70).contains(&lit[0]), "first lit on tick {}", lit[0]);
        assert_eq!(sounded[0], lit[0]);
        assert_eq!(sounded.len(), 3, "{sounded:?}");
        assert!(
            (79..=81).contains(&(sounded[1] - sounded[0])),
            "{sounded:?}"
        );
        assert!((78..=82).contains(&lit.iter().filter(|&&tick| tick < 200).count()));
    }

    #[test]
    fn the_warning_outlives_the_turn_by_the_delay() {
        let (lit, _) = run(DELAY, (0..400).map(|tick| tick < 85));
        let last = *lit.last().expect("lit");
        assert!((108..=116).contains(&last), "last lit on tick {last}");
    }

    #[test]
    fn a_longer_delay_holds_only_the_way_in() {
        let (lit, _) = run(2.0, (0..400).map(|tick| tick < 175));
        assert!(
            (157..=160).contains(&lit[0]),
            "first lit on tick {}",
            lit[0]
        );
        let last = *lit.last().expect("lit");
        assert!((197..=206).contains(&last), "last lit on tick {last}");
    }
}
