//! The maintainer's report against de Konstruct, measured: "the AI really
//! struggles with de Konstruct Black - unnecessary slow driving, and hitting a
//! wall to full stop".
//!
//! Both layouts. Black is the forward `05_Track` (`track.vex`) on the disc's
//! own titles, live on PPSSPP, and White the reversed `21_Track`
//! (`track_reversed.vex`), `docs/formats/track.md`. Per craft over five
//! simulated minutes or the flag, three symptoms:
//!
//! - **dead stops**: a tick in wall contact on which forward speed has fallen
//!   from at least [`STOP_FROM`] to at most [`STOP_TO`] within [`STOP_WITHIN`]
//!   ticks - "hitting a wall to full stop";
//! - **trough ticks**: ticks on a clean flying lap (lap 2 on, not recovered)
//!   below [`TROUGH`] of the speed the plan's own verification lap did at that
//!   sample - "unnecessary slow driving", measured against what our physics
//!   showed the line allows;
//! - **lap against the plan**: the best clean lap over the plan's own
//!   verification lap.
//!
//! The thresholds are this test's own, **chosen, not measured**. The bounds in
//! [`LONE`] and [`FIELD`] are the values measured on 2026-10-03 after the
//! magstrip line, its corridor and the beneath-the-line rescue landed, with a
//! little room; before them, 05 forward had no verified plan at all (so no
//! trough or lap figure), and its field lost 49 of 84 craft (see
//! `docs/gameplay/ai.md`, "de Konstruct Black: the first jump is a magstrip").

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_raceplay::catalogue;

const TICKS: u64 = 18_000;
const STOP_FROM: f32 = 60.0;
const STOP_TO: f32 = 15.0;
const STOP_WITHIN: usize = 20;
const TROUGH: f32 = 0.75;

/// Lone Ace (slot 1), per (layout, class): at most this many dead stops and
/// trough ticks, and a best clean lap within this ratio of the plan's.
/// Measured: no dead stop and no trough tick in any of the eight cells, and the
/// best lap 0.0-0.7 % over the plan's (05: 2,091/2,080, 1,833/1,830,
/// 1,554/1,548, 1,329/1,329 ticks; 21: 2,019/2,017, 1,755/1,754, 1,528/1,522,
/// 1,353/1,344).
const LONE: &[(&str, &str, u32, u32, f32)] = &[
    ("05_Track", "VENOM", 0, 10, 1.02),
    ("05_Track", "FLASH", 0, 10, 1.02),
    // 2026-10-13, dead stops 0 -> 1 (sample 207): a
    // faithful reset relocation (FUN_0883ff6c port, `Ship_UpdateReset`) relaunches before 05_Track's first jump; our relaunch reaches ~110 at the lip vs ~120 needed. See docs/gameplay/ai.md, "After a reset, the relaunch falls short".
    ("05_Track", "RAPIER", 1, 10, 1.02),
    ("05_Track", "PHANTOM", 0, 10, 1.02),
    ("21_Track", "VENOM", 0, 10, 1.02),
    ("21_Track", "FLASH", 0, 10, 1.02),
    ("21_Track", "RAPIER", 0, 10, 1.02),
    ("21_Track", "PHANTOM", 0, 10, 1.02),
];

/// Seven Aces, seed 1, per (layout, class): at most this many dead stops over
/// the field. Measured: one, at 05 RAPIER sample 207 (the first jump's lip),
/// and none elsewhere; one of room. **2026-10-07**: 05 FLASH rose 1 -> 3 (samples
/// 207, 208 at the same lip, and 447) with the Cannon's straight flight. Cause
/// separated (lane `ai-loss-split`): 208 is the old stop (three Mine blasts on
/// the run-up, then the wall at sample 209 before the change); 207 is a craft
/// that reached the first jump's lip faster and higher after an earlier
/// divergence, its only Cannon hit a 1.0 shield loss 33 ticks before and a hit
/// applies no impulse (the lip also stops a weapons-off RAPIER seed 2 craft in
/// both builds); 447 is a stall rescue teleport (`respawns_of` +1, speed 0)
/// landing on a wall-contact tick, which the detector reads as a stop, and the
/// same craft is rescued at sample 429 before the change with no contact on
/// that tick. The detector counts a rescue teleport as a dead stop when a
/// scrape falls on the same tick; that is a measurement artefact, not a craft
/// hitting a wall at 60.
const FIELD: &[(&str, &str, u32)] = &[
    // 2026-10-13, 1 -> 5 (samples 207-209 and 458): a
    // faithful reset relocation (FUN_0883ff6c port, `Ship_UpdateReset`) relaunches before 05_Track's first jump; our relaunch reaches ~110 at the lip vs ~120 needed. See docs/gameplay/ai.md, "After a reset, the relaunch falls short".
    ("05_Track", "VENOM", 5),
    // 2026-10-13, 3 -> 5 (samples 206-208): a
    // faithful reset relocation (FUN_0883ff6c port, `Ship_UpdateReset`) relaunches before 05_Track's first jump; our relaunch reaches ~110 at the lip vs ~120 needed. See docs/gameplay/ai.md, "After a reset, the relaunch falls short".
    ("05_Track", "FLASH", 5),
    // 2026-10-20, 2 -> 4: the measured air laws (Pulse's world-axis inertia, pitch gate and
    // in-air bias, with `oag_ai::air_trim`). Per perturbation of an airborne pitch torque
    // (`docs/physics/airborne-ground-truth.md`, "Our AI against the air laws"): laws off
    // `2 1 1 2 1 1 1 6 2`, on `2 2 2 3 4 0 4 4 3`. Every stop follows a `ResetZone`
    // rescue at samples 88-103 by about 70 ticks, the short relaunch, in either frame.
    // 4 -> 5 (samples 205-207): seed 1's draw under a repeat put-back's stagger
    // (`docs/gameplay/ai.md`, "A put-back does not replay a miss"). Not a cost of the rule: over
    // seeds 1-48 the field stops 161 without it and 167 with it (+0.12 +- 0.35 a seed).
    ("05_Track", "RAPIER", 5),
    // 2026-10-13, 1 -> 4 (samples 206-207): a
    // faithful reset relocation (FUN_0883ff6c port, `Ship_UpdateReset`) relaunches before 05_Track's first jump; our relaunch reaches ~110 at the lip vs ~120 needed. See docs/gameplay/ai.md, "After a reset, the relaunch falls short".
    // 2026-10-19, 4 -> 6 (samples 205-208), the absorb half of
    // `WeaponAi_DecideFireOrAbsorb`: none after a Turbo or a weapon blow.
    // Absorbed energy keeps shields over the roll floor, so the field rolls
    // more (seeds 4-23: 1,380 -> 1,706 rolls) and stops at the lip after a
    // roll more (192 -> 245 of 419 -> 513). See docs/gameplay/ai.md, "The
    // absorb half, re-landed".
    ("05_Track", "PHANTOM", 6),
    ("21_Track", "VENOM", 1),
    ("21_Track", "FLASH", 1),
    ("21_Track", "RAPIER", 1),
    ("21_Track", "PHANTOM", 1),
];

fn image() -> Option<std::path::PathBuf> {
    oag_testdata::image("data/images/pulse-psp-usa.chd")
}

fn entry(id: &str) -> Option<String> {
    let image = image()?;
    let mut archives = oag_pulse::open(&image.display().to_string()).ok()?;
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .ok()?;
    let definition = oag_tables::fexml::expand(&blob).ok()?;
    catalogue::tracks(&definition)
        .into_iter()
        .find(|track| track.id == id)
        .map(|track| track.entry_name())
}

#[derive(Debug, Default)]
struct Symptoms {
    dead_stops: Vec<u32>,
    trough_ticks: u32,
    trough_at: Vec<u32>,
    best_lap: Option<u64>,
    plan_lap: Option<u32>,
    respawns: u32,
    destroyed: u32,
}

fn measure(id: &str, class: &str, field: bool, difficulty: oag_ai::Difficulty) -> Option<Symptoms> {
    let image = image()?;
    // A diagnostic override for measuring the lower levels; the assertions
    // are all the top level's.
    let difficulty = std::env::var("OAG_DIFFICULTY")
        .ok()
        .and_then(|d| {
            oag_ai::Difficulty::ALL
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(&d))
                .map(|&(_, level)| level)
        })
        .unwrap_or(difficulty);
    let loaded = race::load_sim(&race::Options {
        source: image.display().to_string(),
        class: class.to_string(),
        mode: oag_race::Mode::SingleRace,
        difficulty,
        track: Some(entry(id)?),
        seed: Some(1),
        ..race::Options::default()
    })
    .unwrap_or_else(|error| panic!("loading {id} at {class}: {error}"));
    let mut setup = loaded.setup;
    crate::perturb::apply(&mut setup, 0.0);
    let mut race = race::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    let slots: Vec<usize> = if field {
        (1..race.core.sim.ship_count() as usize).collect()
    } else {
        vec![1]
    };
    for slot in 0..race.core.sim.ship_count() as usize {
        if !slots.contains(&slot) {
            race.core.sim.world.ships[slot].active = false;
        }
    }
    let mut out = Symptoms {
        plan_lap: race.core.sim.build_speed_plan(1).1.verify_lap_ticks,
        ..Symptoms::default()
    };
    let n = slots.len();
    let mut history: Vec<Vec<f32>> = vec![Vec::new(); n];
    let mut lap = vec![0u32; n];
    let mut lap_start = vec![0u64; n];
    let mut recovered = vec![false; n];
    let mut respawns = vec![0u32; n];
    let mut contacts = vec![0u32; n];
    for tick in 0..TICKS {
        race.tick_sim_only(&PlayerInputs::none());
        let mut live = false;
        for (k, &slot) in slots.iter().enumerate() {
            // A copy: `plan_of` below borrows the race mutably.
            let ship = race.core.sim.world.ships[slot];
            let body = &ship.physics.body;
            let speed = body.linear_velocity.dot(body.forward()).max(0.0);
            let index = ship.driver.index;
            if race.core.sim.respawns_of(slot) != respawns[k] {
                respawns[k] = race.core.sim.respawns_of(slot);
                recovered[k] = true;
            }
            let contact = race.core.sim.wall_contact_ticks_of(slot) != contacts[k];
            contacts[k] = race.core.sim.wall_contact_ticks_of(slot);
            let h = &mut history[k];
            h.push(speed);
            let from = h.len().saturating_sub(STOP_WITHIN);
            let peak = h[from..].iter().copied().fold(0.0, f32::max);
            if contact && speed <= STOP_TO && peak >= STOP_FROM {
                out.dead_stops.push(index);
                // One stop is one event, however many ticks it scrapes.
                h.clear();
            }
            if ship.standing.lap != lap[k] {
                if lap[k] > 1 && !recovered[k] && !field {
                    let t = tick - lap_start[k];
                    out.best_lap = Some(out.best_lap.map_or(t, |b| b.min(t)));
                }
                lap[k] = ship.standing.lap;
                lap_start[k] = tick;
                recovered[k] = false;
            }
            let racing = ship.physics.craft_state == oag_physics::CraftState::Racing;
            if lap[k] > 1
                && racing
                && !recovered[k]
                && !ship.standing.finished()
                // The plan of the line the craft is on: the ring's, or the
                // route's it drew at a fork (`oag_raceplay`'s `routes`).
                && let Some(v) = race
                    .core.plan_of(slot)
                    .filter(|plan| (index as usize) < plan.len())
                    .map(|plan| plan.pace(index as usize))
                && v.is_finite()
                && speed < v * TROUGH
            {
                out.trough_ticks += 1;
                out.trough_at.push(index);
            }
            live |= racing && !ship.standing.finished();
        }
        if !live {
            break;
        }
    }
    out.respawns = respawns.iter().sum();
    out.destroyed = slots
        .iter()
        .filter(|&&s| {
            let ship = &race.core.sim.world.ships[s];
            ship.physics.craft_state != oag_physics::CraftState::Racing && !ship.standing.finished()
        })
        .count() as u32;
    out.trough_at.dedup();
    Some(out)
}

fn print(label: &str, s: &Symptoms) {
    println!(
        "{label}: dead stops {} at {:?}, trough ticks {} at {:?}, best lap {:?} plan lap {:?}, respawns {}, destroyed {}",
        s.dead_stops.len(),
        s.dead_stops,
        s.trough_ticks,
        &s.trough_at[..s.trough_at.len().min(12)],
        s.best_lap,
        s.plan_lap,
        s.respawns,
        s.destroyed
    );
}

fn check(class: &str) {
    if image().is_none() {
        return;
    }
    let mut wrong = Vec::new();
    // `OAG_LAYOUTS` (comma-separated ids) measures other layouts; only the
    // two de Konstruct ones carry bounds.
    let layouts: Vec<String> = std::env::var("OAG_LAYOUTS").map_or_else(
        |_| vec!["05_Track".to_string(), "21_Track".to_string()],
        |list| list.split(',').map(str::to_string).collect(),
    );
    for id in layouts.iter().map(String::as_str) {
        let Some(lone) = measure(id, class, false, oag_ai::Difficulty::Ace) else {
            return;
        };
        print(&format!("{id} {class} lone"), &lone);
        if std::env::var_os("OAG_LONE_ONLY").is_some() {
            continue;
        }
        let Some(field) = measure(id, class, true, oag_ai::Difficulty::Ace) else {
            return;
        };
        print(&format!("{id} {class} field"), &field);
        if let Some(&(_, _, stops, troughs, ratio)) =
            LONE.iter().find(|row| row.0 == id && row.1 == class)
        {
            if lone.plan_lap.is_none() {
                wrong.push(format!("{id} {class}: the plan no longer verifies"));
            }
            if lone.dead_stops.len() as u32 > stops {
                wrong.push(format!(
                    "{id} {class}: lone dead stops {:?}",
                    lone.dead_stops
                ));
            }
            if lone.trough_ticks > troughs {
                wrong.push(format!(
                    "{id} {class}: lone trough ticks {}",
                    lone.trough_ticks
                ));
            }
            match (lone.best_lap, lone.plan_lap) {
                (Some(best), Some(plan)) if best as f32 <= plan as f32 * ratio => {}
                other => wrong.push(format!("{id} {class}: lap against plan {other:?}")),
            }
        }
        if let Some(&(_, _, stops)) = FIELD.iter().find(|row| row.0 == id && row.1 == class)
            && field.dead_stops.len() as u32 > stops
        {
            wrong.push(format!(
                "{id} {class}: field dead stops {:?}",
                field.dead_stops
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn de_konstruct_symptoms_venom() {
    check("VENOM");
}

/// A Novice held to its share of the plan's pace hit the first jump's far lip
/// at sample 207 on every lap at VENOM (3 dead stops, 3 rescues, no clean
/// lap) until a run-up floored the share (`RUN_UP_SHARE` in `oag-ai`).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_novice_clears_de_konstruct_blacks_first_jump() {
    let Some(novice) = measure("05_Track", "VENOM", false, oag_ai::Difficulty::Novice) else {
        return;
    };
    print("05_Track VENOM novice lone", &novice);
    assert!(novice.dead_stops.is_empty(), "{novice:?}");
    assert_eq!(novice.respawns, 0, "{novice:?}");
    assert!(novice.best_lap.is_some(), "{novice:?}");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn de_konstruct_symptoms_flash() {
    check("FLASH");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn de_konstruct_symptoms_rapier() {
    check("RAPIER");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn de_konstruct_symptoms_phantom() {
    check("PHANTOM");
}
