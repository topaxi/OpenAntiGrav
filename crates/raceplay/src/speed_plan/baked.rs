//! The learned speed plans as bytes, so a port learns them on the machine that builds its
//! data. The same plans: [`SimRace::import_speed_plans`] puts them where
//! [`SimRace::ensure_speed_plans`] would have, and refuses bytes learned from another grid or
//! bytes a reader could not index safely.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::*;
use crate::SimRace;

#[derive(Serialize, Deserialize)]
struct Baked {
    /// The state hash of the race the plans were learned on, shield pools aside
    /// ([`stamp`]).
    stamp: u64,
    speed_plan: Option<oag_ai::SpeedPlan>,
    /// The grid slot whose handling the plans were learned for.
    reference: Option<u8>,
    hulls: Vec<BakedHull>,
    ship_plan: [Option<u8>; oag_gameplay::MAX_SHIPS],
    meter_plan: [Option<MeterPlans>; oag_gameplay::MAX_SHIPS],
    route_plans: Vec<Option<oag_ai::SpeedPlan>>,
    steps: PlanSteps,
}

#[derive(Serialize, Deserialize)]
struct BakedHull {
    ring: Option<oag_ai::SpeedPlan>,
    routes: Vec<Option<oag_ai::SpeedPlan>>,
    route_steps: Vec<u64>,
}

/// The race's state hash with every craft's shield pool set aside. The pool is the one thing
/// the difficulty changes on the grid, and the learning never comes near emptying it: the
/// plans are the same at every rung (`docs/gameplay/ai.md`, "The speed plan").
///
/// The clocks a craft is put back by are learned with and are no part of the state, so they are
/// hashed in where they are not Pulse's: the plans stored for a race on Pulse's stay good.
fn stamp(sim: &RaceSim) -> u64 {
    let mut sim = sim.clone();
    for ship in &mut sim.world.ships {
        ship.physics.shield = 0.0;
        ship.handling.dimensions.shield = 0.0;
    }
    let state = sim.state_hash();
    if sim.reset_triggers == oag_race::recovery::ResetTriggers::PULSE {
        return state;
    }
    let mut hasher = oag_core::hash::StateHasher::new();
    hasher.write_u64(state);
    for byte in format!("{:?}", sim.reset_triggers).bytes() {
        hasher.write_u8(byte);
    }
    hasher.finish()
}

impl Baked {
    /// Whether every index and table in here fits a grid of `ship_count` craft and a circuit
    /// with `routes` forks' ways. The bytes are read from a file.
    fn fits(&self, ship_count: u8, routes: usize) -> bool {
        let sound = |plan: &Option<oag_ai::SpeedPlan>| {
            plan.as_ref().is_none_or(oag_ai::SpeedPlan::is_consistent)
        };
        self.route_plans.len() == routes
            && self.reference.is_none_or(|slot| slot < ship_count)
            && sound(&self.speed_plan)
            && self.route_plans.iter().all(sound)
            && self
                .hulls
                .iter()
                .all(|hull| sound(&hull.ring) && hull.routes.iter().all(sound))
    }
}

impl SimRace {
    /// Learns the plans if the race has not yet, and writes them out. For a race that has not
    /// ticked.
    ///
    /// # Errors
    ///
    /// The plans' reference hull being none of the grid's.
    pub fn export_speed_plans(&mut self) -> Result<Vec<u8>, String> {
        let stamp = stamp(&self.sim);
        self.ensure_speed_plans();
        let sim = &self.sim;
        let reference = match sim.plan_reference {
            None => None,
            Some(reference) => Some(
                (0..sim.world.ship_count)
                    .find(|&slot| sim.world.ships[usize::from(slot)].handling == reference)
                    .ok_or("the plans' reference hull is not on the grid")?,
            ),
        };
        let baked = Baked {
            stamp,
            speed_plan: sim.speed_plan.as_deref().cloned(),
            reference,
            hulls: sim
                .hull_plans
                .iter()
                .map(|hull| BakedHull {
                    ring: match &hull.ring {
                        HullRing::Reference => None,
                        HullRing::Own(plan) => Some((**plan).clone()),
                    },
                    routes: hull.routes.clone(),
                    route_steps: hull.route_steps.clone(),
                })
                .collect(),
            ship_plan: sim.ship_plan,
            meter_plan: sim.meter_plan,
            route_plans: sim.routes.iter().map(|route| route.plan.clone()).collect(),
            steps: (*sim.plan_steps).clone(),
        };
        postcard::to_stdvec(&baked).map_err(|e| e.to_string())
    }

    /// Takes plans [`Self::export_speed_plans`] wrote, on a race that has not ticked.
    ///
    /// # Errors
    ///
    /// Bytes that are not such plans, or plans of another race.
    pub fn import_speed_plans(&mut self, bytes: &[u8]) -> Result<(), String> {
        let baked: Baked = postcard::from_bytes(bytes).map_err(|e| e.to_string())?;
        if baked.stamp != stamp(&self.sim)
            || !baked.fits(self.sim.world.ship_count, self.sim.routes.len())
        {
            return Err("the speed plans were learned for another race".to_owned());
        }
        let plan_reference = baked
            .reference
            .map(|slot| self.sim.world.ships[usize::from(slot)].handling);
        let hull_plans: Vec<HullPlans> = baked
            .hulls
            .into_iter()
            .map(|hull| HullPlans {
                ring: hull
                    .ring
                    .map_or(HullRing::Reference, |plan| HullRing::Own(Box::new(plan))),
                routes: hull.routes,
                route_steps: hull.route_steps,
            })
            .collect();
        self.sim.adopt_plans(LearnedPlans {
            speed_plan: baked.speed_plan.map(Arc::new),
            plan_reference,
            hull_plans: hull_plans.into(),
            ship_plan: baked.ship_plan,
            meter_plan: baked.meter_plan,
            route_plans: baked.route_plans,
            plan_steps: Arc::new(baked.steps),
        });
        Ok(())
    }
}
