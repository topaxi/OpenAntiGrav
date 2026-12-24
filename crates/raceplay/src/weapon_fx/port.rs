//! The weapon effects of a race with no `view`: the stage a port draws, and the tick's own
//! calls into [`super::WeaponStage`].

use oag_core::Rng;
use oag_fx::psys;
use oag_gameplay::MAX_SHIPS;
use oag_weapons::projectile::MAX_PROJECTILES;

use super::{FlaresFrom, Riders, WeaponFacts, WeaponStage, charging_owners};
use crate::handles::EffectHandles;
use crate::{Race, STAGE_SEED, SimRace};

/// What [`Race::set_weapon_effects`] arms: everything a port's weapon effects play from.
#[derive(Debug)]
pub(crate) struct PortWeaponFx {
    stage: psys::Stage,
    rng: Rng,
    handles: EffectHandles,
    facts: WeaponFacts,
    head: [Option<psys::Playing>; MAX_PROJECTILES],
    orbit: [Option<psys::Playing>; MAX_PROJECTILES],
    faded_mine: [Option<psys::Playing>; MAX_PROJECTILES],
    own_hull_hidden: bool,
}

impl Default for PortWeaponFx {
    /// Unarmed: no effect answers any trigger, so the tick plays nothing.
    fn default() -> Self {
        Self {
            stage: psys::Stage::new(),
            rng: Rng::new(STAGE_SEED),
            handles: EffectHandles::default(),
            facts: WeaponFacts {
                plasma_head_unscaled: false,
                bomb_effects: None,
                mine_glow: None,
            },
            head: [None; MAX_PROJECTILES],
            orbit: [None; MAX_PROJECTILES],
            faded_mine: [None; MAX_PROJECTILES],
            own_hull_hidden: false,
        }
    }
}

impl PortWeaponFx {
    pub(super) fn stage(&self) -> &psys::Stage {
        &self.stage
    }

    pub(super) fn handles(
        &self,
    ) -> (
        &[Option<psys::Playing>; MAX_PROJECTILES],
        &[Option<psys::Playing>; MAX_PROJECTILES],
    ) {
        (&self.head, &self.orbit)
    }

    fn weapon_stage(&mut self) -> (WeaponStage<'_>, Riders<'_>) {
        (
            WeaponStage {
                stage: &mut self.stage,
                rng: &mut self.rng,
                handles: &self.handles,
                facts: self.facts,
            },
            Riders {
                head: &mut self.head,
                orbit: &mut self.orbit,
                faded_mine: &mut self.faded_mine,
            },
        )
    }

    pub(crate) fn advance_flares(&mut self, core: &SimRace) {
        let mut muzzles = [None; MAX_SHIPS];
        if self.weapon_stage().0.head_rides_owner() {
            for owner in charging_owners(core) {
                let ship = &core.sim.world.ships[owner];
                muzzles[owner] = ship
                    .muzzle
                    .map(|local| crate::hull_pose::model_matrix_of(ship).transform_point3(local));
            }
        }
        let from = FlaresFrom {
            muzzles,
            own_hull_hidden: self.own_hull_hidden,
        };
        let (mut weapon, riders) = self.weapon_stage();
        weapon.advance_projectile_flares(core, riders, &from);
    }

    pub(crate) fn advance_stage(&mut self, dt: f32) {
        self.stage.advance(dt, &mut self.rng);
    }
}

impl Race {
    /// Arms the weapons' effects of a race with no view: `library` is the effects of the race
    /// (`craft_fx::spark_art` loads every one), `title` the title they are.
    pub fn set_weapon_effects(&mut self, title: &oag_title::Title, library: &psys::Library) {
        let fx = &mut self.fx.weapons;
        fx.handles = EffectHandles::resolve(title, library);
        fx.facts = WeaponFacts {
            plasma_head_unscaled: title.effects.plasma_head_unscaled.is_some(),
            bomb_effects: title.effects.bomb_effects,
            mine_glow: title.effects.mine_glow,
        };
    }

    /// Whether the port's camera hides the player's own hull (a cockpit view).
    pub fn set_own_hull_hidden(&mut self, hidden: bool) {
        self.fx.weapons.own_hull_hidden = hidden;
    }
}
