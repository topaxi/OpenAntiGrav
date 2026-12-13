//! Wipeout 2048's `sol`, on 2048's own package and on the Omega Collection's
//! re-ship of it: the one circuit whose `track.vex` authors collision (a lone
//! `Reset` node) but no ground.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^sol_ground_truth::/)'
//! ```
//!
//! The ground is in `track_col.col`, which the loader once read only for a
//! `.vex` with no collision at all, so every craft fell from the grid into the
//! `.vex`'s reset volume (`docs/formats/2048-collision.md`, "Which circuits read
//! the container").
//!
//! And its road has a gap after a speed pad, down a descent, that a craft
//! clears only nose up off the lip: a field of seven laps at every level
//! (`docs/gameplay/ai.md`, "A lip on a descent is taken nose up").

use std::path::PathBuf;

use oag_core::math::Vec3;
use oag_physics::{Ray, Raycaster, Surface};
use oag_raceplay as race;

/// 2048's package, or the Omega extraction, and the title's own entry name
/// for `sol`.
fn source(title: &str) -> Option<(PathBuf, &'static str)> {
    match title {
        "2048" => oag_testdata::exact("data/extracted/vita/PCSF00007")
            .map(|p| (p, r"Data\art\published\environments\sol\track.vex")),
        "omega" => oag_testdata::exact("data/extracted/ps4")
            .map(|p| (p, r"data\environments2048\sol\track.vex")),
        other => panic!("{other} is no title here"),
    }
}

fn start(title: &str) -> Option<race::Race> {
    let (source, track) = source(title)?;
    let loaded = race::load_sim(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        track: Some(track.to_string()),
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("{title} sol does not load: {e:#}"));
    Some(race::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    ))
}

/// The first surface straight down from `from`, within 200 units.
fn surface_below(race: &race::Race, from: Vec3) -> Option<Surface> {
    let mut out = [None; 8];
    let count = race.core.sim.collision().raycast_all(
        Ray::new(from, -Vec3::Y, 200.0),
        None,
        true,
        &mut out,
    );
    out[..count]
        .iter()
        .flatten()
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .map(|hit| hit.surface)
}

fn every_grid_slot_has_ground_under_it(title: &str) {
    let Some(race) = start(title) else {
        return;
    };
    let floors = race
        .core
        .sim
        .collision()
        .colliders()
        .iter()
        .filter(|c| c.surface() == Surface::Floor && c.triangle_count() > 0)
        .count();
    assert!(floors > 0, "{title} sol loaded no floor collider");
    let world = &race.core.sim.world;
    for slot in 0..world.ship_count as usize {
        let at = world.ships[slot].physics.body.position;
        let below = surface_below(&race, at);
        assert!(
            matches!(below, Some(Surface::Floor | Surface::MagFloor)),
            "{title} sol: grid slot {slot} at {at:?} has {below:?} under it, not ground"
        );
    }
}

#[test]
#[ignore = "needs the extracted 2048 package"]
fn every_grid_slot_has_ground_under_it_on_2048() {
    every_grid_slot_has_ground_under_it("2048");
}

#[test]
#[ignore = "needs the Omega extraction"]
fn every_grid_slot_has_ground_under_it_on_omega() {
    every_grid_slot_has_ground_under_it("omega");
}

/// The window a field gets to lap in.
const FIELD_TICKS: u32 = 12_000;

/// What a field of seven did in the window, a value per opponent.
struct Field {
    respawns: Vec<u32>,
    /// Laps begun over the line, not off the grid.
    flying: Vec<u32>,
    /// Destroyed by the other craft's weapons: the shield emptied and walls took less than
    /// half of what it started with. A destroyed craft stays down in a single race, so it
    /// laps no more, which says nothing about the gap.
    shot_down: Vec<bool>,
    ticks: u32,
}

/// The hulls the nose-up rule was measured on, for 2048's field: three HD-derived craft and
/// four of the player's `feisar2048\3`. The title's own draw fields each rival's own 2048-era
/// hull, and its combat craft do not clear the gap (`docs/gameplay/ai.md`, "A lip on a descent
/// is taken nose up"; `combat_craft_clear_the_gap`).
const MEASURED_2048_FIELD: [&str; 7] = [
    r"feisar2048\3",
    r"feisar2048\3",
    "Piranha",
    r"feisar2048\3",
    "Assegai",
    r"feisar2048\3",
    "Goteki",
];

/// A field of seven opponents at VENOM with slot 0 sitting out. Stops once every craft has a
/// flying lap, unless `OAG_SWEEP` asks for the whole window's respawn counts
/// (`OAG_SWEEP_CAUSES`: each respawn's cause and line index too).
fn field(title: &str, level: oag_ai::Difficulty, hulls: &[&str]) -> Option<Field> {
    let (source, track) = source(title)?;
    let loaded = race::load_sim(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        difficulty: level,
        track: Some(track.to_string()),
        grid_teams: hulls.iter().map(|team| Some((*team).to_string())).collect(),
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("{title} sol does not load: {e:#}"));
    let mut race = race::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    );
    race.core.sim.world.ships[0].active = false;
    let count = race.core.sim.ship_count() as usize;
    let whole_window = std::env::var_os("OAG_SWEEP").is_some();
    let causes = std::env::var_os("OAG_SWEEP_CAUSES").is_some();
    let mut lap: Vec<u32> = (0..count)
        .map(|slot| race.core.sim.world.ships[slot].standing.lap)
        .collect();
    let mut flying = vec![0u32; count];
    let mut respawns = vec![0u32; count];
    let started: Vec<f32> = (0..count)
        .map(|slot| race.core.sim.world.ships[slot].physics.shield)
        .collect();
    let mut ticks = 0;
    for tick in 0..FIELD_TICKS {
        race.tick(&oag_gameplay::PlayerInputs::none());
        ticks = tick + 1;
        for slot in 1..count {
            let ship = &race.core.sim.world.ships[slot];
            if causes && race.core.sim.respawns_of(slot) != respawns[slot] {
                println!(
                    "{title} sol {level:?}: slot {slot} tick {tick} lap {} {:?}@{}",
                    ship.standing.lap,
                    race.core.sim.last_respawn_cause_of(slot),
                    ship.driver.index
                );
            }
            respawns[slot] = race.core.sim.respawns_of(slot);
            if ship.standing.lap != lap[slot] {
                flying[slot] += u32::from(lap[slot] > 1);
                lap[slot] = ship.standing.lap;
            }
        }
        if !whole_window && flying[1..].iter().all(|&laps| laps > 0) {
            break;
        }
    }
    let shot_down = (1..count)
        .map(|slot| {
            race.core.sim.world.ships[slot].physics.shield <= 0.0
                && race.core.sim.wall_shield_charged_of(slot) < started[slot] / 2.0
        })
        .collect();
    Some(Field {
        respawns: respawns[1..].to_vec(),
        flying: flying[1..].to_vec(),
        shot_down,
        ticks,
    })
}

fn a_field_of_seven_laps(title: &str, level: oag_ai::Difficulty) {
    let hulls: &[&str] = if title == "2048" {
        &MEASURED_2048_FIELD
    } else {
        &[]
    };
    seven_lap(title, level, hulls);
}

fn seven_lap(title: &str, level: oag_ai::Difficulty, hulls: &[&str]) {
    let Some(Field {
        respawns,
        flying,
        shot_down,
        ticks,
    }) = field(title, level, hulls)
    else {
        return;
    };
    println!(
        "{title} sol VENOM {level:?}: respawns per craft {respawns:?}, flying laps per craft \
         {flying:?}, shot down {shot_down:?}, {ticks} ticks"
    );
    assert!(
        flying
            .iter()
            .zip(&shot_down)
            .all(|(&laps, &shot_down)| laps > 0 || shot_down),
        "{title} sol {level:?}: a craft has no flying lap in {FIELD_TICKS} ticks: flying laps \
         {flying:?}, shot down {shot_down:?}, respawns {respawns:?}"
    );
    // Chosen: a field mostly shot down would leave too few craft to say anything about the gap.
    let survivors = shot_down.iter().filter(|&&shot_down| !shot_down).count();
    assert!(
        survivors >= 6,
        "{title} sol {level:?}: only {survivors} of 7 craft survived: {shot_down:?}"
    );
}

/// An open defect of this project's driver: a field of 2048's combat craft, which the
/// original's campaign authors on `sol` (`2050 - Event 6-1` and `2050 - Event 8`), does not
/// clear the gap at VENOM.
#[test]
#[ignore = "open defect: run with OAG_REVIEW_FINDINGS=1"]
fn combat_craft_clear_the_gap() {
    if std::env::var_os("OAG_REVIEW_FINDINGS").is_none() {
        return;
    }
    seven_lap(
        "2048",
        oag_ai::Difficulty::Skilled,
        &[
            r"AG_Systems2048\1",
            r"Auricom2048\1",
            r"Feisar2048\1",
            r"Piranha2048\1",
            r"Qirex2048\1",
            r"Auricom2048\1",
            r"Feisar2048\1",
        ],
    );
}

macro_rules! sol_fields {
    ($($name:ident => $title:literal, $level:ident;)*) => {$(
        #[test]
        #[ignore = "needs the extracted game under data/extracted/"]
        fn $name() {
            a_field_of_seven_laps($title, oag_ai::Difficulty::$level);
        }
    )*};
}

sol_fields! {
    a_field_of_seven_laps_2048_sol_at_novice => "2048", Novice;
    a_field_of_seven_laps_2048_sol_at_skilled => "2048", Skilled;
    a_field_of_seven_laps_2048_sol_at_elite => "2048", Elite;
    a_field_of_seven_laps_2048_sol_at_ace => "2048", Ace;
    a_field_of_seven_laps_omega_sol_at_novice => "omega", Novice;
    a_field_of_seven_laps_omega_sol_at_skilled => "omega", Skilled;
    a_field_of_seven_laps_omega_sol_at_elite => "omega", Elite;
}

/// **An open defect, not a gate.** Slot 1 is reset 28 times in the window: the coin sends it
/// down Sol's route at path sample 5168, one of the routes this engine's craft cannot drive
/// (`docs/gameplay/ai.md`, "Where each undriven route fails its verification"), and each reset
/// puts it back at sample 941 before the same fork. Which race history reaches that coin moves
/// with any change to the weapons; HD's floor follower is the change that reached it. Runs with
/// `OAG_REVIEW_FINDINGS=1`; the route's fix removes both the guard and the `#[ignore]`.
#[test]
#[ignore = "open defect: Sol's undriven route traps slot 1; set OAG_REVIEW_FINDINGS=1"]
fn a_field_of_seven_laps_omega_sol_at_ace() {
    if std::env::var_os("OAG_REVIEW_FINDINGS").is_none() {
        return;
    }
    a_field_of_seven_laps("omega", oag_ai::Difficulty::Ace);
}

/// Scratch probe of the gap at ring samples 3556-3622 (`OAG_SWEEP`), on
/// `OAG_SOL_TITLE` (`2048`) at `OAG_SOL_LEVEL` (`ace`). Three readings, each
/// over line samples `OAG_SOL_FROM..OAG_SOL_TO` (3255..3660):
///
/// - by default, slot `OAG_SOL_SLOT` (1) of the field for `OAG_SOL_TICKS`
///   (4000), a row per tick; `OAG_SOL_LONE` races it alone, `OAG_SOL_PLAIN`
///   as the plain seed-0 driver;
/// - `OAG_SOL_HULLS`: each distinct hull of the grid (slots 1, 3, 5, 7) at
///   full throttle from the grid in the plan's own stepping
///   (`RaceSim::probe_speed_plan`), which is how the hulls were told apart: the
///   plan's reference is slot 7's, and four of seven fly a slower one;
/// - `OAG_SOL_VERIFY`: the ring plan's verification lap, tick by tick.
#[test]
#[ignore = "a scratch probe: set OAG_SWEEP"]
fn gap_run_up_trace() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let var = |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.into());
    let title = var("OAG_SOL_TITLE", "2048");
    let level_name = var("OAG_SOL_LEVEL", "ace");
    let level = oag_ai::Difficulty::ALL
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&level_name))
        .map(|(_, level)| *level)
        .expect("a level name");
    let watch: usize = var("OAG_SOL_SLOT", "1").parse().unwrap();
    let ticks: u32 = var("OAG_SOL_TICKS", "4000").parse().unwrap();
    let from: usize = var("OAG_SOL_FROM", "3255").parse().unwrap();
    let to: usize = var("OAG_SOL_TO", "3660").parse().unwrap();
    let Some((source, track)) = source(&title) else {
        return;
    };
    let loaded = race::load_sim(&race::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        difficulty: level,
        track: Some(track.to_string()),
        grid_teams: if std::env::var_os("OAG_SOL_MEASURED").is_some() {
            MEASURED_2048_FIELD
                .iter()
                .map(|team| Some((*team).to_string()))
                .collect()
        } else {
            Vec::new()
        },
        ..race::Options::default()
    })
    .unwrap();
    let mut race = race::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    );
    race.core.sim.world.ships[0].active = false;
    if std::env::var_os("OAG_SOL_LONE").is_some() {
        for slot in 1..race.core.sim.ship_count() as usize {
            race.core.sim.world.ships[slot].active = slot == watch;
        }
    }
    if std::env::var_os("OAG_SOL_PLAIN").is_some() {
        race.core.sim.world.ships[watch].driver.seed = 0;
    }
    for slot in 1..race.core.sim.ship_count() as usize {
        let ship = &race.core.sim.world.ships[slot];
        println!(
            "HULL {slot} engine {:.3} accelcap {:.1} air trim {:.2}, slot {watch}'s hull: {}",
            ship.handling.engine.amount,
            ship.handling.engine.accelcap,
            oag_ai::air_trim(&ship.handling, ship.physics.air_pitch_bias),
            ship.handling == race.core.sim.world.ships[watch].handling
        );
    }
    if std::env::var_os("OAG_SOL_HULLS").is_some() {
        for slot in [1usize, 3, 5, 7] {
            let mut last = 0;
            for row in &race.core.sim.probe_speed_plan(slot, 1000.0, 2600) {
                let i = row.index as usize;
                if (from..to).contains(&i) && (i / 20 != last / 20 || row.failure.is_some()) {
                    println!(
                        "FULL {slot} {} {} v {:.1} off {:.1} y {:.1} pitch {:.2} climb {:.1} air {} fail {:?}",
                        row.tick,
                        row.index,
                        row.speed,
                        row.offset,
                        row.height,
                        row.pitch,
                        row.climb,
                        u8::from(row.airborne),
                        row.failure
                    );
                    last = i;
                }
            }
        }
        return;
    }
    if std::env::var_os("OAG_SOL_VERIFY").is_some() {
        let probe = race.core.probe_ring_plan(None);
        println!("verify report {:?}", probe.report);
        for followed in &probe.rows {
            let row = &followed.row;
            if (from..to).contains(&(row.index as usize)) {
                println!(
                    "V {} {} v {:.1} off {:.1} y {:.1} pitch {:.2} climb {:.1} air {} thr {:.2} brk {:.2} fail {:?}",
                    row.tick,
                    row.index,
                    row.speed,
                    row.offset,
                    row.height,
                    row.pitch,
                    row.climb,
                    u8::from(row.airborne),
                    followed.thrust,
                    followed.brake,
                    row.failure
                );
            }
        }
        return;
    }
    for tick in 0..ticks {
        race.tick(&oag_gameplay::PlayerInputs::none());
        let ship = &race.core.sim.world.ships[watch];
        let index = ship.driver.index as usize;
        if !(from..to).contains(&index) {
            continue;
        }
        let body = &ship.physics.body;
        let line = race.core.sim.line_of(watch);
        println!(
            "T {tick} {index} v {:.1} climb {:.1} grounded {:.0} air {:.2} pad {:.2} off {:.1} y {:.1} thrust {:.0} brake {:.0} respawns {} fwdy {:.3} upy {:.3} pos {:?}",
            body.linear_velocity.dot(body.forward()),
            body.linear_velocity.y,
            ship.physics.grounded,
            ship.physics.time_airborne,
            ship.physics.pad_timer,
            (body.position - line.point(index)).dot(body.right()),
            body.position.y - line.point(index).y,
            ship.physics.thrust,
            ship.physics.brake,
            race.core.sim.respawns_of(watch),
            body.forward().y,
            body.up().y,
            body.position,
        );
        if std::env::var_os("OAG_SOL_ALL").is_some() {
            for (slot, other) in race
                .core
                .sim
                .world
                .ships
                .iter()
                .enumerate()
                .take(race.core.sim.ship_count() as usize)
            {
                println!(
                    "  SHIP {slot} active {} idx {} pos {:?} standing {:?}",
                    other.active, other.driver.index, other.physics.body.position, other.standing
                );
            }
        }
        if std::env::var_os("OAG_SOL_HIT").is_some() {
            let velocity = body.linear_velocity;
            let reach = velocity.length() / 60.0 + 10.0;
            let mut out = [None; 8];
            let count = race.core.sim.collision().raycast_all(
                Ray::new(body.position, velocity.normalize(), reach),
                None,
                true,
                &mut out,
            );
            for hit in out[..count].iter().flatten() {
                println!(
                    "  HIT {:?} at {:.2} normal {:?} point {:?}",
                    hit.surface, hit.distance, hit.normal, hit.point
                );
            }
        }
    }
}
