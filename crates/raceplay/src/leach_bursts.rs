//! A LeachBeam's three one-shot effects: the launch at the muzzle, the hit on each craft and the
//! break on the strip.
//!
//! `LeachBeam_Update` (`0x811e9984` on 2048, `0x0136a490` on Omega) looks at its broken and
//! expired flags in the held state alone, so a beam cut while its ball still flies goes on to
//! both hits and then breaks. The simulation retires a cut beam before that, so each beam is
//! followed here by a copy of its own. Addresses and confidence:
//! `docs/ghidra/functions/vita-2048-eu-v104/leach-balls.md`, "The launch, the hits and the break".

use oag_core::math::Vec3;
use oag_fx::leach_strip::{BALL_SECONDS, REVEAL_SECONDS};
use oag_fx::psys::Playing;
use oag_title::Trigger;
use oag_weapons::projectile::leach_beam::{Beam, Kind, trip};

use super::{Race, SimRace};

/// What a beam raises next, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    Launch,
    HitTarget,
    HitShooter,
    Break,
    /// All raised; the beam is followed until the simulation retires it.
    Nothing,
}

/// One locked beam, followed until it has broken and left the pool.
#[derive(Debug, Clone, Copy)]
struct Followed {
    /// The pool entry it is in, `None` once the simulation has retired it.
    entry: Option<usize>,
    beam: Beam,
    /// The drain trip's fraction when the beam was last seen: where it breaks.
    drain: f32,
    next: Next,
}

impl Followed {
    /// The event due now, if any; a beam raises at most one a tick.
    fn due(&mut self) -> Option<Next> {
        let cut = self.entry.is_none() || self.beam.disconnected_at.is_some();
        let (due, then) = match self.next {
            Next::Launch => (true, Next::HitTarget),
            Next::HitTarget => (self.beam.age >= BALL_SECONDS, Next::HitShooter),
            Next::HitShooter => (self.beam.age >= BALL_SECONDS + REVEAL_SECONDS, Next::Break),
            Next::Break => (cut, Next::Nothing),
            Next::Nothing => (false, Next::Nothing),
        };
        let now = self.next;
        due.then(|| {
            self.next = then;
            now
        })
    }

    fn done(&self) -> bool {
        self.next == Next::Nothing && self.entry.is_none()
    }
}

/// What a burst rides while its emitters run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ride {
    /// The held ball's place.
    Muzzle,
    /// The craft's body.
    Body,
}

#[derive(Debug, Clone, Copy)]
struct Riding {
    slot: usize,
    ride: Ride,
    playing: Playing,
}

/// Every beam followed and every burst still riding a craft.
#[derive(Debug, Clone, Default)]
pub(crate) struct Bursts {
    followed: Vec<Followed>,
    riding: Vec<Riding>,
    /// How many launches, hits and breaks were raised, for tests.
    raised: [u32; 3],
}

impl Bursts {
    /// Matches the pool against the beams followed: a beam that is new in its entry is taken on,
    /// and one the simulation dropped keeps its own clock.
    fn meet_the_pool(&mut self, pool: &[Option<Beam>], dt: f32) {
        let mut fresh: Vec<bool> = pool
            .iter()
            .map(|beam| beam.is_some_and(|beam| beam.kind == Kind::Locked))
            .collect();
        for followed in &mut self.followed {
            let live = followed.entry.and_then(|entry| {
                let same = pool[entry].filter(|beam| {
                    fresh[entry]
                        && (beam.owner, beam.target) == (followed.beam.owner, followed.beam.target)
                        && beam.age >= followed.beam.age
                })?;
                fresh[entry] = false;
                Some(same)
            });
            match live {
                Some(beam) => followed.beam = beam,
                None => {
                    followed.entry = None;
                    followed.beam.age += dt;
                }
            }
        }
        for (entry, beam) in pool.iter().enumerate() {
            if let (true, Some(beam)) = (fresh[entry], *beam) {
                self.followed.push(Followed {
                    entry: Some(entry),
                    beam,
                    drain: 0.0,
                    next: Next::Launch,
                });
            }
        }
    }
}

impl Race {
    /// One tick of every beam's launch, hits and break, where the title raises them.
    pub(crate) fn advance_leach_bursts(&mut self) {
        let handles = &self.view.handles;
        if handles.get(Trigger::LeachbeamLaunch).is_none()
            && handles.get(Trigger::LeachbeamHitTarget).is_none()
            && handles.get(Trigger::LeachbeamBreak).is_none()
        {
            return;
        }
        let mut bursts = std::mem::take(&mut self.view.leach_bursts);
        bursts.meet_the_pool(&self.core.sim.world.leach_beams, self.core.sim.dt);
        let mut followed = std::mem::take(&mut bursts.followed);
        followed.retain_mut(|beam| {
            if let Some(entry) = beam.entry {
                let period = trip::period(self.core.sim.leach_trip_gap(beam.beam));
                beam.drain = (self.view.leach_ball_elapsed[entry] / period).clamp(0.0, 1.0);
            }
            let (owner, target) = (usize::from(beam.beam.owner), usize::from(beam.beam.target));
            match beam.due() {
                Some(Next::Launch) => self.ride_leach_burst(
                    &mut bursts,
                    Trigger::LeachbeamLaunch,
                    owner,
                    Ride::Muzzle,
                ),
                Some(Next::HitTarget) => self.ride_leach_burst(
                    &mut bursts,
                    Trigger::LeachbeamHitTarget,
                    target,
                    Ride::Body,
                ),
                Some(Next::HitShooter) => self.ride_leach_burst(
                    &mut bursts,
                    Trigger::LeachbeamHitTarget,
                    owner,
                    Ride::Body,
                ),
                Some(Next::Break) => {
                    let at = self.leach_ball_on_strip(beam.beam, beam.drain);
                    let effect = self.view.handles.get(Trigger::LeachbeamBreak);
                    if let (Some(at), Some(effect)) = (at, effect) {
                        self.view.stage.play(effect, at, 1.0);
                        bursts.raised[2] += 1;
                    }
                }
                Some(Next::Nothing) | None => {}
            }
            !beam.done()
        });
        bursts.followed = followed;
        bursts.riding.retain(|riding| {
            let at = self
                .leach_burst_frame(riding.slot, riding.ride)
                .filter(|_| self.view.stage.is_emitting(riding.playing));
            let Some((at, up)) = at else {
                self.view.stage.detach(riding.playing);
                return false;
            };
            self.view.stage.follow(riding.playing, at);
            self.view.stage.orient(riding.playing, up);
            true
        });
        self.view.leach_bursts = bursts;
    }

    fn ride_leach_burst(&mut self, bursts: &mut Bursts, trigger: Trigger, slot: usize, ride: Ride) {
        let Some((at, _)) = self.leach_burst_frame(slot, ride) else {
            return;
        };
        let Some(effect) = self.view.handles.get(trigger).cloned() else {
            return;
        };
        if let Some(playing) = self.view.stage.play_riding(&effect, at, 1.0) {
            bursts.riding.push(Riding {
                slot,
                ride,
                playing,
            });
            bursts.raised[usize::from(ride == Ride::Body)] += 1;
        }
    }

    /// Where a burst riding `slot` is and which way its frame's up points.
    fn leach_burst_frame(&self, slot: usize, ride: Ride) -> Option<(Vec3, Vec3)> {
        let core: &SimRace = &self.core;
        let body = &core.sim.world.ships[slot].physics.body;
        let at = match ride {
            Ride::Muzzle => self.view.held_leach_ball_point(core, slot)?,
            Ride::Body => body.position,
        };
        Some((at, body.up()))
    }

    /// The launches, hits and breaks raised so far, for tests.
    #[doc(hidden)]
    #[must_use]
    pub const fn leach_bursts_for_tests(&self) -> [u32; 3] {
        self.view.leach_bursts.raised
    }

    /// The anchors of the instances playing `trigger`'s effect and its live particles, for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn effect_places_for_tests(&self, trigger: Trigger) -> (Vec<Vec3>, usize) {
        let view = &self.view;
        view.handles.get(trigger).map_or((Vec::new(), 0), |effect| {
            let frames = view.stage.frames_of(effect);
            (
                frames.into_iter().map(|(at, _)| at).collect(),
                view.stage.alive_of_effect(effect),
            )
        })
    }
}

#[cfg(test)]
mod tests;
