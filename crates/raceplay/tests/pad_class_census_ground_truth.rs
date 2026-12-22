//! Which of a 2048-lineage circuit's four weapon pad sets a race arms, per mode and per event,
//! off the real discs (`docs/gameplay/pickups.md`, "2048's pad sets").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content. Run only this file:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^pad_class_census_ground_truth::/)'
//! ```

use oag_race::Mode;
use oag_raceplay as race;
use oag_vex::pads::{PadClass, PadSet, PadVolume};

const ALTIMA_2048: &str = r"Data\art\published\environments\altima\track.vex";
const CIRCUITS: [&str; 10] = [
    "altima",
    "arena",
    "bridge",
    "cathedral",
    "mall",
    "park",
    "sol",
    "square",
    "subway",
    "tower",
];

/// `(offensive, defensive, elimination offensive, elimination defensive, neither)`.
type Sets = [usize; 5];

/// What Altima authors, by the executable's own case-sensitive name test: 61 weapon pads.
const ALTIMA_SETS: Sets = [15, 8, 27, 11, 0];

fn slot(set: PadSet) -> usize {
    match (set.class, set.elimination) {
        (PadClass::Offensive, false) => 0,
        (PadClass::Defensive, false) => 1,
        (PadClass::Offensive, true) => 2,
        (PadClass::Defensive, true) => 3,
        (PadClass::Other, _) => 4,
    }
}

fn sets_of(pads: &[PadVolume]) -> Sets {
    let mut out = [0; 5];
    for pad in pads {
        out[slot(pad.set)] += 1;
    }
    out
}

fn authored(archives: &mut oag_assets::Archives, track: &str) -> Sets {
    let blob = archives.read_name(track).expect("the circuit");
    let class = oag_vex::vex::classes_of(&blob)
        .expect("a version-6 track")
        .weapon_pad
        .expect("a weapon pad class");
    let nodes = oag_vex::vex::nodes(&blob).expect("nodes");
    sets_of(&oag_vex::pads::volumes(&blob, &nodes, class))
}

fn vita() -> Option<std::path::PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
}

/// The weapon pads a started race arms.
fn armed(loaded: race::SimLoad) -> Sets {
    let race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    sets_of(race.core.sim.weapon_pads())
}

fn options(source: &std::path::Path, track: &str, mode: Mode) -> race::Options {
    race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        track: Some(track.to_string()),
        seed: Some(1),
        no_effects: true,
        ..race::Options::default()
    }
}

fn armed_in(source: &std::path::Path, track: &str, mode: Mode) -> Sets {
    armed(race::load_sim(&options(source, track, mode)).expect("loads"))
}

fn armed_for_event(source: &std::path::Path, event: &str) -> Sets {
    let options = options(source, ALTIMA_2048, Mode::SingleRace);
    armed(race::load_event_sim(&options, event).expect("loads").0)
}

#[test]
#[ignore = "needs the extracted packages under data/extracted/"]
fn the_ten_circuits_author_four_pad_sets_and_omega_reships_them() {
    let (Some(vita), Some(ps4)) = (vita(), oag_testdata::exact("data/extracted/ps4")) else {
        return;
    };
    let mut vita = oag_2048::open(&vita.display().to_string()).expect("2048 opens");
    let mut omega = oag_omega::open(&ps4.display().to_string()).expect("Omega opens");
    for circuit in CIRCUITS {
        let ours = authored(
            &mut vita,
            &format!(r"Data\art\published\environments\{circuit}\track.vex"),
        );
        let theirs = authored(
            &mut omega,
            &format!(r"Data\environments2048\{circuit}\track.vex"),
        );
        assert_eq!(ours, theirs, "{circuit}: Omega re-ships 2048's pads");
        assert!(
            ours[..4].iter().all(|&n| n > 0) && ours[4] == 0,
            "{circuit}: all four sets and no unclassed pad, {ours:?}"
        );
    }
    assert_eq!(authored(&mut vita, ALTIMA_2048), ALTIMA_SETS);
}

/// With no event authoring a mask, a race arms the race sets (23 of Altima's 61) and an
/// Eliminator the elimination sets (38), as the lobby's generated event writes them.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_free_2048_race_and_eliminator_arm_their_own_sets() {
    let Some(source) = vita() else { return };
    assert_eq!(
        armed_in(&source, ALTIMA_2048, Mode::SingleRace),
        [15, 8, 0, 0, 0]
    );
    assert_eq!(
        armed_in(&source, ALTIMA_2048, Mode::Eliminator),
        [0, 0, 27, 11, 0]
    );
    assert_eq!(armed_in(&source, ALTIMA_2048, Mode::TimeTrial), [0; 5]);
}

/// The speed pads a started race keeps.
fn speed_pads(loaded: race::SimLoad) -> usize {
    let race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    race.core.sim.speedup_pads().len()
}

/// The lobby's generated Eliminator switches the speed pads off, its race does not, and an event
/// follows its own `m_options` bit `0`.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn speed_pads_are_off_in_a_free_2048_eliminator_and_in_the_events_that_say_so() {
    let Some(source) = vita() else { return };
    let load = |mode| race::load_sim(&options(&source, ALTIMA_2048, mode)).expect("loads");
    assert!(speed_pads(load(Mode::SingleRace)) > 0);
    assert_eq!(speed_pads(load(Mode::Eliminator)), 0);
    let event = |name| {
        let options = options(&source, ALTIMA_2048, Mode::SingleRace);
        race::load_event_sim(&options, name).expect("loads").0
    };
    assert_eq!(speed_pads(event("2048 - Event 4-2")), 0);
    assert!(speed_pads(event("2048 - Event 2")) > 0);
}

/// An HD-lineage circuit authors no elimination pad set, so its free Eliminator keeps every
/// speed pad.
#[test]
#[ignore = "needs the extracted packages under data/extracted/vita/"]
fn a_free_eliminator_on_a_2048_dlc_circuit_keeps_its_speed_pads() {
    let Some(source) = vita() else { return };
    let track = r"Data\art\published\DLC1\environments\vineta_k\track.vex";
    let load = race::load_sim(&options(&source, track, Mode::Eliminator)).expect("loads");
    assert!(speed_pads(load) > 0);
}

/// An Elimination event authoring `12` arms the elimination sets alone.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_2048_elimination_event_arms_its_authored_elimination_sets() {
    let Some(source) = vita() else { return };
    let armed = armed_for_event(&source, "2048 - Event 4-2");
    assert_eq!(armed[..2], [0, 0], "{armed:?}");
    assert!(armed[2] > 0 && armed[3] > 0, "{armed:?}");
}

/// A race event authoring `1` arms the offensive pads alone.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_2048_race_event_authoring_one_arms_the_offensive_pads_alone() {
    let Some(source) = vita() else { return };
    let armed = armed_for_event(&source, "2048 - Event 2");
    assert!(armed[0] > 0, "{armed:?}");
    assert_eq!(armed[1..], [0, 0, 0, 0], "{armed:?}");
}

#[test]
#[ignore = "needs the extracted package under data/extracted/ps4/"]
fn omega_arms_the_race_sets_and_an_events_authored_sets() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let track = r"Data\environments2048\altima\track.vex";
    assert_eq!(armed_in(&source, track, Mode::SingleRace), [15, 8, 0, 0, 0]);
    // Omega's free Eliminator keeps the speed pads; its events follow their own bit.
    let free = race::load_sim(&options(&source, track, Mode::Eliminator)).expect("loads");
    assert!(speed_pads(free) > 0);
    let options = options(&source, track, Mode::SingleRace);
    let event = race::load_event_sim(&options, "2048 - Event 4-2").expect("loads");
    assert_eq!(speed_pads(event.0), 0);
    // Omega launches `SP.xml`'s events through the same load, so the authored mask holds there.
    let armed = armed_for_event(&source, "2048 - Event 4-2");
    assert_eq!(armed[..2], [0, 0], "{armed:?}");
    assert!(armed[2] > 0 && armed[3] > 0, "{armed:?}");
}
