//! The weapon-absorb burst on a real race out of a real disc image.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay absorb_ground_truth:: --run-ignored all
//! ```
//!
//! # What only real data can say here
//!
//! That the burst reaches the screen at all, which it did on no title before
//! 2026-09-23 - the sound played and nothing drew. So each test absorbs a
//! pickup on a real race and asserts what `oag_raceplay::absorb` promises
//! for that title: one `WO_WEAPON_ABSORB` instance per locator the hull
//! authors, started on the title's own stagger and playing on the stage. The
//! locator counts are the discs' own - Pulse's Assegai carries six `Ship
//! Collision Fx` nodes and HD's Feisar six `absorb` ones - so a loader that
//! read the wrong class, or the wrong file, comes back with a count of zero
//! and fails here rather than drawing nothing quietly.

use std::path::PathBuf;

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::{Button, Input};
use oag_raceplay as race;
use oag_tables::weapons::Weapon;

/// Past the start-line countdown - see `shuriken_ground_truth.rs`'s twin.
const WARM_UP_TICKS: u64 = oag_race::COUNTDOWN_TICKS + 60;

fn single_race(image: &str, team: Option<&str>) -> Option<race::Loaded> {
    let image: PathBuf = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        team: team.map(str::to_string),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    for line in &loaded.report {
        println!("{line}");
    }
    Some(loaded)
}

fn throttle(extra: u32) -> oag_gameplay::InputSnapshot {
    let mut buttons = Input::new();
    buttons.begin_frame(Button::Cross.bit());
    buttons.begin_frame(Button::Cross.bit() | extra);
    oag_gameplay::InputSnapshot {
        buttons,
        ..oag_gameplay::InputSnapshot::new()
    }
}

/// Absorbs a Mine on a moving craft and returns how many absorb bursts had
/// started by every tick of the following second and a half, starting with
/// the absorb tick itself - the burst's own count rather than the stage's,
/// since the rest of the field is racing, and firing, the whole time.
fn absorb_and_watch(loaded: race::Loaded) -> Vec<u32> {
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..WARM_UP_TICKS {
        race.tick(&PlayerInputs::single(throttle(0)));
    }
    let before = race.absorb_started_for_tests();
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Mine);
    race.tick(&PlayerInputs::single(throttle(Button::Circle.bit())));
    assert_eq!(
        race.core.ship_pickup(),
        None,
        "the Mine was not absorbed - the press never reached the absorb arm"
    );
    let mut started = vec![race.absorb_started_for_tests() - before];
    for _ in 0..90 {
        race.tick(&PlayerInputs::single(throttle(0)));
        started.push(race.absorb_started_for_tests() - before);
    }
    started
}

/// The first tick at which more than `n` bursts had started.
fn first_past(started: &[u32], n: u32) -> Option<usize> {
    started.iter().position(|&count| count > n)
}

/// Pulse: one burst per `Ship Collision Fx` node, a tenth of a second apart,
/// all six of Assegai's under way within six tenths.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulse_plays_one_burst_per_collision_fx_node_a_tenth_apart() {
    let Some(loaded) = single_race("data/images/pulse-psp-usa.chd", Some("Assegai")) else {
        return;
    };
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("6 Ship Collision Fx locator(s)")),
        "Assegai's hull no longer reports its six locators"
    );
    let started = absorb_and_watch(loaded);
    println!("started by each tick after the absorb: {started:?}");
    assert_eq!(
        started[0], 1,
        "node 0 has no delay and starts on the absorb tick"
    );
    // Node 1 is due 0.1 s later - six ticks of countdown, then the start.
    let second = first_past(&started, 1).expect("the second burst never started");
    assert!(
        (6..=8).contains(&second),
        "the second burst started on tick {second}, not a tenth of a second in"
    );
    assert_eq!(
        started.last().copied(),
        Some(6),
        "Assegai carries six Ship Collision Fx nodes"
    );
}

/// Wipeout HD: the six `absorb` locators, in three mirrored pairs 0.2 s apart.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_plays_three_mirrored_pairs_on_its_absorb_locators() {
    let Some(loaded) = single_race("data/images/hdfury-ps3-eu-dec.iso", Some("Feisar")) else {
        return;
    };
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("6 absorb locator(s)")),
        "Feisar's Locators.vex no longer reports its six absorb locators"
    );
    let started = absorb_and_watch(loaded);
    println!("started by each tick after the absorb: {started:?}");
    assert_eq!(
        started[0], 2,
        "the outer pair starts together on the absorb tick"
    );
    let middle = first_past(&started, 2).expect("the middle pair never started");
    assert!(
        (12..=14).contains(&middle),
        "the middle pair started on tick {middle}, not 0.2 s in"
    );
    assert_eq!(started[middle], 4, "the middle pair did not start together");
    let inner = first_past(&started, 4).expect("the inner pair never started");
    assert!(
        (24..=26).contains(&inner),
        "the inner pair started on tick {inner}, not 0.4 s in"
    );
    assert_eq!(
        started.last().copied(),
        Some(6),
        "Feisar carries six absorb locators"
    );
}

/// Pure: Pulse's loop over its own eight-node cap, a tenth of a second apart. Its table's
/// `ShieldAbsorb` entry carries the burst, so dropping it draws nothing.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_plays_a_burst_per_collision_fx_node_up_to_its_cap_of_eight() {
    let Some(loaded) = single_race("data/images/pure-psp-eu.chd", Some("Assegai")) else {
        return;
    };
    let started = absorb_and_watch(loaded);
    println!("started by each tick after the absorb: {started:?}");
    assert_eq!(started[0], 1, "node 0 has no delay");
    let last = started.last().copied().expect("ticks ran");
    assert!(
        (1..=8).contains(&last) && last > 1,
        "Pure started {last} bursts, expected its hull's locators up to the cap of eight"
    );
}

/// 2048 and Omega take HD's absorb burst by inheritance: the six `absorb` locators of a hull
/// in three mirrored pairs, 0.2 s apart. Without the table entry's burst, nothing starts.
fn hd_lineage_burst(image: &str) {
    let Some(loaded) = single_race(image, None) else {
        return;
    };
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("6 absorb locator(s)")),
        "the hull no longer reports six absorb locators"
    );
    let started = absorb_and_watch(loaded);
    println!("started by each tick after the absorb: {started:?}");
    assert_eq!(started[0], 2, "the outer pair starts together");
    assert_eq!(started.last().copied(), Some(6), "three pairs of two");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_plays_hds_three_mirrored_pairs() {
    hd_lineage_burst("data/extracted/vita/PCSF00007");
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn omega_plays_hds_three_mirrored_pairs() {
    hd_lineage_burst("data/images/omega-ps4-eu.pkg");
}

/// Pulse's hull overlay: its projection resolves on the disc's own hull, and
/// the pulse a pickup absorb starts runs its one-second window - climbing one
/// frame's `2 * dt` a tick to `2.0`, and gone after.
///
/// The picture itself was compared by eye against a PPSSPP capture of a real
/// absorb (see `oag_fx::hull_overlay::DRAWN`). This proves the path on
/// disc data: the one batch scale and the five meshes the original was seen
/// to overlay, on Assegai, and the race's own pulse state.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulse_lights_the_hull_for_one_second_after_a_pickup_absorb() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let mut archives =
        oag_assets::Archives::open(&image.to_string_lossy(), oag_pulse::TITLE).expect("archives");
    let blob = archives
        .read_name(r"Data\Ships\Assegai\Ship.vex")
        .expect("Assegai's hull");
    let hull = oag_mesh::mesh::build(r"Data\Ships\Assegai\Ship.vex", &blob).expect("the hull");
    assert!(
        oag_fx::hull_overlay::projection_scale(&blob).is_some(),
        "Assegai's mesh batches share no one scale to project from"
    );
    let overlaid = oag_fx::hull_overlay::overlaid_meshes(&hull, &blob)
        .expect("the hull's node ranges map back to its file");
    // Measured on PPSSPP: shipShape, both airbrakes, self_illuminatedShape and
    // glowingShape took the overlay; canopyShape (list 1) and lodShape did not.
    assert_eq!(
        overlaid.len(),
        5,
        "Assegai overlays five meshes in the original"
    );

    let Some(loaded) = single_race("data/images/pulse-psp-usa.chd", Some("Assegai")) else {
        return;
    };
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("Assegai") && line.contains("absorb overlay over")),
        "the race built no absorb overlay for Assegai"
    );
    assert_overlay_window(loaded);
}

/// A pickup absorbed on the player's craft lights the hull overlay for one second, and
/// not a tick before or after.
fn assert_overlay_window(loaded: race::Loaded) {
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..WARM_UP_TICKS {
        race.tick(&PlayerInputs::single(throttle(0)));
    }
    assert_eq!(race.absorb_overlay_pulse(0), None, "lit before any absorb");
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Mine);
    race.tick(&PlayerInputs::single(throttle(Button::Circle.bit())));
    let mut pulses = vec![race.absorb_overlay_pulse(0)];
    for _ in 0..70 {
        race.tick(&PlayerInputs::single(throttle(0)));
        pulses.push(race.absorb_overlay_pulse(0));
    }
    println!("pulse per tick after the absorb: {pulses:?}");
    let lit = pulses.iter().filter(|pulse| pulse.is_some()).count();
    assert!(
        (58..=61).contains(&lit),
        "the overlay was lit for {lit} ticks, not one second"
    );
    let peak = pulses.iter().flatten().copied().fold(0.0f32, f32::max);
    assert!(
        peak > 1.9,
        "the pulse never reached the end of its window ({peak})"
    );
    assert_eq!(pulses[70], None, "still lit past the window");
}

/// Pure draws the same overlay as Pulse (`FUN_0886e954`, `docs/ghidra/functions/psp-pure-usa/hull-overlay.md`): its
/// `Looks::hull_overlay` builds one over the hull and an absorb lights it for one second. Dropping the rule
/// reports no overlay and lights nothing.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pure_lights_the_hull_for_one_second_after_a_pickup_absorb() {
    let Some(loaded) = single_race("data/images/pure-psp-eu.chd", Some("Feisar")) else {
        return;
    };
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("Feisar") && line.contains("absorb overlay over")),
        "the race built no absorb overlay for Feisar"
    );
    assert_overlay_window(loaded);
}

/// Wipeout HD's absorb shell: every team on the grid loads its own
/// `AbsorbEffect` pair through the `hd_absorbinternal` gate, and an absorb
/// fades it in over the one-second timer and out after, hidden once the fade
/// is at or below `0.01` - see `oag_fx::absorb_shell`.
///
/// A loader that read the wrong stem, or a gate that stopped recognising the
/// material, reports no shell and fails the count here rather than drawing
/// nothing quietly.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_fades_the_absorb_shell_in_over_the_timer_and_out_after() {
    let Some(loaded) = single_race("data/images/hdfury-ps3-eu-dec.iso", Some("Feisar")) else {
        return;
    };
    let shells = loaded
        .report
        .iter()
        .filter(|line| line.contains("AbsorbEffect.vex") && line.contains("the absorb shell"))
        .count();
    assert!(
        shells >= 8,
        "only {shells} team(s) loaded an absorb shell - every base-game team ships one"
    );
    // `hd_absorbinternal`'s state word carries the cull bit, and the original
    // submits only the shell's camera-facing triangles with the RSX cull on
    // (`docs/rendering/weapon-absorb-pairs.md`, "HD: the shell is the right mesh,
    // drawn front faces only").
    for livery in &loaded.liveries {
        let Some(shell) = &livery.absorb_shell else {
            continue;
        };
        let draws: Vec<_> = shell
            .draws
            .iter()
            .chain(&shell.alpha_tested_draws)
            .chain(&shell.transparent_draws)
            .collect();
        assert!(
            !draws.is_empty() && draws.iter().all(|draw| draw.culled),
            "{}: the absorb shell draws two-sided",
            livery.team
        );
    }
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..WARM_UP_TICKS {
        race.tick(&PlayerInputs::single(throttle(0)));
    }
    assert_eq!(race.absorb_shell_fader(0), None, "shown before any absorb");
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Mine);
    race.tick(&PlayerInputs::single(throttle(Button::Circle.bit())));
    let mut fades = vec![race.absorb_shell_fader(0)];
    for _ in 0..150 {
        race.tick(&PlayerInputs::single(throttle(0)));
        fades.push(race.absorb_shell_fader(0));
    }
    println!("fade per tick after the absorb: {fades:?}");
    assert_eq!(
        fades[0],
        Some(0.1),
        "the first tick closes a tenth of the gap"
    );
    let shown = fades.iter().filter(|fade| fade.is_some()).count();
    assert!(
        (100..=108).contains(&shown),
        "the shell was shown for {shown} ticks, not the second plus the fade-out"
    );
    let peak = fades.iter().flatten().copied().fold(0.0f32, f32::max);
    assert!(peak > 0.99, "the fade never reached its target ({peak})");
    assert_eq!(fades[150], None, "still shown long after the fade-out");
}
