//! Omega's room rows on a real circuit: what `oag_net::race::prepare` does with a room's barrel
//! rolls, Pilot Assist list and zone target, on both ends of a race.
//!
//! **`#[ignore]`d and never run in CI**: it needs a disc image (ADR-0006).

use oag_net::wire::RaceParams;
use oag_physics::pilot_assist::Level;

const IMAGE: &str = "pulse-psp-eu.chd";

fn params() -> RaceParams {
    RaceParams {
        series: None,
        family: String::new(),
        liveries: Vec::new(),
        mods: Vec::new(),
        title: String::new(),
        track: "Data\\Environments\\01_Track\\track.vex".into(),
        team: String::new(),
        teams: Vec::new(),
        class: "VENOM".into(),
        mode: "zone".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        seed: 0x5EED,
        people: 2,
        opponents: false,
        weapons: false,
        laps: 0,
        no_barrel_rolls: false,
        assists: Vec::new(),
        zone_target: 0,
        eliminator_rules: String::new(),
        eliminator_score_target: 0,
        eliminator_kill_target: 0,
    }
}

/// Each setting reaches the race `prepare` builds, and the zone target ends the Zone race on the
/// zone it names while the same race with none runs on. A target is also in the state hash, so
/// two ends that disagree about it differ at tick 0.
#[test]
#[ignore = "needs a disc image"]
fn a_rooms_rolls_assists_and_zone_target_reach_the_race() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let none = oag_gameplay::PlayerInputs::none();

    let (plain, _) = oag_net::race::load(&params(), &source).expect("loads");
    assert!(plain.core.sim.barrel_rolls());
    assert_eq!(plain.core.sim.pilot_assist_level_of(0), Level::Off);

    let room = RaceParams {
        no_barrel_rolls: true,
        assists: vec![2, 1],
        zone_target: 1,
        ..params()
    };
    let (mut race, _) = oag_net::race::load(&room, &source).expect("loads");
    assert!(!race.core.sim.barrel_rolls(), "rolls are off");
    assert_eq!(
        (
            race.core.sim.pilot_assist_level_of(0),
            race.core.sim.pilot_assist_level_of(1)
        ),
        (Level::Extreme, Level::Normal),
        "each seat flies its own level"
    );
    assert_ne!(
        oag_net::race::fingerprint(&race, &room),
        oag_net::race::fingerprint(&plain, &room),
        "a disagreement about the target is seen at tick 0"
    );

    // The countdown and one 600 tick zone, with a margin: the target ends the race.
    let mut ended = None;
    let (mut free, _) = oag_net::race::load(&params(), &source).expect("loads");
    for tick in 0..2_400 {
        race.tick_sim_only(&none);
        free.tick_sim_only(&none);
        if ended.is_none() && race.core.sim.world.race[0].finished {
            ended = Some(tick);
        }
    }
    let ended = ended.expect("the Zone race ended at its target");
    assert!(
        (600..2_400).contains(&ended),
        "ended at tick {ended}, after the first zone and not before"
    );
    assert!(
        !free.core.sim.world.race[0].finished,
        "with no target the Zone race runs on"
    );
}

/// A host learns the speed plans: left to the first tick they took 2.2 s on a
/// workstation core for 2048, and a slower server's race process was stopped as silent.
#[test]
#[ignore = "needs a disc image"]
fn a_hosted_race_has_no_speed_plan_left_for_its_first_tick() {
    let Some(source) = oag_testdata::exact("data/extracted/vita") else {
        return;
    };
    let race = RaceParams {
        track: String::new(),
        mode: "single_race".into(),
        opponents: true,
        ..params()
    };
    let (loaded, _) = oag_net::race::load(&race, &source.display().to_string()).expect("loads");
    let host = oag_net::host::Host::new(loaded, race);
    assert!(host.race().core.speed_plans_built());
}
