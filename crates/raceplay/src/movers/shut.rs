//! When a gate is shut, kept as stretches of its part's animation, so that asking when it opens
//! costs the same however long the animation is.

use oag_physics::collide::moving::Path;

/// The stretches of an animation in which its part takes the road away: the first tick and the one
/// after the last, in order and apart from each other.
#[derive(Debug, Default)]
pub(super) struct Shut(Vec<(u64, u64)>);

impl Shut {
    /// From whether it is shut at each `step` ticks of `path` and, last, at its end. No opening of
    /// fewer than `least` ticks is kept: nobody may ask for so short a one.
    pub(super) fn of(looks: &[bool], step: u64, path: &Path, least: u64) -> Self {
        // What ends stands as its last look for good.
        let end = if path.repeats() {
            path.ticks()
        } else {
            u64::MAX
        };
        let mut shut: Vec<(u64, u64)> = Vec::new();
        for (look, _) in looks.iter().enumerate().filter(|(_, shut)| **shut) {
            let from = (look as u64 * step).min(path.ticks());
            let to = if look + 1 == looks.len() {
                end
            } else {
                (from + step).min(path.ticks())
            };
            match shut.last_mut() {
                _ if from >= to => {}
                Some(last) if from - last.1 < least => last.1 = to,
                _ => shut.push((from, to)),
            }
        }
        Self(shut)
    }

    /// The same stretches as an animation played backwards has them, counted from its last key:
    /// `path` ends, and does not repeat.
    pub(super) fn backwards(&self, path: &Path) -> Self {
        let end = path.ticks();
        let stretches = self.0.iter().rev().map(|&(from, to)| {
            let past = if from == 0 { u64::MAX } else { end - from + 1 };
            ((end + 1).saturating_sub(to), past)
        });
        Self(stretches.collect())
    }

    /// Ticks from `phase` of `path` to where it is shut: 0 where it is, `None` where it never is
    /// again.
    fn after(&self, path: &Path, phase: u64) -> Option<u64> {
        let next = self.0.partition_point(|&(_, to)| to <= phase);
        match self.0.get(next) {
            Some(&(from, _)) => Some(from.saturating_sub(phase)),
            None if path.repeats() => {
                (self.0.first()).map(|&(from, _)| path.ticks() - phase + from)
            }
            None => None,
        }
    }

    /// Whether it stays open for `ticks` from `phase` of `path` on.
    pub(super) fn open(&self, path: &Path, phase: u64, ticks: u64) -> bool {
        self.after(path, phase).is_none_or(|left| left > ticks)
    }

    /// Ticks from `phase` of `path` until it is open and stays so for `ticks`: `None` where that
    /// never comes.
    pub(super) fn opens(&self, path: &Path, phase: u64, ticks: u64) -> Option<u64> {
        if self.open(path, phase, ticks) {
            return Some(0);
        }
        let next = self.0.partition_point(|&(_, to)| to <= phase);
        let (before, after) = self.0.split_at(next);
        let rest = after.iter().map(|&(_, to)| (to, to.saturating_sub(phase)));
        let round = (before
            .iter()
            .chain(after.first())
            .filter(|_| path.repeats()))
        .map(|&(_, to)| (to, path.ticks() - phase + to));
        rest.chain(round)
            .filter(|&(end, _)| end < u64::MAX)
            .find(|&(end, _)| self.open(path, path.phase(end), ticks))
            .map(|(_, wait)| wait)
    }
}

#[cfg(test)]
mod tests {
    use oag_core::math::{Quat, Vec3};
    use oag_core::rng::Rng;
    use oag_physics::collide::moving::Keys;

    use super::*;

    const STEP: u64 = 6;
    const LEAST: u64 = 18;

    fn path(ticks: u64, repeats: bool) -> Path {
        Path::new(Keys {
            at: Vec3::ZERO,
            turn: Quat::IDENTITY,
            moves: Vec::new(),
            turns: Vec::new(),
            seconds: ticks as f32 / 60.0,
            repeats,
        })
    }

    /// Looked up in the stretches, a gate is open, and opens, when a walk over every tick says so.
    #[test]
    fn the_stretches_say_what_a_walk_over_every_tick_says() {
        let mut rng = Rng::new(11);
        let (mut waits, mut backs) = ([0; 3], 0);
        for case in 0..400 {
            let path = path(1 + u64::from(rng.next_u32() % 200), case % 2 == 0);
            let mut shut = false;
            let looks: Vec<bool> = (0..=path.ticks().div_ceil(STEP))
                .map(|_| {
                    shut ^= rng.next_u32() % 5 == 0;
                    shut
                })
                .collect();
            let gate = Shut::of(&looks, STEP, &path, LEAST);
            let is_shut = |elapsed: u64| match path.phase(elapsed) {
                end if end == path.ticks() => looks[looks.len() - 1],
                phase => looks[(phase / STEP) as usize],
            };
            for phase in 0..path.ticks() + u64::from(!path.repeats()) {
                let ticks = LEAST + u64::from(rng.next_u32() % 60);
                let open = |from: u64| (from..=from + ticks).all(|tick| !is_shut(tick));
                assert_eq!(
                    gate.open(&path, phase, ticks),
                    open(phase),
                    "{looks:?} {phase}"
                );
                let opens = (0..=path.ticks() + ticks).find(|wait| open(phase + wait));
                assert_eq!(
                    gate.opens(&path, phase, ticks),
                    opens,
                    "{looks:?} at {phase} of {} for {ticks}",
                    path.ticks()
                );
                if !path.repeats() {
                    let back = gate.backwards(&path);
                    // Counted from the last key, and standing on the first one at the end.
                    let is_shut = |gone: u64| is_shut(path.ticks().saturating_sub(gone));
                    let open = |from: u64| (from..=from + ticks).all(|tick| !is_shut(tick));
                    let opens = (0..=path.ticks() + ticks).find(|wait| open(phase + wait));
                    assert_eq!(back.opens(&path, phase, ticks), opens, "{looks:?} back");
                    backs += u32::from(opens.is_some_and(|wait| wait > 0));
                }
                waits[opens.map_or(0, |wait| 1 + usize::from(wait > 0))] += 1;
            }
        }
        assert!(waits.iter().all(|&seen| seen > 1000), "{waits:?}");
        assert!(backs > 1000, "{backs}");
    }
}
