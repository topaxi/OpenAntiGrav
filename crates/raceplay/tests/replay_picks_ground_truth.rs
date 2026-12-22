//! A replay of a split screen or a single-player race wears every craft's team and paint, and a
//! file naming things this disc does not have still opens (`docs/formats/replay-file.md`, "Who
//! flew what").
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all replay_picks
//! ```

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use oag_gameplay::{Controller, PlayerInputs};
use oag_raceplay as race;
use oag_replay::{Header, Verifier};

use crate::replay_ground_truth::source;

/// A hash of the texels of every texture each slot's hull binds.
fn paint(loaded: &race::Loaded) -> Vec<u64> {
    loaded
        .liveries
        .iter()
        .map(|livery| {
            let mut hasher = DefaultHasher::new();
            for texture in livery.hull.textures.iter().flatten() {
                texture.to_rgba().expect("decodes").hash(&mut hasher);
            }
            hasher.finish()
        })
        .collect()
}

fn options(title: &str, team: &str) -> Option<race::Options> {
    let source = source(title)?;
    Some(race::Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        team: Some(team.to_string()),
        class: "VENOM".to_string(),
        opponents: true,
        no_effects: true,
        ..race::Options::default()
    })
}

/// Records a short run of `options`, with `seats` people on the grid's first slots.
fn record(options: &race::Options, seats: usize) -> oag_replay::Replay {
    let loaded = race::load(options).expect("loads");
    let seed = loaded.setup.seed;
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for controller in race.core.sim.world.controllers.iter_mut().take(seats) {
        *controller = Controller::Local;
    }
    if seats > 1 {
        race.core
            .set_person_names(vec!["ada".to_string(), "bob".to_string()]);
    }
    race.start_recording(Header::new(
        "t",
        "default",
        "single_race",
        "venom",
        "default",
        seed,
    ));
    for _ in 0..120 {
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
    }
    race.recorded().expect("records")
}

/// The replay rebuilds the craft of the recorded race, paint and teams, and re-runs it.
fn assert_wears(options: &race::Options, replay: &oag_replay::Replay) {
    let rebuilt = race::replay::load_recorded(&replay.header, &options.source).expect("loads");
    let lived = race::load(options).expect("loads");
    assert_eq!(paint(&rebuilt), paint(&lived), "a craft's paint differs");
    let mut again =
        race::replay::start_recorded(rebuilt.setup, rebuilt.view, rebuilt.modules, &replay.header)
            .expect("starts");
    let lived = race::Race::start(lived.setup, lived.view, lived.modules);
    assert_eq!(again.core.slot_teams(), lived.core.slot_teams());
    let found = Verifier::run(replay, again.core.sim.state_hash(), |_, inputs| {
        again.tick_sim_only(inputs);
        again.core.sim.state_hash()
    });
    assert_eq!(found, Ok(replay.ticks()), "the race does not reproduce");
}

/// Two people of a split screen, each in a team and skin of their own.
#[test]
#[ignore = "needs a disc image"]
fn a_split_screens_replay_wears_both_seats_picks() {
    let Some(mut options) = options("hd", "Feisar") else {
        return;
    };
    options.livery = Some("livery2".into());
    options.views = 2;
    options.people = 2;
    options.seat_picks = vec![race::SeatPick {
        team: "Qirex".into(),
        hull_variant: None,
        skin: None,
        livery: Some("livery3".into()),
    }];
    let replay = record(&options, 2);
    assert_eq!(replay.header.names, ["ada", "bob"]);
    assert_wears(&options, &replay);
}

#[test]
#[ignore = "needs a disc image"]
fn a_single_players_replay_wears_the_skin_it_was_raced_in() {
    let Some(mut options) = options("hd", "Feisar") else {
        return;
    };
    let plain = record(&options, 1);
    let setup = plain.header.setup.as_ref().expect("records the request");
    // A race in the default paint adds nothing to the file.
    assert!(setup.livery.is_none() && setup.seats.is_empty() && plain.header.names.is_empty());
    let default_paint = paint(&race::load(&options).expect("loads"));
    options.livery = Some("livery2".into());
    assert_ne!(
        default_paint,
        paint(&race::load(&options).expect("loads")),
        "the skin paints nothing"
    );
    assert_wears(&options, &record(&options, 1));
}

#[test]
#[ignore = "needs a disc image"]
fn a_single_players_replay_wears_a_pulse_skin() {
    let Some(mut options) = options("pulse", "Feisar") else {
        return;
    };
    let default_paint = paint(&race::load(&options).expect("loads"));
    options.skin = Some("Alternative".into());
    assert_ne!(
        default_paint,
        paint(&race::load(&options).expect("loads")),
        "the skin paints nothing"
    );
    assert_wears(&options, &record(&options, 1));
}

/// A file is a stranger's: names this disc does not have, paths and over-long lists open as the
/// default race, without a failed load.
#[test]
#[ignore = "needs a disc image"]
fn a_replay_naming_what_this_disc_lacks_still_opens() {
    let Some(options) = options("hd", "Feisar") else {
        return;
    };
    let mut header = record(&options, 1).header;
    let setup = header.setup.as_mut().expect("records the request");
    setup.team = Some("Nobody".into());
    setup.skin = Some("../../x".into());
    setup.livery = Some("livery9".into());
    setup.hull_variant = Some("nothing".into());
    setup.opponent_teams = vec!["..\\..\\x".into(); 10_000];
    setup.seats = vec![
        oag_replay::header::SeatSetup {
            team: "Nobody".into(),
            ..Default::default()
        };
        10_000
    ];
    header.names = vec!["x".repeat(1000); 10_000];
    header.seat = 200;
    let rebuilt = race::replay::rebuild(&header, &options.source).expect("opens");
    assert_eq!(rebuilt.core.slot_teams()[0], oag_hd::TITLE.race.team);
    assert_eq!(rebuilt.core.player_slot(), 0);
}
