//! The learned speed plans as bytes, so a port learns them on the machine that builds its
//! data. The same plans: [`SimRace::import_speed_plans`] puts them where
//! [`SimRace::ensure_speed_plans`] would have, and refuses bytes learned from another grid.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::*;
use crate::SimRace;

#[derive(Serialize, Deserialize)]
struct Baked {
    /// The state hash of the race the plans were learned on.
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

impl SimRace {
    /// Learns the plans if the race has not yet, and writes them out. For a race that has not
    /// ticked.
    ///
    /// # Errors
    ///
    /// The plans' reference hull being none of the grid's.
    pub fn export_speed_plans(&mut self) -> Result<Vec<u8>, String> {
        let stamp = self.sim.state_hash();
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
        if baked.stamp != self.sim.state_hash() || baked.route_plans.len() != self.sim.routes.len()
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
