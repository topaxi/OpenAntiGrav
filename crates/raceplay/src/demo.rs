//! An attract demo's race: the same race a player would have, with nobody in it.
//!
//! The simulation already has the pieces. `World::controllers` says who is a person, and
//! `World::primary_slot` falls back to slot 0 for a race with no person in it, which is the slot a
//! full-screen HUD and a single camera follow. That slot is stepped by the player step whatever its
//! controller says, so the operator's autopilot is what flies it
//! ([`RaceSim::set_autopilot`](crate::RaceSim::set_autopilot)); every other slot is an opponent.

use oag_gameplay::{Controller, MAX_PLAYERS};

use crate::Race;

impl Race {
    /// Every slot's controller is the AI, and slot 0 (what [`oag_gameplay::World::primary_slot`]
    /// falls back to) is flown as `craft` says: on the autopilot, or as a plain opponent
    /// ([`Controller::Watched`]) that the opponent step drives. Before the first tick: the
    /// controllers are in the state hash.
    pub fn fly_camera_craft_as(&mut self, craft: oag_title::demo::CameraCraft) {
        self.core.sim.world.controllers = [Controller::Ai; MAX_PLAYERS];
        match craft {
            oag_title::demo::CameraCraft::Autopilot => self.core.sim.set_autopilot(true),
            oag_title::demo::CameraCraft::Opponent => {
                self.core.sim.set_autopilot(false);
                self.core.sim.world.controllers[0] = Controller::Watched;
            }
        }
    }

    /// Takes the race from the person who would have flown it: every slot's controller is the AI
    /// and the camera slot is autopiloted. Call it after [`Race::start`] and before the first tick;
    /// the controllers are in the state hash, so a race handed over later than that would not
    /// reproduce.
    ///
    /// The title's demo rules that reach the simulation are laid over the race too: the
    /// opponents' weapon-use odds are multiplied by [`oag_title::demo::Rules::ai_weapon_use`]
    /// (`oag_ai::weapon_ai::Law::use_scale`), and an impact shakes the camera only if
    /// [`oag_title::demo::Rules::camera_shake`] says so; the announcer voices a perfect lap or a new lap record only if
    /// [`oag_title::demo::Rules::lap_voices`] says so. A title whose demo watches through the
    /// spectator director gets it from the first tick when the circuit authors stations for it
    /// ([`crate::finish_camera`]); without, the chase camera stays.
    ///
    /// Not a recorded controller change ([`Race::set_controller`] writes one): a demo records
    /// nothing.
    pub fn fly_as_demo(&mut self, demo: &oag_title::demo::Demo) {
        self.fly_camera_craft_as(demo.rules.camera_craft.value);
        self.core.sim.fire_terms.use_scale = demo.rules.ai_weapon_use.value;
        #[cfg(feature = "view")]
        {
            self.view.camera_shake_on = demo.rules.camera_shake.value;
            self.view.lap_voices_on = demo.rules.lap_voices.value;
        }
        #[cfg(feature = "view")]
        if demo.camera.value == oag_title::demo::Camera::Spectator
            && let Some(director) = &mut self.view.rig.director
        {
            director.reseed(self.core.sim.race_seed);
            self.view.spectates_from_start = true;
        }
        #[cfg(feature = "view")]
        if demo.camera.value == oag_title::demo::Camera::Spectator
            && !self
                .view
                .rig
                .director
                .as_ref()
                .is_some_and(|d| d.has_nodes())
        {
            self.view.demo_follow = Some(crate::demo_follow::DemoFollow::new(
                demo.chase_cycle_ticks(),
                self.core.player_slot(),
                self.core.sim.race_seed,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use oag_core::math::Vec3;
    use oag_race::Mode;

    use crate::{Race, SimSetup};

    #[test]
    fn a_demo_has_no_person_and_every_craft_is_flown_by_the_ai() {
        let mut race = Race::start(
            SimSetup::headless(Mode::SingleRace, 1),
            crate::ViewSetup::headless(),
            crate::extensions::Prepared::default(),
        );
        assert_eq!(
            race.core.sim.world.human_slots().count(),
            1,
            "the default grid has a person"
        );
        race.fly_as_demo(&oag_title::demo::Demo::PULSE);
        assert_eq!(race.core.sim.world.human_slots().count(), 0);
        let camera_slot = race.core.sim.world.primary_slot();
        assert!(
            race.core.sim.flown_for_the_player(camera_slot),
            "the camera slot is stepped as a player and nobody holds its pad: the autopilot must"
        );
        for slot in 0..usize::from(race.core.sim.world.ship_count) {
            assert!(
                slot == camera_slot || !race.core.sim.world.person_flown(slot),
                "slot {slot} is flown by a person"
            );
        }
    }

    #[test]
    fn a_demo_rule_switches_the_camera_craft_from_the_autopilot_to_an_opponent() {
        let start = || {
            Race::start(
                SimSetup::headless(Mode::SingleRace, 1),
                crate::ViewSetup::headless(),
                crate::extensions::Prepared::default(),
            )
        };
        let mut as_opponent = oag_title::demo::Demo::PULSE;
        as_opponent.rules.camera_craft =
            oag_title::pre_race::Sourced::chosen(oag_title::demo::CameraCraft::Opponent);
        let mut race = start();
        race.fly_as_demo(&as_opponent);
        let world = &race.core.sim.world;
        assert_eq!(
            world.primary_slot(),
            0,
            "the camera and HUD still follow slot 0"
        );
        assert!(!world.person_flown(0), "the opponent step flies it");
        assert!(!race.core.sim.flown_for_the_player(0), "no autopilot");
        let mut plain = start();
        plain.fly_as_demo(&oag_title::demo::Demo::PULSE);
        assert!(
            plain.core.sim.world.person_flown(0),
            "the default is unchanged"
        );
        assert!(plain.core.sim.flown_for_the_player(0));
        race.tick(&oag_gameplay::PlayerInputs::none());
    }

    #[cfg(feature = "view")]
    #[test]
    fn a_demo_is_watched_through_the_spectator_director_from_its_first_tick() {
        use crate::finish_camera::{FinishCamera, SPECTATOR_SEED, ViewMode};
        let station = |x: f32| oag_mesh::camera::destroy::Station {
            eye: Vec3::new(x, 30.0, 0.0),
            aim: Vec3::new(x - 390.0, 0.0, 0.0),
        };
        let mut race = Race::start(
            SimSetup::headless(Mode::SingleRace, 1),
            crate::ViewSetup::headless(),
            crate::extensions::Prepared::default(),
        );
        race.view.rig.director = Some(Box::new(FinishCamera::new(
            vec![station(400.0), station(1400.0)],
            0.5,
            SPECTATOR_SEED,
        )));
        race.tick(&oag_gameplay::PlayerInputs::default());
        assert_eq!(race.spectator_mode(), None, "a race has no director yet");
        race.fly_as_demo(&oag_title::demo::Demo::PULSE);
        race.tick(&oag_gameplay::PlayerInputs::default());
        assert_eq!(
            race.spectator_mode(),
            Some(ViewMode::Track),
            "the director starts in the constructor's mode, on the first tick, with no finish"
        );
        let mut chase = Race::start(
            SimSetup::headless(Mode::SingleRace, 1),
            crate::ViewSetup::headless(),
            crate::extensions::Prepared::default(),
        );
        let mut director = FinishCamera::new(vec![station(400.0)], 0.5, SPECTATOR_SEED);
        director.reseed(1);
        chase.view.rig.director = Some(Box::new(director));
        let mut other = oag_title::demo::Demo::PULSE;
        other.camera = oag_title::pre_race::Sourced::chosen(oag_title::demo::Camera::Chase);
        chase.fly_as_demo(&other);
        chase.tick(&oag_gameplay::PlayerInputs::default());
        assert_eq!(chase.spectator_mode(), None, "the chase camera stays");
    }

    #[cfg(feature = "view")]
    #[test]
    fn a_demo_camera_does_not_shake_and_a_race_camera_does() {
        let mut race = Race::start(
            SimSetup::headless(Mode::SingleRace, 1),
            crate::ViewSetup::headless(),
            crate::extensions::Prepared::default(),
        );
        race.force_shake(1.0);
        assert!(race.view.rig.shake.active());
        race.fly_as_demo(&oag_title::demo::Demo::PULSE);
        race.force_shake(1.0);
        race.tick(&oag_gameplay::PlayerInputs::default());
        assert!(!race.view.rig.shake.active());
    }

    #[test]
    fn a_demo_doubles_the_opponents_weapon_use_and_a_race_does_not() {
        let mut race = Race::start(
            SimSetup::headless(Mode::SingleRace, 1),
            crate::ViewSetup::headless(),
            crate::extensions::Prepared::default(),
        );
        assert_eq!(race.core.sim.fire_terms.use_scale, 1.0);
        race.fly_as_demo(&oag_title::demo::Demo::PULSE);
        assert_eq!(race.core.sim.fire_terms.use_scale, 2.0);
    }
}
