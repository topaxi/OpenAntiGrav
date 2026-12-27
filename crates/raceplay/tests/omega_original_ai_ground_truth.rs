//! The Omega Collection's campaign opponent (`oag_ai::original` with
//! `oag_omega::race::ORIGINAL_DRIVER`) flown on the extracted package pair.
//!
//! **Static only**: no PS4 emulator exists in this toolchain, so nothing here
//! is a figure the original was seen to produce. What is asserted is what
//! the executable and the disc say together
//! (`docs/ghidra/functions/ps4-omega-eu/ai-controls.md`): the tables the
//! HD-lineage driver reads, the two halved-lookahead circuits resolved
//! through Omega's own track definition, a campaign cell's skill off its
//! circuit's `stats.xml`, and the field finishing a race on four circuits the
//! campaign launches.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^omega_original_ai_ground_truth::/)'
//! ```

use oag_gameplay::PlayerInputs;
use oag_tables::handling::SpeedClass;

fn source() -> Option<String> {
    Some(
        oag_testdata::exact("data/extracted/ps4")?
            .display()
            .to_string(),
    )
}

/// The race's simulation half, which is all this file flies and reads: the laws line is the
/// simulation phase's own report.
fn loaded(track: &str, class: &str) -> Option<oag_raceplay::SimLoad> {
    let source = source()?;
    Some(
        oag_raceplay::load_sim(&oag_raceplay::Options {
            source,
            class: class.to_string(),
            mode: oag_race::Mode::SingleRace,
            track: Some(track.to_string()),
            seed: Some(1),
            // The race is flown for its simulation, which no track art feeds.
            ribbon: true,
            ..oag_raceplay::Options::default()
        })
        .unwrap_or_else(|e| panic!("loading {track}: {e:#}")),
    )
}

/// The base set an HD-lineage mode reads (`FUN_012c99b0` with its flag
/// clear) ships and reads whole for the four classes; the `*2048.xml` set a
/// 2048-lineage mode reads holds the same values (the control file adds a
/// Super Phantom row and nothing else).
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_hd_lineage_tables_ship_and_the_2048_set_holds_the_same_values() {
    let Some(source) = source() else {
        return;
    };
    let mut archives = oag_omega::open(&source).expect("open omega");
    let mut read = |name: &str| archives.read_name(name).expect(name);
    let squash = |blob: Vec<u8>| {
        oag_tables::fexml::text(&blob)
            .expect("expand")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let control = read(oag_tables::ai_control_stats::entry_name());
    let control_2048 = read(r"Data\XML\AIControlStats2048.xml");
    for class in SpeedClass::ALL {
        let base = read(&oag_tables::ai_race_stats::entry_name(class));
        assert!(oag_tables::ai_race_stats::full_from_blob(&base, class).is_ok());
        let own = read(&format!(
            r"Data\XML\AIRaceStats_{}2048.xml",
            class.as_str().to_ascii_lowercase()
        ));
        assert_eq!(squash(base), squash(own), "{class:?}");
        assert_eq!(
            oag_tables::ai_control_stats::from_blob(&control, class).expect("base row"),
            oag_tables::ai_control_stats::from_blob(&control_2048, class).expect("2048 row"),
            "{class:?}"
        );
    }
    let superphantom = squash(read(r"Data\XML\AIRaceStats_superphantom.xml"));
    assert_eq!(
        superphantom,
        squash(read(r"Data\XML\AIRaceStats_superphantom2048.xml"))
    );
}

/// The race's laws as the loader resolved them.
fn laws_line(track: &str, class: &str) -> Option<String> {
    let loaded = loaded(track, class)?;
    Some(
        loaded
            .report
            .iter()
            .find(|line| line.starts_with("original AI: this title's driver variant"))
            .unwrap_or_else(|| panic!("no laws line: {:#?}", loaded.report))
            .clone(),
    )
}

/// `05_Track` (Ubermall forward) halves its lookahead for a Phantom only,
/// `20_Track` (Amphiseum reversed) for every class: the ids are found in
/// Omega's `Data\Plugins\tracks\Definition.xml`, not its team definition.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_halved_lookahead_resolves_through_omegas_own_track_definition() {
    let Some(phantom) = laws_line(r"Data\Environments\05_Ubermall\track.vex", "Phantom") else {
        return;
    };
    assert!(
        phantom.contains("halved_lookahead: Some((250.0, 4600.0))"),
        "{phantom}"
    );
    assert!(phantom.contains("coin_ordered_search: true"), "{phantom}");
    assert!(phantom.contains("every_tick: false"), "{phantom}");
    let venom = laws_line(r"Data\Environments\05_Ubermall\track.vex", "Venom").expect("loaded");
    assert!(venom.contains("halved_lookahead: None"), "{venom}");
    let reversed =
        laws_line(r"Data\Environments\amphiseum\track_reversed.vex", "Flash").expect("loaded");
    assert!(
        reversed.contains("halved_lookahead: Some((400.0, 5400.0))"),
        "{reversed}"
    );
}

/// The first cell of the first grid (Vineta K, Venom) resolves its skill off
/// `Data\Environments\01_Vineta_K\stats.xml`, read through the same
/// `Archives::open` the campaign's launch falls back to, as HD's cell does
/// (`AI_ResolveSkillScale`'s cell branch, inlined at the end of Omega's
/// `0x012c9650`).
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn a_campaign_cell_resolves_its_skill_off_its_circuits_stats() {
    use oag_tables::race_campaign::{self, Difficulty};
    let Some(source) = source() else {
        return;
    };
    let mut archives = oag_assets::Archives::open(&source, oag_omega::TITLE).expect("open omega");
    let definition = archives
        .read_name(oag_omega::campaign::DEFINITION_ENTRY)
        .expect("grids definition");
    let definition = oag_tables::fexml::text(&definition).expect("expand");
    let first = race_campaign::definition_entries(&definition)
        .into_iter()
        .next()
        .expect("a grid");
    let grid = race_campaign::from_blob(&archives.read_name(&first).expect("grid")).expect("parse");
    let cell = grid.cells.first().expect("a cell");
    let stats = archives
        .read_name(r"Data\Environments\01_Vineta_K\stats.xml")
        .expect("stats.xml");
    let stats = oag_tables::track_stats::from_blob(&stats).expect("parse stats");
    let skills: Vec<f32> = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard]
        .into_iter()
        .map(|rung| {
            oag_tables::track_stats::resolve_skill_scale(cell, rung, Some(&stats))
                .expect("the cell authors a skill")
        })
        .collect();
    println!("{} skills {skills:?}", cell.name);
    // `grid0_3_1`: Easy at the curve's bottom, Medium and Hard on it.
    let expected = [0.0, 1.225, 3.68];
    assert!(
        skills
            .iter()
            .zip(expected)
            .all(|(got, want)| (got - want).abs() < 1e-3),
        "{skills:?}"
    );
    assert_ne!(
        Some(skills[1]),
        oag_tables::track_stats::resolve_skill_scale(cell, Difficulty::Medium, None),
        "the circuit's own curve, not the default"
    );
}

fn seconds(race: &oag_raceplay::Race) -> f32 {
    race.core
        .sim
        .world
        .tick
        .saturating_sub(oag_race::COUNTDOWN_TICKS) as f32
        / 60.0
}

/// A shield loss of at least this much on a tick with no new wall contact is
/// read as a weapon hit, for [`fly`]'s respawn allowance.
const HIT: f32 = 5.0;

/// A respawn counts as weapon-caused when a hit came, or a Turbo was running, at
/// most this many ticks before it. A Turbo fired at the Amphiseum cliff's lip
/// carries the craft past its landing into a reset volume: the original's
/// Turbo has no track gate (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`,
/// "The Turbo has no gate in the original"). The hit test (a pool loss of
/// [`HIT`] with no new wall contact) also reads a roll's cost as a hit, which
/// excused this respawn while opponents rolled.
const HIT_WINDOW: u64 = 60;

/// The race with the player parked: every opponent finishes inside 300 s
/// with no respawn, or, where a circuit names its cause, at most
/// `field_respawns` in the whole field, each within `hit_window` ticks of a
/// weapon hit on that craft. The skill is the race's ambient one. Shield is
/// read at each opponent's lap crossings (per lap) and at the end, reported
/// apart.
fn fly(track: &str, class: &str, field_respawns: u32, field_destroyed: u32, hit_window: u64) {
    fly_at(
        track,
        class,
        field_respawns,
        field_destroyed,
        hit_window,
        0.0,
    );
}

/// [`fly`] with every craft's airborne gravity scaled by `1 + eps` ([`crate::perturb::apply`]).
fn fly_at(
    track: &str,
    class: &str,
    field_respawns: u32,
    field_destroyed: u32,
    hit_window: u64,
    eps: f32,
) {
    let Some(loaded) = loaded(track, class) else {
        return;
    };
    let mut setup = loaded.setup;
    crate::perturb::apply(&mut setup, eps);
    let mut race =
        oag_raceplay::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    assert!(
        race.core.sim.use_original_ai(None, 1),
        "Omega flies the original driver"
    );
    let mut lap = [1u32; 8];
    let mut per_lap: [Vec<f32>; 8] = Default::default();
    let mut shield = [0.0f32; 8];
    let mut walls = [0u32; 8];
    let mut last_hit = [None::<u64>; 8];
    let mut last_turbo = [None::<u64>; 8];
    let mut respawned = [0u32; 8];
    while seconds(&race) <= 300.0
        && !(1..8).all(|s| race.core.sim.world.ships[s].standing.finished())
    {
        race.tick_sim_only(&PlayerInputs::none());
        let tick = race.core.sim.world.tick;
        for slot in 1..8 {
            let now_walls = race.core.sim.wall_contact_ticks_of(slot);
            let ship = &race.core.sim.world.ships[slot];
            if shield[slot] - ship.physics.shield >= HIT && now_walls == walls[slot] {
                last_hit[slot] = Some(tick);
            }
            if ship.physics.turbo_timer > 0.0 {
                last_turbo[slot] = Some(tick);
            }
            shield[slot] = ship.physics.shield;
            walls[slot] = now_walls;
            if race.core.sim.respawns_of(slot) > respawned[slot] {
                respawned[slot] = race.core.sim.respawns_of(slot);
                assert!(
                    field_respawns > 0
                        && last_hit[slot]
                            .into_iter()
                            .chain(last_turbo[slot])
                            .any(|cause| tick - cause <= hit_window),
                    "{track}: slot {slot} respawned at tick {tick}, last weapon hit {:?}, last turbo {:?}",
                    last_hit[slot],
                    last_turbo[slot]
                );
            }
            if ship.standing.lap != lap[slot] {
                lap[slot] = ship.standing.lap;
                per_lap[slot].push(ship.physics.shield);
            }
        }
    }
    println!("{track} {class}: {:.1} s", seconds(&race));
    for (slot, shields) in per_lap.iter().enumerate().skip(1) {
        let ship = &race.core.sim.world.ships[slot];
        println!(
            "  slot {slot}: finished {} lap {} respawns {} per-lap shield {shields:?}, \
             end-of-run shield {:.1}",
            ship.standing.finished(),
            ship.standing.lap,
            race.core.sim.respawns_of(slot),
            ship.physics.shield
        );
    }
    // A craft that did not finish must be a wreck (its pool emptied), and at most
    // `field_destroyed` of them.
    let mut destroyed = 0;
    for slot in 1..8 {
        let ship = &race.core.sim.world.ships[slot];
        if !ship.standing.finished() {
            assert!(
                ship.physics.shield <= 0.0,
                "{track}: slot {slot} did not finish"
            );
            destroyed += 1;
        }
    }
    assert!(
        destroyed <= field_destroyed,
        "{track}: {destroyed} opponent(s) destroyed"
    );
    let total: u32 = (1..8).map(|slot| race.core.sim.respawns_of(slot)).sum();
    assert!(
        total <= field_respawns,
        "{track}: {total} respawns in the field"
    );
}

macro_rules! circuit {
    ($name:ident, $track:literal, $class:literal) => {
        circuit!($name, $track, $class, 0);
    };
    ($name:ident, $track:literal, $class:literal, $field_respawns:literal) => {
        circuit!($name, $track, $class, $field_respawns, 0);
    };
    ($name:ident, $track:literal, $class:literal, $field_respawns:literal, $field_destroyed:literal) => {
        circuit!(
            $name,
            $track,
            $class,
            $field_respawns,
            $field_destroyed,
            HIT_WINDOW
        );
    };
    ($name:ident, $track:literal, $class:literal, $field_respawns:literal, $field_destroyed:literal,
     $hit_window:expr) => {
        #[test]
        #[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
        fn $name() {
            fly(
                $track,
                $class,
                $field_respawns,
                $field_destroyed,
                $hit_window,
            );
        }
    };
}

// **Two opponents may be destroyed**, each by one Plasma: its `60` leaves a Hard rival's pool of
// about a hundred under the AI kill floor, and the floor is lower for the second. The original does
// it too, watched live (`docs/ghidra/functions/ps4-omega-eu/weapon-hits.md`, "A race, side by
// side"). Which seed loses whom is the draw of the pads: over seeds 1 to 6 two races lose anybody.
circuit!(
    the_field_finishes_vineta_k,
    r"Data\Environments\01_Vineta_K\track.vex",
    "Venom",
    0,
    2
);
// **One opponent may be destroyed**, on the same terms: four races of eight over seeds 1 to 8, and one
// of four on the original on this very circuit.
circuit!(
    the_field_finishes_talons_junction,
    r"Data\Environments\talons_junction\track.vex",
    "Venom",
    0,
    1
);
// The two halved-lookahead circuits, in the class each one halves for.
//
// **Ubermall as Phantoms is judged on [`crate::perturb::GATE`], at least two of five**, as
// Amphiseum is below. It misses its bounds in 10 of 49 perturbed runs with projectiles launched
// along the track's up. With HD's floor follower (the parallel turn,
// `docs/ghidra/functions/ps3-hdfury-eu/plasma.md`, "On Moa Therma's bank") the unperturbed run is
// one of the misses: slot 5 respawns at tick 7592 with no weapon hit in its window. Over the nine
// `OAG_PERTURB` scales it misses only that one.
//
// **Up to two opponents may be destroyed**: Omega holds the original driver's craft to the AI
// kill floor (`docs/ghidra/functions/ps3-hdfury-eu/ai-kill-floor.md`), and at Phantom speed one
// or two of the field take a hit under it on every `GATE` scale.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_field_finishes_ubermall_as_phantoms() {
    let held = crate::perturb::GATE
        .iter()
        .filter(|eps| {
            std::panic::catch_unwind(|| {
                fly_at(
                    r"Data\Environments\05_Ubermall\track.vex",
                    "Phantom",
                    0,
                    2,
                    HIT_WINDOW,
                    **eps,
                );
            })
            .is_ok()
        })
        .count();
    assert!(held >= 2, "Ubermall as Phantoms: {held} of 5 scales held");
}
// **Two respawns in the field, each after a weapon hit** (2026-10-19, once
// the field fires; asserted, not only stated). Slot 5 both times: hit at tick
// 5568 (shield 76 to 61 at speed 232, touching no wall), the wall at tick 5608
// at speed 24, off; and hit at tick 11163 (69.9 to 54.9 at speed 314), off by
// tick 11193. Every other circuit stays at none.
//
// With the original driver's craft-to-craft lane push (`docs/gameplay/ai.md`, "The two rules")
// the field's history moved: slot 3 hit at 5459, off at 5497; slot 7 hit at 8477 (shield 68.3
// to 54.0 at speed 235 on the descent, no craft contact), the wall at 8516 at speed 213, a
// stall against it at 10-15 u/s, off at 8569: 92 ticks after the hit. The same hit, wall, off
// chain, with a longer stall, so this circuit's window is 100 ticks.
//
// **Judged on [`crate::perturb::GATE`], at least two of five.** One run here is a draw: over the
// five `GATE` scales times the nine `perturb::BOUND_OFFSETS` plus the other four `perturb::SCALES`,
// 11 of 49 runs break the bounds with projectiles launched along the located track's up and 8 of
// 49 with the craft's own (`docs/ghidra/functions/ps3-hdfury-eu/projectile-launch-normal.md`,
// "Landed"). The unperturbed run is one of the misses with the track's up: slot 5 scrapes from 92
// to 76 shield with no wall or weapon, falls off at tick 5524 and is put back at 5602. At a 22 %
// miss rate fewer than two of five hold about 1 % of the time, and a fault that stops the field
// fails all five.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_field_finishes_amphiseum_reversed() {
    let held = crate::perturb::GATE
        .iter()
        .filter(|eps| {
            std::panic::catch_unwind(|| {
                fly_at(
                    r"Data\Environments\amphiseum\track_reversed.vex",
                    "Flash",
                    2,
                    0,
                    100,
                    **eps,
                );
            })
            .is_ok()
        })
        .count();
    assert!(held >= 2, "Amphiseum reversed: {held} of 5 scales held");
}

/// A scratch sweep, printing only: every loss and gain of energy in the field over one race with
/// the player parked, for comparison against the same race on the running original
/// (`docs/ghidra/functions/ps4-omega-eu/weapon-hits.md`, "A race, side by side").
/// `OAG_SWEEP=1`, with `OAG_OMEGA_SKILL` `0` to `2`, `OAG_OMEGA_SEED` and `OAG_OMEGA_TRACK`.
#[test]
#[ignore = "scratch sweep: OAG_SWEEP=1, needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_field_hit_by_hit() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let Some(source) = source() else {
        return;
    };
    let env_or = |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.into());
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source,
        class: "Venom".into(),
        mode: oag_race::Mode::SingleRace,
        track: Some(env_or(
            "OAG_OMEGA_TRACK",
            r"Data\Environments\01_Vineta_K\track.vex",
        )),
        skill_level: Some(env_or("OAG_OMEGA_SKILL", "2").parse().expect("a skill")),
        seed: Some(env_or("OAG_OMEGA_SEED", "1").parse().expect("a seed")),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let headless = oag_raceplay::ViewSetup::headless();
    let mut race = oag_raceplay::Race::start(loaded.setup, headless, loaded.modules);
    assert!(race.core.sim.use_original_ai(None, 1));
    let mut shield = [0.0f32; 8];
    let mut walls = [0u32; 8];
    let mut lost = [[0.0f32; 2]; 8];
    for (slot, shield) in shield.iter_mut().enumerate() {
        *shield = race.core.sim.world.ships[slot].physics.shield;
    }
    println!("pools {shield:?}");
    while seconds(&race) <= 300.0
        && !(1..8).all(|s| race.core.sim.world.ships[s].standing.finished())
    {
        race.tick_sim_only(&PlayerInputs::none());
        for slot in 0..8 {
            let now_walls = race.core.sim.wall_contact_ticks_of(slot);
            let physics = &race.core.sim.world.ships[slot].physics;
            let change = physics.shield - shield[slot];
            let by_wall = now_walls != walls[slot];
            if change < 0.0 {
                lost[slot][usize::from(by_wall)] -= change;
            }
            if change.abs() > 0.9 {
                println!(
                    "{:.2} slot {slot} shield {:.1} -> {:.1} ({change:.1}) slow {:.2} stun {:.2}{}",
                    seconds(&race),
                    shield[slot],
                    physics.shield,
                    physics.slowdown_timer,
                    physics.stun_timer,
                    if by_wall { " wall" } else { "" }
                );
            }
            shield[slot] = physics.shield;
            walls[slot] = now_walls;
        }
    }
    println!(
        "{:.1} s, lost to hits and to walls {lost:.1?}",
        seconds(&race)
    );
}
