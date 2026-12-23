//! The server extractor against the six sources a lobby can host: for each, the races below are
//! extracted, loaded again from the extraction (`extract` requires the same tick-0 state hash of
//! every one and reports a `gap` otherwise), and then each is flown tick by tick from the source
//! and from the extraction and its state hash compared at every tick.
//!
//! These tests run with oag-raceplay's `view` feature on (the crate's dev-dependency turns it on),
//! so the loads here read textures, meshes and sound a lean server never reads and the extractions
//! are supersets of a lean one: they prove the mechanism, not the sizes. `oag-server extract`
//! itself refuses to run in such a build (`oag_raceplay::VIEW`); the sizes in
//! docs/networking/online-lobby.md come from a lean build.
//!
//! The AI field flies the grid and nobody gives input: the simulation the server runs, with
//! nothing the extraction could be hiding behind. **Not a three-lap race**: that is 15,000 ticks
//! and more, and a title's loaded race is a gigabyte, so the long case flies 1,800 ticks (thirty
//! seconds, past the start and the first corners) and the eight-person grid 300. The whole offer
//! of every title is proven by `oag-server extract`'s own check, which loads every race the
//! server offers from the extraction (docs/networking/online-lobby.md, part 6).

use std::path::{Path, PathBuf};

use oag_gameplay::PlayerInputs;
use oag_net::extract::{Offer, Planned};
use oag_net::wire::RaceParams;

const LONG: usize = 1_800;
const SHORT: usize = 300;
/// The most ticks a one-lap race is flown to find its finish line (the longest lap is 4,000).
const FINISH: usize = 6_000;

/// Where an extraction is written, removed when the test ends: `/var/tmp` where it exists, else
/// `target/tmp`. An extraction is gigabytes of small writes and reads, and `target/` can sit on an
/// encrypting filesystem (about 30% of the Omega first-circuit test's CPU is spent in the kernel
/// there). `/var/tmp` is on disk, not a `tmpfs`. `OAG_EXTRACT_DIR` overrides.
fn work_dir(name: &str) -> oag_testdata::scratch::TempDir {
    let base = Path::new("/var/tmp");
    let root = if let Some(dir) = std::env::var_os("OAG_EXTRACT_DIR") {
        PathBuf::from(dir)
    } else if base.is_dir() {
        base.to_path_buf()
    } else {
        oag_testdata::scratch::root()
    };
    oag_testdata::scratch::at(root.join("oag-extract-ground-truth").join(name))
}

/// The state hash after each tick of the loaded `race`: `ticks` of them, or, when
/// `to_the_finish`, until every person has finished (their craft flown by the autopilot, which
/// stands in for the clients) and a second more, at most `ticks`.
fn hashes(
    mut race: Box<oag_raceplay::Race>,
    params: &RaceParams,
    ticks: usize,
    to_the_finish: bool,
) -> Vec<u64> {
    if to_the_finish {
        for slot in 0..usize::from(params.people) {
            race.core.sim.world.controllers[slot] = oag_gameplay::Controller::Local;
        }
        race.core.sim.set_autopilot(true);
    }
    let none = PlayerInputs::none();
    let mut out = Vec::new();
    let mut after = 0;
    while out.len() < ticks && after < 60 {
        race.tick_sim_only(&none);
        out.push(race.core.sim.state_hash());
        if to_the_finish && race.core.sim.finished() {
            after += 1;
        }
    }
    out
}

/// The races compared: one person on the first circuit, and eight people with the title's first
/// eight teams on the last .
fn races(offer: &Offer) -> Vec<(Planned, usize, bool)> {
    let base = RaceParams {
        title: offer.title.to_string(),
        class: "VENOM".into(),
        mode: "single_race".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        opponents: true,
        weapons: false,
        ..RaceParams::default()
    };
    let seats: Vec<String> = offer.teams.iter().take(8).cloned().collect();
    vec![
        (
            Planned {
                label: "one person, first circuit".into(),
                params: RaceParams {
                    track: offer.tracks[0].clone(),
                    seed: 7,
                    people: 1,
                    ..base.clone()
                },
            },
            LONG,
            false,
        ),
        (
            Planned {
                label: "one person, one lap to the finish line".into(),
                params: RaceParams {
                    track: offer.tracks[0].clone(),
                    seed: 13,
                    people: 1,
                    laps: 1,
                    ..base.clone()
                },
            },
            FINISH,
            true,
        ),
        (
            Planned {
                label: "a full grid of people, last circuit".into(),
                params: RaceParams {
                    track: offer.tracks[offer.tracks.len() - 1].clone(),
                    seed: 11,
                    people: u8::try_from(seats.len()).unwrap_or(8),
                    team: seats[0].clone(),
                    teams: seats,
                    ..base
                },
            },
            SHORT,
            false,
        ),
    ]
}

/// The lobby refuses what its offer lacks, so the picks a client opens on must be in it: the
/// title's own default ship and circuit, and the RACE page's first speed class.
fn the_offer_takes_the_clients_opening_picks(name: &str, offer: &Offer) {
    let title = oag_source::title::ALL
        .iter()
        .find(|title| title.name == offer.title)
        .expect("a known title");
    let team = title.race.team;
    assert!(
        offer.teams.iter().any(|t| t.eq_ignore_ascii_case(team)),
        "{name}: default team {team} not in {:?}",
        offer.teams
    );
    assert!(
        offer
            .classes
            .iter()
            .any(|c| c.eq_ignore_ascii_case("venom")),
        "{name}: {:?}",
        offer.classes
    );
    let entry = |track: &str| {
        let track = track.trim_start_matches('/').replace('\\', "/");
        track.to_ascii_lowercase()
    };
    let track = entry(title.race.track);
    assert!(
        offer.tracks.iter().any(|t| entry(t) == track),
        "{name}: default circuit {track} not offered",
    );
}

/// Extracts `source` for the one race of [`races`] at `which`, requires it to load identically
/// from the result, then flies it from both and compares every tick. Each race is its own test
/// (and its own extraction, so the extraction is proven to serve that race alone), because one
/// test carrying all three ran past the per-test ceiling on one core.
fn check(source: &Path, name: &str, which: usize) {
    let out = work_dir(name);
    let source = source.display().to_string();
    let (report, mut pairs) = oag_net::extract::extract_keeping(
        &source,
        &out,
        "ground truth",
        &|offer| {
            let (planned, _, _) = races(offer).swap_remove(which);
            vec![planned]
        },
        true,
        |_| {},
    )
    .expect("extracts");
    assert!(report.gaps.is_empty(), "{name}: {:#?}", report.gaps);
    assert_eq!(report.loaded, 1, "{name}: {:#?}", report.refused);
    let offer = oag_net::extract::offer(&source).expect("offers");
    the_offer_takes_the_clients_opening_picks(name, &offer);
    let (planned, ticks, to_the_finish) = races(&offer).swap_remove(which);
    let params = planned.params;
    // The races `extract` loaded to prove the extraction are the ones flown: a race is loaded
    // once from each side, not once to check and again to fly.
    assert_eq!(pairs.len(), 1, "{name}: the race loaded from both sides");
    let pair = pairs.remove(0);
    let (from_source, from_extraction) = (
        hashes(pair.source, &params, ticks, to_the_finish),
        hashes(pair.extraction, &params, ticks, to_the_finish),
    );
    let missed = oag_assets::record::take_misses();
    assert!(
        missed.is_empty(),
        "{name}: {}: reads the extraction could not answer: {missed:#?}",
        planned.label
    );
    assert!(
        !to_the_finish || from_source.len() < ticks,
        "{name}: {}: no finish line in {ticks} ticks",
        planned.label
    );
    let first_difference = from_source
        .iter()
        .zip(&from_extraction)
        .position(|(a, b)| a != b);
    assert_eq!(first_difference, None, "{name}: {}", planned.label);
    assert!(
        from_source.windows(2).any(|pair| pair[0] != pair[1]),
        "{name}: {}: the race never moved, so the comparison proves nothing",
        planned.label
    );
}

macro_rules! per_title {
    ($($title:ident: $image:expr;)*) => {$(
        mod $title {
            use super::*;

            fn run(which: usize) {
                if let Some(source) = oag_testdata::exact($image) {
                    check(&source, &format!("{}_{which}", stringify!($title)), which);
                }
            }

            #[test]
            #[ignore = "needs the title's disc image or extracted folder"]
            fn first_circuit_reproduces() {
                run(0);
            }

            #[test]
            #[ignore = "needs the title's disc image or extracted folder"]
            fn one_lap_to_the_finish_reproduces() {
                run(1);
            }

            #[test]
            #[ignore = "needs the title's disc image or extracted folder"]
            fn full_grid_reproduces() {
                run(2);
            }
        }
    )*};
}

per_title! {
    pulse_psp: "pulse-psp-eu.chd";
    pulse_ps2: "pulse-ps2-eu.chd";
    pure: "pure-psp-eu.chd";
    hd: "hdfury-ps3-eu-dec.iso";
    wipeout_2048: "data/extracted/vita";
    omega: "data/extracted/ps4";
}

/// The menus' TEAM row and the campaign's Team screen send any of these, so a lobby serving
/// 2048 takes them: every craft slot of its own five teams, and the HD ships with their Fury
/// variants.
#[test]
#[ignore = "needs the title's extracted folder"]
fn a_2048_lobby_takes_every_craft_its_menus_send() {
    let Some(source) = oag_testdata::exact("data/extracted/vita") else {
        return;
    };
    let offer = oag_net::extract::offer(&source.display().to_string()).expect("offers");
    let offered = offer.into_offered().teams;
    let refused: Vec<&str> = [
        r"Feisar2048\1",
        r"Feisar2048\2",
        r"Feisar2048\3",
        r"Feisar2048\4",
        r"AG_Systems2048\1",
        r"Qirex2048\4",
        "Feisar",
        "Assegai",
        "Icaras",
        "Assegai_c1",
        "Assegai_n1",
    ]
    .into_iter()
    .filter(|id| !offered.iter().any(|team| team.eq_ignore_ascii_case(id)))
    .collect();
    assert!(refused.is_empty(), "{refused:?} of {offered:?}");
}

/// The race of `params` from `source`, flown with everyone on the autopilot so that the whole
/// grid drives: the hash after each tick.
fn flown(source: &str, params: &RaceParams, ticks: usize) -> Vec<u64> {
    let (race, _) = oag_net::race::load(params, source).expect("loads");
    hashes(race, params, ticks, true)
}

/// Two pressings of one title race alike when a lobby serving one is joined from the other: the
/// same offer, and the same state hash at every tick. `OAG_SWEEP=1` walks every circuit in
/// every class instead of the three races above.
fn check_regions(title: &str, which: usize) {
    let (Some(eu), Some(usa)) = (
        oag_testdata::image(&format!("{title}-psp-eu.chd")),
        oag_testdata::image(&format!("{title}-psp-usa.chd")),
    ) else {
        return;
    };
    let (eu, usa) = (eu.display().to_string(), usa.display().to_string());
    let offer = oag_net::extract::offer(&eu).expect("offers");
    let theirs = oag_net::extract::offer(&usa).expect("offers");
    assert_ne!(offer.serial, theirs.serial, "two pressings, not one twice");
    assert_eq!(
        (&offer.tracks, &offer.zone_tracks, &offer.teams, &offer.pool),
        (
            &theirs.tracks,
            &theirs.zone_tracks,
            &theirs.teams,
            &theirs.pool
        )
    );
    assert_eq!(offer.classes, theirs.classes);
    let planned = if std::env::var_os("OAG_SWEEP").is_some() {
        let base = races(&offer).swap_remove(2).0.params;
        let mut all = Vec::new();
        for track in &offer.tracks {
            for class in &offer.classes {
                all.push((
                    Planned {
                        label: format!("{track} {class}"),
                        params: RaceParams {
                            track: track.clone(),
                            class: class.clone(),
                            weapons: true,
                            ..base.clone()
                        },
                    },
                    LONG,
                ));
            }
        }
        all
    } else {
        let (planned, ticks, _) = races(&offer).swap_remove(which);
        let params = RaceParams {
            weapons: true,
            ..planned.params
        };
        vec![(Planned { params, ..planned }, ticks)]
    };
    let mut differed = Vec::new();
    for (planned, ticks) in &planned {
        let a = flown(&eu, &planned.params, *ticks);
        let b = flown(&usa, &planned.params, *ticks);
        assert!(a.windows(2).any(|w| w[0] != w[1]), "{}", planned.label);
        if a != b {
            let at = a.iter().zip(&b).position(|(a, b)| a != b);
            differed.push((planned.label.clone(), at));
        }
    }
    println!("{} race(s) compared", planned.len());
    assert!(differed.is_empty(), "{differed:?}");
}

#[test]
#[ignore = "needs data/images"]
fn pulse_psp_eu_and_usa_race_alike_on_the_first_circuit() {
    check_regions("pulse", 0);
}

#[test]
#[ignore = "needs data/images"]
fn pulse_psp_eu_and_usa_race_alike_to_the_finish_line() {
    check_regions("pulse", 1);
}

#[test]
#[ignore = "needs data/images"]
fn pulse_psp_eu_and_usa_race_alike_with_a_full_grid_of_people() {
    check_regions("pulse", 2);
}

#[test]
#[ignore = "needs data/images"]
fn pure_psp_eu_and_usa_race_alike_with_a_full_grid_of_people() {
    check_regions("pure", 2);
}

/// Plain HD (the PSN install) against the Fury disc a lobby serves: everything the install
/// offers the disc offers too, and a race of it has the same state hash at every tick.
/// `OAG_SWEEP=1` walks every circuit of the install in every class both have.
#[test]
#[ignore = "needs the HD Fury disc and the extracted PSN install"]
fn plain_hd_and_fury_race_alike_on_the_circuits_they_share() {
    let (Some(fury), Some(plain)) = (
        oag_testdata::exact("hdfury-ps3-eu-dec.iso"),
        oag_testdata::exact("data/extracted/ps3/hd-psn-eu"),
    ) else {
        return;
    };
    let (fury, plain) = (fury.display().to_string(), plain.display().to_string());
    let server = oag_net::extract::offer(&fury).expect("offers");
    let offer = oag_net::extract::offer(&plain).expect("offers");
    let lacks = |ours: &[String], theirs: &[String]| -> Vec<String> {
        ours.iter()
            .filter(|one| !theirs.contains(one))
            .cloned()
            .collect()
    };
    assert_eq!(
        (
            lacks(&offer.tracks, &server.tracks),
            lacks(&offer.teams, &server.teams),
            lacks(&offer.classes, &server.classes),
        ),
        (vec![], vec![], vec![]),
        "what plain HD offers and Fury does not"
    );
    check_absent_ships(&plain, &fury, &offer, &server);
    check_mode_data(&offer, &server);
    let (planned, ticks, _) = races(&offer).swap_remove(2);
    let sweep = std::env::var_os("OAG_SWEEP").is_some();
    let mut differed = Vec::new();
    let mut compared = 0;
    for track in &offer.tracks {
        for class in &offer.classes {
            if !sweep && compared == 1 {
                break;
            }
            let params = RaceParams {
                track: track.clone(),
                class: class.clone(),
                weapons: true,
                ..planned.params.clone()
            };
            let ticks = if sweep { LONG } else { ticks };
            let a = flown(&fury, &params, ticks);
            let b = flown(&plain, &params, ticks);
            assert!(a.windows(2).any(|w| w[0] != w[1]), "{track} {class}");
            compared += 1;
            if a != b {
                let at = a.iter().zip(&b).position(|(a, b)| a != b);
                differed.push((track.clone(), class.clone(), at));
            }
        }
    }
    println!("{compared} race(s) compared");
    assert!(differed.is_empty(), "{differed:#?}");
}

/// A lobby offers a mode that loads data of its own only where the install holds that data, as
/// the menus do: the Fury disc ships Zone Battle's, plain HD does not. Detonator is one
/// person's, so no room offers it.
fn check_mode_data(plain: &Offer, fury: &Offer) {
    use oag_race::Mode;
    assert!(fury.modes.contains(&Mode::ZoneBattle), "{:?}", fury.modes);
    assert!(
        !plain.modes.contains(&Mode::ZoneBattle),
        "{:?}",
        plain.modes
    );
    for mode in [Mode::SingleRace, Mode::Eliminator] {
        assert!(plain.modes.contains(&mode), "plain HD withholds {mode:?}");
    }
    assert!(!fury.modes.contains(&Mode::Detonator), "{:?}", fury.modes);
}

/// The ship variants `source` does not ship, as the game's boot records them.
fn absent_ships(source: &str) -> Vec<String> {
    let mut opened = oag_source::title::open_source(source, Vec::new(), Vec::new()).expect("opens");
    let title = opened.title;
    let documents =
        oag_raceplay::catalogue::documents(&mut opened.archives, &[title.plugin_definition]);
    oag_raceplay::catalogue::raceable_teams(
        &opened.archives,
        title.race,
        oag_raceplay::catalogue::all_teams(&documents),
    )
    .into_iter()
    .flat_map(|team| team.absent_variants)
    .collect()
}

/// A client holds back its ready on exactly the variants its install lacks
/// (`docs/networking/online-lobby.md`, "What a player lacks"): the Fury disc lacks none, plain
/// HD every Fury one, and a seat flying one there does not race as the disc's does.
fn check_absent_ships(plain: &str, fury: &str, offer: &Offer, server: &Offer) {
    assert_eq!(absent_ships(fury), Vec::<String>::new());
    let absent = absent_ships(plain);
    assert_eq!(absent.len(), offer.teams.len() * 2, "{absent:?}");
    assert!(
        offer.teams.iter().all(|team| !absent.contains(team)),
        "every team it offers it ships: {absent:?}"
    );
    let offered = server.clone().into_offered().teams;
    assert!(absent.iter().all(|id| offered.contains(id)), "{offered:?}");
    // A lobby serving plain HD refuses them: its race process could not load one.
    let plain_offered = offer.clone().into_offered().teams;
    assert!(
        absent.iter().all(|id| !plain_offered.contains(id)),
        "{plain_offered:?}"
    );
    // The reason to hold back: the load takes such a seat and flies it differently.
    let (mut params, ..) = {
        let (planned, ticks, to_the_finish) = races(offer).swap_remove(2);
        (planned.params, ticks, to_the_finish)
    };
    params.track = offer.tracks[0].clone();
    params.people = 2;
    params.teams = vec![offer.teams[0].clone(), format!("{}_c1", offer.teams[0])];
    params.team = params.teams[0].clone();
    assert_ne!(
        flown(fury, &params, 600),
        flown(plain, &params, 600),
        "if these agree, plain HD need not hold back"
    );
    // Why the first tick is not enough: this variant starts alike and drifts later.
    let feisar = offer
        .teams
        .iter()
        .find(|team| team.eq_ignore_ascii_case("Feisar"))
        .expect("Feisar");
    let (planned, ..) = races(offer).swap_remove(2);
    let mut params = planned.params;
    params.people = 2;
    params.teams = vec![feisar.clone(), format!("{feisar}_c1")];
    params.team = feisar.clone();
    let (a, b) = (flown(fury, &params, 600), flown(plain, &params, 600));
    assert_eq!(a.first(), b.first());
    assert_eq!(a.iter().zip(&b).position(|(a, b)| a != b), Some(272));
}
