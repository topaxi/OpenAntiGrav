//! Particle effects a track places in its scenery (`[[art.effect]]`): the host title's own, by
//! name, playing without end or in bursts, with the light each burst throws on a craft.
//! **Visual only**: the simulation reads none of it.

use serde::{Deserialize, Serialize};

use super::{Art, finite, unit};
use crate::Error;

/// The most bursts that may begin within any one second, all of a file's effects counted
/// together: two of them can stand in one view. More than three flashes in a second can hurt a
/// player sensitive to them, and an effect may flare twice in one burst, so two bursts in a
/// second could already pass that. A file that asks for more is refused.
pub const MAX_STARTS_PER_SECOND: usize = 1;

/// One placed effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// The host title's name for it. One the title does not place in its own circuits draws
    /// nothing.
    pub name: String,
    /// Where it plays, world space.
    pub position: [f32; 3],
    /// The unit direction its emitters' own up axis points in.
    pub up: [f32; 3],
    /// When it plays. Absent: from the start of the race to its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bursts: Option<Bursts>,
    /// The light it throws on a craft while it plays, on a host that lights its hulls from
    /// placed lights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<Glow>,
}

/// A round of bursts, repeated on the race clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bursts {
    /// Seconds one round takes.
    pub every: f32,
    /// Start and length in seconds of each burst, in order, apart, inside the round.
    pub at: Vec<[f32; 2]>,
}

impl Bursts {
    /// Whether a burst plays at `seconds` on the race clock.
    #[must_use]
    pub fn plays_at(&self, seconds: f32) -> bool {
        let t = seconds.max(0.0) % self.every;
        self.at
            .iter()
            .any(|&[start, length]| (start..start + length).contains(&t))
    }
}

/// A point light: full inside `inner`, gone beyond `outer`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glow {
    /// Red, green and blue, `0..=1`.
    pub colour: [f32; 3],
    /// Distance of full strength.
    pub inner: f32,
    /// Distance past which it does nothing.
    pub outer: f32,
}

/// Every effect has a name, a place and a direction, its bursts are in order and its light has a
/// reach. All bursts together stay under [`MAX_STARTS_PER_SECOND`].
pub(super) fn validate(art: &Art) -> Result<(), Error> {
    for (index, effect) in art.effects.iter().enumerate() {
        let what = format!("art effect {index}");
        let refuse = |why: String| {
            Err(Error::Range {
                what: what.clone(),
                why,
            })
        };
        finite(&what, "position", effect.position)?;
        finite(&what, "up", effect.up)?;
        unit(&what, effect.up)?;
        if effect.name.is_empty() {
            return refuse("has no name".into());
        }
        if let Some(bursts) = &effect.bursts {
            finite(&what, "every", [bursts.every])?;
            finite(&what, "at", bursts.at.iter().flatten().copied())?;
            let mut free = 0.0;
            for &[start, length] in &bursts.at {
                if start < free || length <= 0.0 || start + length > bursts.every {
                    return refuse(format!(
                        "the burst at {start} of {length} s overlaps another or leaves the round \
                         of {} s",
                        bursts.every
                    ));
                }
                free = start + length;
            }
            if bursts.at.is_empty() {
                return refuse("has a round without a burst".into());
            }
        }
        if let Some(light) = &effect.light {
            finite(&what, "light", light.colour)?;
            finite(&what, "light", [light.inner, light.outer])?;
            if light.inner < 0.0 || light.outer <= light.inner {
                return refuse("its light reaches no further than it is full".into());
            }
        }
    }
    calm(art)
}

/// Refuses a file whose effects together begin more than [`MAX_STARTS_PER_SECOND`] bursts within
/// a second. Rounds of different lengths drift against each other until two bursts meet, so all
/// effects with bursts share one length.
fn calm(art: &Art) -> Result<(), Error> {
    let refuse = |why: String| {
        Err(Error::Range {
            what: "art effects".into(),
            why,
        })
    };
    let rounds = || art.effects.iter().filter_map(|e| e.bursts.as_ref());
    let Some(every) = rounds().map(|b| b.every).next() else {
        return Ok(());
    };
    if let Some(other) = rounds().map(|b| b.every).find(|&e| e != every) {
        return refuse(format!(
            "rounds of {every} s and {other} s: effects with bursts share one `every`, or their \
             bursts would meet at some moment of the race"
        ));
    }
    let mut starts: Vec<f32> = rounds().flat_map(|b| b.at.iter().map(|b| b[0])).collect();
    starts.sort_by(f32::total_cmp);
    match crowded(&starts, every) {
        Some(start) => refuse(format!(
            "more than {MAX_STARTS_PER_SECOND} burst begins within a second from {start} s, all \
             effects of the file counted together"
        )),
        None => Ok(()),
    }
}

/// The start of a second that holds too many of the sorted `starts`, the round of `every` seconds
/// repeated.
fn crowded(starts: &[f32], every: f32) -> Option<f32> {
    let n = starts.len();
    (0..n).find_map(|first| {
        let later = first + MAX_STARTS_PER_SECOND;
        let start = starts[later % n] + every * (later / n) as f32;
        (start - starts[first] < 1.0).then_some(starts[first])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art(every: f32, at: &[[f32; 2]]) -> Art {
        Art {
            effects: vec![Effect {
                name: "SPARKS".into(),
                position: [0.0; 3],
                up: [0.0, -1.0, 0.0],
                bursts: Some(Bursts {
                    every,
                    at: at.to_vec(),
                }),
                light: None,
            }],
            ..Art::default()
        }
    }

    #[test]
    fn a_burst_plays_inside_its_time_in_every_round() {
        let art = art(4.0, &[[0.5, 0.2], [2.0, 0.1]]);
        validate(&art).unwrap();
        let bursts = art.effects[0].bursts.as_ref().unwrap();
        for (seconds, plays) in [
            (0.4, false),
            (0.6, true),
            (0.75, false),
            (2.05, true),
            (4.6, true),
        ] {
            assert_eq!(bursts.plays_at(seconds), plays, "{seconds}");
        }
    }

    #[test]
    fn a_second_burst_within_a_second_is_refused() {
        let why = validate(&art(4.0, &[[0.5, 0.1], [1.4, 0.1]])).unwrap_err();
        assert!(
            why.to_string()
                .contains("more than 1 burst begins within a second from 0.5 s"),
            "{why}"
        );
        assert!(validate(&art(4.0, &[[0.5, 0.1], [1.5, 0.1]])).is_ok());
    }

    #[test]
    fn the_count_runs_on_from_one_round_into_the_next() {
        // One at the end of a round and one at the start of the next.
        assert!(validate(&art(4.0, &[[0.0, 0.1], [3.2, 0.1]])).is_err());
        assert!(validate(&art(4.0, &[[0.0, 0.1], [3.0, 0.1]])).is_ok());
        assert!(validate(&art(1.0, &[[0.0, 0.1]])).is_ok());
        assert!(validate(&art(0.3, &[[0.0, 0.1]])).is_err());
    }

    #[test]
    fn the_bursts_of_all_effects_are_counted_together() {
        let two = |every: f32, start: f32| {
            let mut art = art(4.0, &[[0.5, 0.1]]);
            art.effects
                .extend(self::art(every, &[[start, 0.1]]).effects);
            validate(&art)
        };
        assert!(two(4.0, 1.5).is_ok());
        let why = two(4.0, 1.4).unwrap_err().to_string();
        assert!(why.contains("all effects of the file"), "{why}");
        // The second effect's burst ends a round, the first one's begins the next.
        assert!(two(4.0, 3.6).is_err());
        let why = two(4.5, 2.0).unwrap_err().to_string();
        assert!(why.contains("share one `every`"), "{why}");
    }

    #[test]
    fn bursts_that_meet_the_wrong_way_are_refused() {
        for at in [
            &[[0.5, 0.2], [0.6, 0.1]][..],
            &[[3.9, 0.2]],
            &[[0.0, 0.0]],
            &[],
        ] {
            assert!(validate(&art(4.0, at)).is_err(), "{at:?}");
        }
    }
}
