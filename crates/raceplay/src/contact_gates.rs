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
use oag_race::Mode;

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
        let _ = (fired, leach, draw);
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
        let _ = (fired, impulse, damaged, draw);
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
    /// [`Self::set_hull_locators`] off each slot's hull, the one its mode flies: what a port that
    /// draws none of the race calls after the load. Returns a line for each hull that would not
    /// read, whose craft then raises no contact cue.
    pub fn load_hull_locators(
        &mut self,
        archives: &mut oag_assets::Archives,
        title: &oag_title::Title,
    ) -> Vec<String> {
        let mut report = Vec::new();
        if title.effect_on(oag_title::Trigger::HitSpark).is_none() {
            return report;
        }
        let mode = self.core.sim.world.mode();
        let locators = self
            .core
            .slot_teams()
            .iter()
            .map(|team| {
                let ships = title.race.ships_for(team);
                let craft = ships.own_craft(mode == Mode::Zone, mode == Mode::Detonator);
                match archives.read_name(&ships.hull_entry_name(team, craft, None)) {
                    Ok(hull) => oag_mesh::locators::collision_fx_locators(&hull)
                        .iter()
                        .map(|anchor| anchor.position)
                        .collect(),
                    Err(e) => {
                        report.push(format!(
                            "{team}: no contact cues, its hull did not read: {e}"
                        ));
                        Vec::new()
                    }
                }
            })
            .collect();
        self.set_hull_locators(title, locators);
        report
    }
}
