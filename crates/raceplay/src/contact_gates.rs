//! Which of a hull's `Ship Collision Fx` locators fires, and the `.COLLISIONS` cue it raises.
//!
//! The decision is the race's, so a build without the picture (a console port) raises the cue a
//! drawn race does; `crate::hit_sparks` draws the sparks at the locators returned here (Pulse,
//! PSP: `ShipCollisionFx_Trigger`, `docs/ghidra/functions/psp-pulse-usa/contact-response.md`).
//!
//! # Titles
//!
//! Only a title with a `Trigger::HitSpark` has locators here; Pure inherits Pulse's rule.
//!
//! # Chosen, not measured
//!
//! The picks of a weapon hit come from a generator of this module's own, not the simulation's:
//! the original draws them from the particle system's `Psys_RandIntRange`.
//!
//! Nothing here is `World` state or hashed. It travels with a `RaceSim` snapshot, so a
//! correction replays the gates and the picks the first run had.

use std::sync::Arc;

use oag_core::math::Vec3;
use oag_core::rng::Rng;
use oag_gameplay::cue::{COLLISION_COOLDOWN, Cue, CueEvent};
use oag_title::contact_cue::ContactCues;
use oag_weapons::projectile::WeaponHit;

use crate::hull_pose::model_matrix_of;
use crate::{Race, RaceSim};
use oag_gameplay::MAX_SHIPS;

/// The loop bound `Ship_GatherCollisionFxNodes` collects up to.
pub(crate) const MAX_NODES: usize = 10;

/// Seed for the locator picks of a weapon hit.
const PICKS_SEED: u64 = 0x5_9a_2b_03;

/// The locators one weapon hit fired, at most two.
pub(crate) type Fired = [Option<usize>; 2];

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ContactGates {
    /// Model-space locator positions per slot.
    locators: Arc<[Vec<Vec3>]>,
    /// Seconds before each slot's locator may fire again.
    cooldown: [[f32; MAX_NODES]; MAX_SHIPS],
    picks: Rng,
    /// Whether a frictionless record throws too (`oag_title::Title::floor_contact_sparks`).
    floor_throws: bool,
}

impl ContactGates {
    pub(crate) fn new(locators: Vec<Vec<Vec3>>, floor_throws: bool) -> Self {
        let locators = locators
            .into_iter()
            .map(|mut nodes| {
                nodes.truncate(MAX_NODES);
                nodes
            })
            .collect();
        Self {
            locators,
            cooldown: [[0.0; MAX_NODES]; MAX_SHIPS],
            picks: Rng::new(PICKS_SEED),
            floor_throws,
        }
    }

    pub(crate) fn floor_throws(&self) -> bool {
        self.floor_throws
    }
}

impl RaceSim {
    /// Counts the locators' gates down, once a tick.
    pub(crate) fn advance_contact_gates(&mut self) {
        let dt = self.dt;
        for slot in &mut self.contact_gates.cooldown {
            for left in slot {
                *left = (*left - dt).max(0.0);
            }
        }
    }

    /// `ShipCollisionFx_Trigger` on one locator: its 0.8 s gate (`instance + 100`) opens the cue
    /// and the spark together. Returns whether it fired.
    pub(crate) fn fire_contact_gate(&mut self, slot: usize, node: usize) -> bool {
        let left = &mut self.contact_gates.cooldown[slot][node];
        if *left > 0.0 {
            return false;
        }
        *left = COLLISION_COOLDOWN;
        if self.contact_cues == ContactCues::Rearmed {
            self.cues.push(CueEvent::new(Cue::Collision, slot));
        }
        true
    }

    /// A craft-to-craft, cage or floor contact on `slot` at `point`: `Ship_DispatchCollisionFx`
    /// fires the locator nearest it, and nothing for a craft out of the world or shielded.
    /// Returns the locator that fired.
    pub(crate) fn fire_contact_locator(&mut self, slot: usize, point: Vec3) -> Option<usize> {
        let ship = &self.world.ships[slot];
        if !ship.in_world() || ship.physics.shield_pickup_timer > 0.0 {
            return None;
        }
        let model = model_matrix_of(ship);
        let node = self
            .contact_gates
            .locators
            .get(slot)?
            .iter()
            .map(|position| model.transform_point3(*position))
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            })
            .map(|(node, _)| node)?;
        self.fire_contact_gate(slot, node).then_some(node)
    }

    /// `Ship_Damage`'s weapon branch for every slot `hits` says a hit landed on: two locator
    /// picks each, the second only where it differs. A slot with no locators draws no picks.
    pub(crate) fn fire_hit_locators(&mut self, hits: &[WeaponHit]) -> [Fired; MAX_SHIPS] {
        let mut fired = [Fired::default(); MAX_SHIPS];
        for (slot, hit) in hits.iter().enumerate().take(MAX_SHIPS) {
            let nodes = self.contact_gates.locators.get(slot).map_or(0, Vec::len);
            if !hit.landed || nodes == 0 {
                continue;
            }
            let picks = &mut self.contact_gates.picks;
            let first = picks.below(nodes as u32) as usize;
            let second = picks.below(nodes as u32) as usize;
            let picked = [Some(first), (second != first).then_some(second)];
            for (out, node) in fired[slot].iter_mut().zip(picked) {
                *out = node.filter(|&node| self.fire_contact_gate(slot, node));
            }
        }
        fired
    }
}

/// The race's half of each spark: the gates always run, a replayed tick's too, so a correction
/// leaves them as a race that never rewound; the cues it raises are dropped with the rest. `draw`
/// is whether this call also draws.
impl Race {
    /// [`RaceSim::fire_hit_locators`] and the struck hulls' sparks. A replayed tick draws no
    /// spark at a locator: its predicted run already did, and the rewind reopened the gate. The
    /// rest of the hit's picture follows `draw`.
    pub(crate) fn hit_sparks(&mut self, hits: &[WeaponHit], leach: bool, draw: bool) {
        let fired = self.core.sim.fire_hit_locators(hits);
        #[cfg(feature = "view")]
        if draw {
            let shown = if self.draws() {
                fired
            } else {
                [Fired::default(); MAX_SHIPS]
            };
            crate::stage::stage!(self).throw_hit_sparks(&self.core, hits, &shown, leach);
        }
        #[cfg(not(feature = "view"))]
        {
            #[cfg(feature = "camera")]
            if draw {
                self.shake_on_hits(hits);
            }
            if draw && self.draws() {
                self.fx
                    .weapons
                    .throw_hit_sparks(&self.core, hits, &fired, leach);
            }
        }
    }

    /// A craft-to-craft contact on `slot` at `point`.
    pub(crate) fn contact_spark(
        &mut self,
        slot: usize,
        point: Vec3,
        impulse: f32,
        damaged: bool,
        draw: bool,
    ) {
        let fired = self.core.sim.fire_contact_locator(slot, point);
        #[cfg(feature = "view")]
        if draw && let Some(node) = fired {
            crate::stage::stage!(self).draw_contact_spark(&self.core, slot, node, impulse, damaged);
        }
        #[cfg(not(feature = "view"))]
        if draw && let Some(node) = fired {
            self.fx
                .weapons
                .throw_contact_spark(&self.core, (slot, node), impulse, damaged);
        }
    }

    /// The collision cage's contacts on `slot` this tick, each through the ring loop's dispatch
    /// with `damaged` clear: the cage's record carries friction `0`. Nothing is charged: the
    /// damage call is the friction test's.
    pub(crate) fn cage_sparks(
        &mut self,
        slot: usize,
        response: &oag_physics::cage::CageResponse,
        draw: bool,
    ) {
        #[cfg(feature = "view")]
        let before = self.view.hit_sparks_started();
        for contact in &response.resolved[..response.contacts as usize] {
            self.contact_spark(slot, contact.point, contact.impulse, false, draw);
        }
        #[cfg(feature = "view")]
        self.view.note_cage_sparks(before);
    }

    /// The frictionless records (`Floor`, `Mag Floor`) of `slot`'s wall pass this tick, on a title
    /// that throws them, each with `damaged` clear: their combined friction is `0.0`
    /// (`contact-response.md`, "A hard landing does not fire it"). Nothing moves: the records are
    /// already resolved.
    pub(crate) fn floor_sparks(
        &mut self,
        slot: usize,
        wall: &oag_physics::wall::WallResponse,
        draw: bool,
    ) {
        if !self.core.sim.contact_gates.floor_throws() {
            return;
        }
        let records = (wall.floor_contacts as usize).min(wall.frictionless.len());
        #[cfg(feature = "view")]
        let before = self.view.hit_sparks_started();
        for record in &wall.frictionless[..records] {
            #[cfg(feature = "view")]
            if draw {
                self.view.note_floor_record(slot);
            }
            self.contact_spark(slot, record.point, record.impulse, false, draw);
        }
        #[cfg(feature = "view")]
        self.view.note_floor_sparks(before);
    }
}

impl Race {
    /// What an absorb shows and sounds on `slot`, for the absorb itself and for
    /// [`Race::force_absorb`].
    pub(crate) fn absorb_feedback(&mut self, slot: usize) {
        // The absorb handler (`FUN_08844ec4`) ends on
        // `Ship_PlayAbsorbFeedback` (`0x08840640`) unless the mode is an
        // Eliminator, which returned above: the `ABSORB` cue, then the
        // `WO_WEAPON_ABSORB` burst staggered over the hull's locators.
        // See `race::absorb` and `docs/ghidra/functions/psp-pulse-usa/shield.md`.
        self.core.sim.cues.push(oag_gameplay::cue::CueEvent::new(
            oag_gameplay::cue::Cue::Absorb,
            slot,
        ));
        #[cfg(feature = "view")]
        self.view.play_absorb_feedback(slot, true);
        #[cfg(all(feature = "fx", not(feature = "view")))]
        if !self.quiet {
            self.fx.weapons.schedule_absorb(slot);
        }
        #[cfg(all(feature = "fx", not(feature = "view")))]
        if let Some(window) = self.fx.absorb.get_mut(slot).filter(|_| !self.quiet) {
            window.start();
        }
    }

    /// Plays the absorb's feedback on `slot` without a weapon or a press, for `--force-absorb`:
    /// no energy moves. A verification aid and nothing else.
    pub fn force_absorb(&mut self, slot: usize) {
        self.absorb_feedback(slot);
    }

    /// Lands a weapon hit on `slot` without a weapon, for `--force-hit`: the
    /// same calls a real one makes, on the shield the craft has now. A running
    /// Shield swallows it, so the shell flashes and no sparks are thrown. A
    /// verification aid and nothing else.
    pub fn force_weapon_hit(&mut self, slot: usize) {
        let shielded = self
            .core
            .sim
            .world
            .ships
            .get(slot)
            .is_some_and(|ship| ship.physics.shield_pickup_timer > 0.0);
        if shielded {
            self.shield_hit(slot);
            return;
        }
        let mut hits = [oag_weapons::projectile::WeaponHit::default(); MAX_SHIPS];
        if let Some(hit) = hits.get_mut(slot) {
            hit.landed = true;
        }
        self.hit_sparks(&hits, false, true);
    }

    /// Hands the race each slot's `Ship Collision Fx` locator positions, in the hull's model space
    /// (`oag_mesh::locators::collision_fx_locators`), so it raises their contact cues. A title
    /// whose hit sparks are unread gets none. A drawn race has them from its liveries; without
    /// them a race raises no contact cue.
    pub fn set_hull_locators(&mut self, title: &oag_title::Title, locators: Vec<Vec<Vec3>>) {
        let locators = match title.effect_on(oag_title::Trigger::HitSpark) {
            Some(_) => locators,
            None => Vec::new(),
        };
        self.core.sim.contact_gates = ContactGates::new(locators, title.floor_contact_sparks);
    }
}

impl Race {
    /// The locator positions in one hull's `.vex`, what [`Self::set_hull_locators`] takes per
    /// slot. A port that draws none of the race reads each slot's hull and hands these over.
    #[must_use]
    pub fn hull_locators(hull: &[u8]) -> Vec<Vec3> {
        oag_mesh::locators::collision_fx_locators(hull)
            .iter()
            .map(|anchor| anchor.position)
            .collect()
    }
}

impl crate::RaceSim {
    /// Puts a locked LeachBeam from `owner` on `target` into the world, off the
    /// race's own weapon table: a verification aid (`--force-leach-lock`, and
    /// the disc-backed tests), and nothing the game itself calls. A slot that
    /// is not racing is left alone, as [`RaceSim::force_destroy`] leaves one, and
    /// so is a title that authors no LeachBeam; both answer `false`.
    pub fn force_leach_lock(&mut self, owner: u8, target: u8) -> bool {
        if !self.world.ships[usize::from(owner)].in_world()
            || !self.world.ships[usize::from(target)].in_world()
        {
            return false;
        }
        let Some(stats) = self
            .weapons
            .as_deref()
            .and_then(oag_tables::weapons::WeaponStats::leach_beam)
        else {
            return false;
        };
        let beam = self.locked_leach_beam(owner, target, &stats);
        self.arm_leach_beam(beam)
    }
}
