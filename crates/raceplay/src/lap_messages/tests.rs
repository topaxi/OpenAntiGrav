use super::*;

fn pulse(stored: Option<u32>) -> LapWatch {
    LapWatch::new(oag_pulse::hud::ART.lap_hud.expect("read"), stored)
}

fn lap(lap: u32, ticks: u32, best: u32) -> LapEdge {
    LapEdge {
        completed: true,
        finished: false,
        lap,
        laps_target: Some(3),
        lap_ticks: Some(ticks),
        best_lap_ticks: Some(best),
    }
}

#[test]
fn a_clean_lap_is_perfect_and_a_scrape_spoils_it() {
    let mut watch = pulse(None);
    assert_eq!(
        watch.observe(false, false, lap(2, 3600, 3600)),
        ["IG_HUD_PLAP"]
    );
    watch.observe(true, false, LapEdge::default());
    assert_eq!(
        watch.observe(false, false, lap(3, 3600, 3600)),
        ["IG_HUD_FIN_LAP"]
    );
}

#[test]
fn a_scrape_before_the_first_crossing_taints_lap_one() {
    let mut watch = pulse(None);
    watch.observe(true, false, LapEdge::default());
    let first = LapEdge {
        completed: false,
        ..lap(1, 0, 0)
    };
    assert!(watch.observe(false, false, first).is_empty());
    assert!(watch.observe(false, false, lap(2, 3600, 3600)).is_empty());
}

#[test]
fn the_final_lap_line_comes_last_and_the_finish_says_nothing() {
    let mut watch = pulse(Some(4000));
    assert_eq!(
        watch.observe(false, false, lap(3, 3600, 3600)),
        ["IG_HUD_PLAP", "IG_HUD_NEWLAP_REC", "IG_HUD_FIN_LAP"]
    );
    let mut done = lap(4, 3500, 3500);
    done.finished = true;
    assert!(watch.observe(false, false, done).is_empty());
}

#[test]
fn a_record_needs_a_stored_one_to_beat_and_the_best_lap_of_the_race() {
    let mut none = pulse(None);
    assert!(
        !none
            .observe(true, false, lap(2, 100, 100))
            .contains(&"IG_HUD_NEWLAP_REC")
    );
    let mut slower = pulse(Some(3000));
    assert!(
        !slower
            .observe(true, false, lap(2, 3600, 3600))
            .contains(&"IG_HUD_NEWLAP_REC")
    );
    let mut worse_than_race_best = pulse(Some(4000));
    assert!(
        !worse_than_race_best
            .observe(true, false, lap(3, 3600, 3000))
            .contains(&"IG_HUD_NEWLAP_REC")
    );
}

/// HD raises no new-lap-record line in Time Trial (its `0x91d20` skips it in
/// mode 5 while the profile byte is clear); Pulse and Pure do.
#[test]
fn only_hd_skips_the_record_line_in_time_trial() {
    let beaten = lap(2, 3000, 3000);
    for (art, expected) in [
        (oag_hd::hud::ART, false),
        (oag_pulse::hud::ART, true),
        (oag_pure::hud::ART, true),
    ] {
        let hud = art.lap_hud.expect("read");
        let mut watch = LapWatch::new(hud, Some(4000));
        let in_time_trial = watch.observe(true, true, beaten);
        assert_eq!(in_time_trial.contains(&hud.new_lap_record), expected);
        let mut watch = LapWatch::new(hud, Some(4000));
        let elsewhere = watch.observe(true, false, beaten);
        assert!(elsewhere.contains(&hud.new_lap_record), "any other mode");
    }
}

/// Each title raises its own phrase ids, not Pulse's.
#[test]
fn pure_raises_its_own_keys() {
    let hud = oag_pure::hud::ART.lap_hud.expect("read");
    let mut watch = LapWatch::new(hud, Some(4000));
    assert_eq!(
        watch.observe(false, false, lap(3, 3600, 3600)),
        ["HUD_Perfect Lap!", "HUD_New Lap Record", "HUD_Final Lap!"]
    );
}

mod race_wiring {
    use super::*;
    use crate::Race;
    use crate::tests::race_with_a_grid;
    use oag_gameplay::PlayerInputs;

    fn contact() -> oag_physics::wall::WallContact {
        oag_physics::wall::WallContact {
            point: oag_core::math::Vec3::ZERO,
            normal: oag_core::math::Vec3::Y,
            depth: 0.1,
            surface: oag_physics::Surface::Wall,
            collider: 0,
        }
    }

    fn watched() -> (Race, oag_physics::Evaluated) {
        let mut race = race_with_a_grid();
        let evaluated = *race.tick(&PlayerInputs::none()).primary();
        for hud in &mut race.view.huds {
            hud.lap_watch = Some(pulse(None));
        }
        (race, evaluated)
    }

    fn dirty_of(race: &Race, slot: usize) -> bool {
        race.view.huds[slot]
            .lap_watch
            .as_ref()
            .expect("watched")
            .dirty
    }

    fn dirty(race: &Race) -> bool {
        dirty_of(race, 0)
    }

    /// The original's `0x20` bit is set by every positive-friction contact
    /// record, not only an inbound one: a sustained scrape spoils the lap.
    #[test]
    fn a_scrape_that_is_not_an_inbound_hit_spoils_the_lap() {
        let (mut race, mut evaluated) = watched();
        evaluated.wall.resolved = Some(contact());
        evaluated.wall.impact = false;
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                0,
                &oag_race::Outcome::default(),
                &evaluated,
            )
        });
        assert!(dirty(&race));
    }

    #[test]
    fn a_shielded_contact_and_no_contact_leave_it_clean() {
        let (mut race, mut evaluated) = watched();
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                0,
                &oag_race::Outcome::default(),
                &evaluated,
            )
        });
        assert!(!dirty(&race), "no contact");
        evaluated.wall.resolved = Some(contact());
        evaluated.shield.absorbed = true;
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                0,
                &oag_race::Outcome::default(),
                &evaluated,
            )
        });
        assert!(!dirty(&race), "absorbed by a shield");
    }

    /// A network client flying seat 1 grades seat 1's laps, not slot 0's.
    #[test]
    fn the_watch_follows_this_machines_seat() {
        let (mut race, mut evaluated) = watched();
        race.set_seat(Some(1));
        evaluated.wall.resolved = Some(contact());
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                0,
                &oag_race::Outcome::default(),
                &evaluated,
            )
        });
        assert!(!dirty(&race), "slot 0 is someone else's craft");
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                1,
                &oag_race::Outcome::default(),
                &evaluated,
            )
        });
        assert!(dirty_of(&race, 1));
    }

    /// Two people on one machine: each seat's wall scrape spoils only its own
    /// lap, and each seat's lines land in its own view's board.
    #[test]
    fn each_local_seat_grades_its_own_laps_into_its_own_view() {
        let (mut race, mut evaluated) = watched();
        race.core.sim.world.controllers[1] = oag_gameplay::Controller::Local;
        let clean = evaluated;
        evaluated.wall.resolved = Some(contact());
        let done = oag_race::Outcome {
            lap_completed: true,
            lap_ticks: Some(3600),
            ..Default::default()
        };
        race.core.sim.world.race[0].lap = 2;
        race.core.sim.world.race[1].lap = 2;
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                0,
                &oag_race::Outcome::default(),
                &clean,
            )
        });
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                1,
                &oag_race::Outcome::default(),
                &evaluated,
            )
        });
        assert!(!dirty_of(&race, 0));
        assert!(dirty_of(&race, 1), "seat 1 scraped");
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(core, cues, 0, &done, &clean)
        });
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(core, cues, 1, &done, &clean)
        });
        let has = |slot: usize| {
            let mut board = race.view.huds[slot].messages.clone();
            board.advance();
            board.lines().iter().any(Option::is_some)
        };
        assert!(has(0), "seat 0's clean lap announces in seat 0's view");
        assert!(!has(1), "seat 1's scraped lap announces nothing");
    }

    fn overlap_slots_0_and_1(race: &mut Race) {
        let at = race.core.sim.world.ships[0].physics.body.position;
        race.core.sim.world.ships[1].physics.body.position =
            at + oag_core::math::Vec3::new(0.0, 0.0, 1.0);
        race.core.sim.world.ships[0].physics.body.linear_velocity =
            oag_core::math::Vec3::new(0.0, 0.0, 8.0);
        race.core.sim.world.ships[1].physics.body.linear_velocity =
            oag_core::math::Vec3::new(0.0, 0.0, -8.0);
    }

    /// `Body_ResolveContactPair` appends a positive-friction record to both
    /// bodies' contact rings, and the loop that reads them sets the `0x20` bit
    /// for each: bumping a rival spoils both craft's laps.
    #[test]
    fn a_craft_to_craft_contact_spoils_both_laps() {
        let (mut race, clean) = watched();
        race.core.sim.world.controllers[1] = oag_gameplay::Controller::Local;
        overlap_slots_0_and_1(&mut race);
        race.resolve_craft_pairs();
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                0,
                &oag_race::Outcome::default(),
                &clean,
            )
        });
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                1,
                &oag_race::Outcome::default(),
                &clean,
            )
        });
        assert!(dirty_of(&race, 0) && dirty_of(&race, 1));
    }

    #[test]
    fn a_shielded_craft_keeps_its_lap_through_a_craft_contact() {
        let (mut race, clean) = watched();
        race.core.sim.world.controllers[1] = oag_gameplay::Controller::Local;
        race.core.sim.world.ships[1].physics.shield_pickup_timer = 1.0;
        overlap_slots_0_and_1(&mut race);
        race.resolve_craft_pairs();
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                0,
                &oag_race::Outcome::default(),
                &clean,
            )
        });
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                1,
                &oag_race::Outcome::default(),
                &clean,
            )
        });
        assert!(dirty_of(&race, 0) && !dirty_of(&race, 1));
    }

    /// A reconciliation replay re-runs ticks the prediction already watched.
    #[test]
    fn a_replayed_tick_does_not_feed_the_watch() {
        let (mut race, mut evaluated) = watched();
        evaluated.wall.resolved = Some(contact());
        race.quiet = true;
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(
                core,
                cues,
                0,
                &oag_race::Outcome::default(),
                &evaluated,
            )
        });
        assert!(!dirty(&race));
    }

    fn voices_after_a_lap(
        hud: oag_title::lap_hud::LapHud,
        stored: u32,
    ) -> Vec<oag_gameplay::cue::Cue> {
        voices_after_a_lap_in(hud, stored, None)
    }

    /// The cues of a clean second lap, in the attract demo of `demo` when one is given.
    fn voices_after_a_lap_in(
        hud: oag_title::lap_hud::LapHud,
        stored: u32,
        demo: Option<&oag_title::demo::Demo>,
    ) -> Vec<oag_gameplay::cue::Cue> {
        let (mut race, clean) = watched();
        if let Some(demo) = demo {
            race.fly_as_demo(demo);
        }
        race.view.huds[0].lap_watch = Some(LapWatch::new(hud, Some(stored)));
        race.core.sim.world.race[0].lap = 2;
        race.core.sim.world.race[0].best_lap_ticks = Some(3600);
        race.core.sim.cues.clear();
        let done = oag_race::Outcome {
            lap_completed: true,
            lap_ticks: Some(3600),
            ..Default::default()
        };
        race.core.lending_cues(|core, cues| {
            crate::stage::stage!(race).observe_lap(core, cues, 0, &done, &clean)
        });
        race.core
            .sim
            .drain_cues()
            .into_iter()
            .map(|e| e.cue)
            .collect()
    }

    /// Pulse voices the perfect lap on the crossing tick and, its executable
    /// naming no record cue, a record says nothing aloud.
    #[test]
    fn pulse_queues_the_perfect_lap_voice_with_the_line_and_no_record_voice() {
        use oag_gameplay::cue::Cue;
        let hud = oag_pulse::hud::ART.lap_hud.expect("read");
        assert_eq!(voices_after_a_lap(hud, 4000), [Cue::PerfectLap]);
    }

    #[test]
    fn hd_queues_both_voices_and_pure_none() {
        use oag_gameplay::cue::Cue;
        let hd = oag_hd::hud::ART.lap_hud.expect("read");
        assert_eq!(
            voices_after_a_lap(hd, 4000),
            [Cue::PerfectLap, Cue::NewLapRecord]
        );
        let pure = oag_pure::hud::ART.lap_hud.expect("read");
        assert!(voices_after_a_lap(pure, 4000).is_empty());
    }

    /// The announcer voices neither a perfect lap nor a new lap record in an attract demo, on
    /// every title that has the voices (a record is the player's own profile row); a race keeps
    /// both.
    #[test]
    fn a_demo_voices_no_lap_line_and_a_race_does() {
        use oag_gameplay::cue::Cue;
        let pulse = oag_pulse::hud::ART.lap_hud.expect("read");
        let hd = oag_hd::hud::ART.lap_hud.expect("read");
        assert_eq!(voices_after_a_lap(pulse, 4000), [Cue::PerfectLap]);
        assert!(voices_after_a_lap_in(pulse, 4000, Some(&oag_pulse::TITLE.demo)).is_empty());
        assert_eq!(
            voices_after_a_lap(hd, 4000),
            [Cue::PerfectLap, Cue::NewLapRecord]
        );
        assert!(voices_after_a_lap_in(hd, 4000, Some(&oag_hd::TITLE.demo)).is_empty());
    }
}

/// The perfect-lap verdict Zone scores on is the simulation's (`RaceState::lap_dirty`),
/// fed by the same contact the lap lines read, whether or not the race is drawn.
mod zone_lap_wiring {
    use crate::tests::race_with_a_grid;
    use oag_gameplay::PlayerInputs;

    fn zone_dirty_after(resolved: bool, absorbed: bool) -> bool {
        let mut race = race_with_a_grid();
        let mut evaluated = *race.tick(&PlayerInputs::none()).primary();
        race.core.sim.world.race[0].mode = oag_race::Mode::Zone;
        race.core.sim.world.race[0].lap_dirty = false;
        evaluated.wall.resolved = resolved.then_some(oag_physics::wall::WallContact {
            point: oag_core::math::Vec3::ZERO,
            normal: oag_core::math::Vec3::Y,
            depth: 0.1,
            surface: oag_physics::Surface::Wall,
            collider: 0,
        });
        evaluated.wall.impact = false;
        evaluated.shield.absorbed = absorbed;
        race.advance_player_rules(0, &evaluated);
        race.core.sim.world.race[0].lap_dirty
    }

    #[test]
    fn an_unabsorbed_scrape_spoils_the_zone_lap_and_a_shielded_one_does_not() {
        assert!(zone_dirty_after(true, false), "a scrape left the lap clean");
        assert!(
            !zone_dirty_after(true, true),
            "a shielded contact spoiled the lap"
        );
        assert!(
            !zone_dirty_after(false, false),
            "no contact spoiled the lap"
        );
    }
}

#[test]
fn a_watch_that_forgot_its_stored_best_announces_no_record() {
    let mut armed = pulse(Some(3700));
    assert!(
        armed
            .observe(false, false, lap(2, 3600, 3600))
            .contains(&"IG_HUD_NEWLAP_REC")
    );
    let mut forgotten = pulse(Some(3700));
    forgotten.forget_stored_best();
    assert!(
        !forgotten
            .observe(false, false, lap(2, 3600, 3600))
            .contains(&"IG_HUD_NEWLAP_REC")
    );
}

/// Which of 2048's events post each announcer line, and that no other title here posts any
/// (`docs/ghidra/functions/vita-2048-eu-v104/race-voices.md`, "Modes").
mod race_voice_modes {
    use crate::lap_messages::LapWatch;
    use oag_gameplay::cue::{Cue, RaceVoice};
    use oag_race::Mode;

    fn posts(watch: &LapWatch, mode: Mode) -> [bool; 3] {
        [
            watch.voice("IG_HUD_FIN_LAP", mode, false) == Some(Cue::RaceVoice(RaceVoice::FinalLap)),
            watch.complete_voice(mode).is_some(),
            watch.place_voice(mode, 1).is_some(),
        ]
    }

    /// Perfect lap and new record, as a single player hears them. Zone's bank has no record
    /// line, so its class posts none.
    #[test]
    fn each_2048_mode_posts_its_lap_lines_and_none_in_multiplayer() {
        let watch = LapWatch::new(oag_2048::hud::ART.lap_hud.expect("read"), None);
        for (mode, lines) in [
            (Mode::SingleRace, [true, true]),
            (Mode::TimeTrial, [true, true]),
            (Mode::SpeedLap, [true, true]),
            (Mode::Eliminator, [true, true]),
            (Mode::Zone, [true, false]),
            (Mode::Tournament, [false, false]),
        ] {
            let heard = |multiplayer| {
                [
                    watch.voice("IG_HUD_PLAP", mode, multiplayer) == Some(Cue::PerfectLap),
                    watch.voice("IG_HUD_NEWLAP_REC", mode, multiplayer) == Some(Cue::NewLapRecord),
                ]
            };
            assert_eq!(heard(false), lines, "{mode:?}");
            assert_eq!(heard(true), [false, false], "{mode:?} multiplayer");
        }
    }

    #[test]
    fn each_2048_mode_posts_the_lines_its_event_class_does() {
        let watch = LapWatch::new(oag_2048::hud::ART.lap_hud.expect("read"), None);
        for (mode, lines) in [
            (Mode::SingleRace, [true, false, true]),
            (Mode::TimeTrial, [true, true, true]),
            (Mode::SpeedLap, [true, true, true]),
            (Mode::Eliminator, [true, true, true]),
            (Mode::Zone, [false, false, false]),
            (Mode::Tournament, [false, false, false]),
            (Mode::Detonator, [false, false, false]),
        ] {
            assert_eq!(posts(&watch, mode), lines, "{mode:?}");
        }
        assert_eq!(
            watch.place_voice(Mode::SingleRace, 8),
            Some(Cue::RaceVoice(RaceVoice::Place8))
        );
        assert_eq!(watch.place_voice(Mode::SingleRace, 9), None);
        assert_eq!(watch.place_voice(Mode::SingleRace, 0), None);
    }

    #[test]
    fn a_title_whose_posts_were_not_read_posts_none() {
        for art in [oag_pulse::hud::ART, oag_hd::hud::ART, oag_pure::hud::ART] {
            let watch = LapWatch::new(art.lap_hud.expect("read"), None);
            assert_eq!(posts(&watch, Mode::TimeTrial), [false, false, false]);
        }
    }
}
