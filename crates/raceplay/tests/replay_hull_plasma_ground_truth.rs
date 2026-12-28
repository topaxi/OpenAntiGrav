//! A hull picked on Ship Select also moves the point a Plasma bolt starts from: its own
//! `Ship Muzzle` locator (`docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`,
//! "The hulls on the livery row").
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all replay_hull_plasma
//! ```

use oag_core::math::Vec3;
use oag_gameplay::input::{Button, Input};
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay as race;
use oag_replay::{Header, Verifier};
use oag_tables::weapons::Weapon;

use crate::replay_ground_truth::source;

/// Well past the countdown.
const ARMED: usize = 600;
/// Sixty ticks of charge and a little flight.
const SHOT: usize = 90;

fn options(hull: Option<&str>) -> Option<race::Options> {
    let source = source("pulse")?;
    Some(race::Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some("Qirex".to_string()),
        hull_variant: hull.map(str::to_string),
        class: "VENOM".to_string(),
        opponents: true,
        no_effects: true,
        ..race::Options::default()
    })
}

fn snap(input: &mut Input, buttons: u32) -> InputSnapshot {
    input.begin_frame(buttons);
    InputSnapshot {
        buttons: *input,
        ..InputSnapshot::new()
    }
}

/// The player's bolt, in the craft's own frame: what the hull's locator decides.
fn bolt_from_the_craft(race: &race::Race) -> Option<Vec3> {
    let world = &race.core.sim.world;
    let body = &world.ships[0].physics.body;
    let bolt = world
        .projectiles
        .slots
        .iter()
        .find(|p| p.kind == Some(Weapon::Plasma) && p.owner == 0)?;
    Some(body.orientation.inverse() * (bolt.position - body.position))
}

/// Hands the player a Plasma, to be fired by the inputs. It happens outside them, so a replay
/// has to repeat it.
fn arm(race: &mut race::Race) {
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Plasma);
}

/// Where the bolt sits on the tick it is first there.
fn start_point(hull: Option<&str>) -> Option<Vec3> {
    let loaded = race::load(&options(hull)?).expect("loads");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut input = Input::new();
    for _ in 0..ARMED {
        race.tick(&PlayerInputs::single(snap(&mut input, 0)));
    }
    arm(&mut race);
    race.tick(&PlayerInputs::single(snap(
        &mut input,
        Button::Square.bit(),
    )));
    bolt_from_the_craft(&race)
}

/// `Ship Muzzle` z per hull, in the file's own model units: Qirex `ship` 4.73, `extra` 6.45,
/// `zone01` 7.02. The bolt starts at it, scaled by the craft rows' 0.75.
#[test]
#[ignore = "needs a disc image"]
fn a_plasma_starts_at_the_picked_hulls_own_muzzle() {
    let (Some(classic), Some(concept), Some(zone)) = (
        start_point(None),
        start_point(Some("extra")),
        start_point(Some("zone01")),
    ) else {
        return;
    };
    let ahead = |point: Vec3, over: f32| (point.z - over).abs();
    let scale = 0.75;
    // Body forward is -z in the craft frame.
    assert!(
        ahead(classic, -(4.73 * scale)) < 0.1,
        "classic starts at {classic:?}"
    );
    assert!(
        ahead(concept, -(6.45 * scale)) < 0.1,
        "Concept starts at {concept:?}"
    );
    assert!(
        ahead(zone, -(7.02 * scale)) < 0.1,
        "Zone starts at {zone:?}"
    );
}

/// A recorded race on the Zone hull with a Plasma fired in it runs back to the same hashes,
/// with the bolt leaving from the same place.
#[test]
#[ignore = "needs a disc image"]
fn a_replay_of_a_zone_hulls_plasma_reproduces() {
    let Some(options) = options(Some("zone01")) else {
        return;
    };
    let loaded = race::load(&options).expect("loads");
    let seed = loaded.setup.seed;
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.start_recording(Header::new(
        "t",
        "default",
        "single_race",
        "venom",
        "default",
        seed,
    ));
    let mut input = Input::new();
    let mut lived = None;
    for tick in 0..ARMED + SHOT {
        let mut buttons = 0;
        if tick == ARMED {
            arm(&mut race);
            buttons = Button::Square.bit();
        }
        race.tick(&PlayerInputs::single(snap(&mut input, buttons)));
        race.core.sim.drain_cues();
        lived = lived.or_else(|| bolt_from_the_craft(&race));
    }
    let lived = lived.expect("the bolt was fired");
    let replay = race.recorded().expect("records");

    let rebuilt = race::replay::load_recorded(&replay.header, &options.source).expect("loads");
    let mut again =
        race::replay::start_recorded(rebuilt.setup, rebuilt.view, rebuilt.modules, &replay.header)
            .expect("starts");
    let mut tick = 0;
    let mut replayed = None;
    let found = Verifier::run(&replay, again.core.sim.state_hash(), |_, inputs| {
        if tick == ARMED {
            arm(&mut again);
        }
        tick += 1;
        again.tick_sim_only(inputs);
        replayed = replayed.or_else(|| bolt_from_the_craft(&again));
        again.core.sim.state_hash()
    });
    assert_eq!(found, Ok(replay.ticks()), "the race does not reproduce");
    assert_eq!(replayed, Some(lived));
}

/// Each seat of a split screen flies its own pick: the second takes `Zone`, the first stays.
#[test]
#[ignore = "needs a disc image"]
fn a_split_screen_seat_flies_its_own_hull() {
    let Some(mut options) = options(None) else {
        return;
    };
    options.views = 2;
    options.people = 2;
    options.seat_picks = vec![race::SeatPick {
        team: "Qirex".into(),
        hull_variant: Some("zone01".into()),
        skin: None,
        livery: None,
    }];
    let loaded = race::load(&options).expect("loads");
    let race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let muzzle = |slot: usize| race.core.sim.world.ships[slot].muzzle.expect("a locator").z;
    assert!((muzzle(0) - 4.73).abs() < 0.01, "seat 1: {}", muzzle(0));
    assert!((muzzle(1) - 7.02).abs() < 0.01, "seat 2: {}", muzzle(1));
}
