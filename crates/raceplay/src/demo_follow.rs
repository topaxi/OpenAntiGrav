//! An attract demo's chase camera, moving between craft.
//!
//! Where the circuit authors no stations the spectator director has nothing to sit on
//! ([`crate::finish_camera`]), and the demo's camera would stay on the camera slot for its whole
//! run. The chase camera then follows the director's own subject law (`draw_subject`: the player's
//! craft, unless it was the last, else a random live craft) every
//! [`oag_title::demo::Demo::chase_cycle_seconds`], and leaves a craft the tick it stops racing.
//! View-side: the simulation, the seat and the state hash are untouched.

use oag_core::rng::Rng;
use oag_gameplay::MAX_SHIPS;

use crate::finish_camera::{Subject, draw_subject};
use crate::{Race, RaceSim, SimRace};

/// The cycle's state, armed by [`Race::fly_as_demo`].
#[derive(Debug, Clone)]
pub(super) struct DemoFollow {
    period: u32,
    since: u32,
    slot: usize,
    previous: Option<usize>,
    rng: Rng,
    cuts: u32,
}

impl DemoFollow {
    pub(super) fn new(period_ticks: u32, slot: usize, seed: u64) -> Self {
        Self {
            period: period_ticks.max(1),
            since: 0,
            slot,
            previous: None,
            rng: Rng::new(seed ^ crate::finish_camera::SPECTATOR_SEED),
            cuts: 0,
        }
    }
}

impl RaceSim {
    /// The craft a demo's chase camera may follow: racing, not exploding or out of the race.
    pub(super) fn followable_subjects(&self) -> Vec<Subject> {
        (0..usize::from(self.world.ship_count))
            .filter(|&slot| {
                let ship = &self.world.ships[slot];
                ship.active && ship.physics.craft_state == oag_physics::CraftState::Racing
            })
            .map(|slot| {
                let body = &self.world.ships[slot].physics.body;
                Subject {
                    slot,
                    position: body.position,
                    orientation: body.orientation,
                }
            })
            .collect()
    }
}

impl Race {
    /// The craft an attract demo's picture follows: the spectator director's drawn craft where
    /// it runs, else the chase camera's cycled one. `None` where the demo's camera stays on the
    /// camera slot.
    #[must_use]
    pub fn demo_camera_craft(&self) -> Option<usize> {
        if self.view.spectates_from_start {
            return self
                .view
                .rig
                .director
                .as_ref()
                .and_then(|director| director.drawn_slot());
        }
        self.view.demo_follow.as_ref().map(|follow| follow.slot)
    }
}

impl crate::RaceView {
    /// The slot the player's own camera follows: the demo's cycled craft, else the seat.
    pub(super) fn chase_slot(&self, core: &SimRace) -> usize {
        self.demo_follow
            .as_ref()
            .map_or_else(|| core.player_slot(), |follow| follow.slot)
    }

    /// How many cuts the cycle has made, for [`Self::camera_cuts`].
    pub(super) fn demo_follow_cuts(&self) -> u32 {
        self.demo_follow.as_ref().map_or(0, |follow| follow.cuts)
    }

    /// One tick of the cycle, before the camera advances. Leaves a craft the tick it stops being
    /// followable, and otherwise cuts when the period is up. A further window's craft that stops
    /// racing is dealt another ([`Self::redeal_wrecked_windows`]).
    pub(super) fn advance_demo_follow(&mut self, core: &SimRace) {
        if self.demo_follow.is_none() {
            return;
        }
        let live = core.sim.followable_subjects();
        self.redeal_wrecked_windows(core, &live);
        let seated = self.window_seats(core);
        let candidates: Vec<Subject> = live
            .iter()
            .copied()
            .filter(|subject| !seated.contains(&subject.slot))
            .collect();
        let player = core.player_slot();
        let Some(follow) = self.demo_follow.as_mut() else {
            return;
        };
        follow.since += 1;
        let gone = candidates.iter().all(|subject| subject.slot != follow.slot);
        if (follow.since < follow.period && !gone) || candidates.is_empty() {
            return;
        }
        follow.since = 0;
        let next = draw_subject(&mut follow.rng, &candidates, player, Some(follow.slot));
        if next == follow.slot {
            return;
        }
        follow.previous = Some(follow.slot);
        follow.slot = next;
        follow.cuts = follow.cuts.wrapping_add(1);
        self.rig.chase = crate::Chase::snapped(self.followed(core, next), &self.rig.params);
    }

    /// The craft each further window's seat holds (window 1 is the player's own view).
    fn window_seats(&self, core: &SimRace) -> Vec<usize> {
        let player = core.player_slot();
        self.viewpoints
            .windows
            .iter()
            .flat_map(|window| window.seats.iter().copied())
            .filter(|&slot| slot != player)
            .collect()
    }

    /// Gives a further window whose craft stopped racing another live craft nobody else shows.
    fn redeal_wrecked_windows(&mut self, core: &SimRace, live: &[Subject]) {
        let player = core.player_slot();
        let shown = self.demo_follow.as_ref().map(|follow| follow.slot);
        let fielded = self.viewport_count().min(MAX_SHIPS);
        let mut taken: Vec<usize> = self.window_seats(core);
        taken.extend(shown);
        taken.push(player);
        for window in 0..self.viewpoints.windows.len() {
            for seat in 0..self.viewpoints.windows[window].seats.len() {
                let slot = self.viewpoints.windows[window].seats[seat];
                if slot == player || live.iter().any(|subject| subject.slot == slot) {
                    continue;
                }
                let spare = live
                    .iter()
                    .map(|subject| subject.slot)
                    .find(|&other| other < fielded && !taken.contains(&other));
                if let Some(spare) = spare {
                    self.viewpoints.windows[window].seats[seat] = spare;
                    taken.push(spare);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
