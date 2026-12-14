//! A full field spreads across both sides of every fork, and no craft gains or
//! loses a lap doing it.
//!
//! **The maintainer's observation, as an assertion**: before 2026-10-05 every
//! craft followed the ring and so took the same side at every fork. The
//! original flips a fair coin per craft per fork (`Ai_ChooseBranch`,
//! `0x08854920`, `docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`),
//! so over a few laps of a full grid every way round should be taken. Drop the
//! coin (`oag_raceplay`'s `steer_branching`) and every fork reads "ring only".
//!
//! **`#[ignore]`d and never run in CI**: it needs the Pulse disc and the 2048
//! package. Run with `just test-data`.

use std::collections::BTreeMap;

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

/// What a field did at the forks: per pre-fork path, how often each line was
/// chosen (`0` the ring, `k` route `k - 1`).
#[derive(Debug, Default)]
struct Forks {
    chosen: BTreeMap<u16, BTreeMap<u16, u32>>,
    laps: Vec<u32>,
    /// Craft destroyed during the run, left out of the lap check. Altima's
    /// slot 5 is destroyed on lap 1 with or without routes (checked by
    /// disabling the coin, 2026-10-05), so it is the race, not the forks.
    wrecked: Vec<bool>,
}

/// Runs a full grid, the player's craft on autopilot, for `ticks`, tallying
/// every decision and checking the lap count as it goes.
fn run(source: &str, track: &str, ticks: u32, ribbon: bool) -> Option<(Forks, usize)> {
    let loaded = race::load_sim(&race::Options {
        source: source.to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(track.to_string()),
        ribbon,
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("loading {track}: {e:#}"));
    let mut setup = loaded.setup;
    crate::perturb::apply(&mut setup, 0.0);
    let mut race = race::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    race.core.sim.set_autopilot(true);
    let count = race.core.sim.ship_count() as usize;
    assert!(count >= 2, "{track}: no field to split");
    let routes = race.core.sim.route_count();
    let mut forks = Forks::default();
    let mut decided = vec![0u16; count];
    let mut laps: Vec<u32> = (0..count)
        .map(|s| race.core.sim.world.ships[s].standing.lap)
        .collect();
    for tick in 0..ticks {
        race.tick_sim_only(&PlayerInputs::none());
        for slot in 0..count {
            let ship = &race.core.sim.world.ships[slot];
            let branching = ship.driver.branching;
            if branching.decided_at != 0 && branching.decided_at != decided[slot] {
                *forks
                    .chosen
                    .entry(branching.decided_at - 1)
                    .or_default()
                    .entry(if branching.pending != 0 {
                        branching.pending
                    } else {
                        branching.route
                    })
                    .or_default() += 1;
            }
            decided[slot] = branching.decided_at;
            // A lap is counted one at a time and never taken back.
            let lap = ship.standing.lap;
            assert!(
                lap == laps[slot] || lap == laps[slot] + 1,
                "{track}: slot {slot} went from lap {} to {lap} at tick {tick} \
                 (route {}, progress {:?})",
                laps[slot],
                branching.route,
                ship.standing.progress
            );
            laps[slot] = lap;
        }
    }
    forks.laps = laps;
    forks.wrecked = (0..count)
        .map(|s| {
            race.core.sim.world.ships[s].physics.craft_state != oag_physics::CraftState::Racing
        })
        .collect();
    for slot in 0..count {
        let ship = &race.core.sim.world.ships[slot];
        println!(
            "{track}: slot {slot} lap {} route {} respawns {} state {:?} progress {:?} index {}",
            ship.standing.lap,
            ship.driver.branching.route,
            race.core.sim.respawns_of(slot),
            ship.physics.craft_state,
            ship.standing.progress,
            ship.driver.index
        );
    }
    Some((forks, routes))
}

/// Both sides of every fork were taken, and the field's lap counts agree.
fn assert_split(track: &str, forks: &Forks, routes: usize, forks_expected: usize) {
    println!(
        "{track}: {routes} route(s), decisions {:?}, laps {:?}",
        forks.chosen, forks.laps
    );
    assert_eq!(
        forks.chosen.len(),
        forks_expected,
        "{track}: decisions were made at {} fork(s): {:?}",
        forks.chosen.len(),
        forks.chosen
    );
    for (pre_fork, lines) in &forks.chosen {
        assert!(
            lines.contains_key(&0),
            "{track}: nobody stayed on the ring at the fork after path {pre_fork}: {lines:?}"
        );
        assert!(
            lines.keys().any(|&line| line != 0),
            "{track}: nobody took a route at the fork after path {pre_fork}: {lines:?}"
        );
    }
    // Nobody gained or lost a whole lap on a route: a field driving the same
    // physics finishes within a lap of itself over a few laps.
    let running = || {
        forks
            .laps
            .iter()
            .zip(&forks.wrecked)
            .filter(|(_, wrecked)| !**wrecked)
            .map(|(lap, _)| *lap)
    };
    let min = running().min().unwrap_or(0);
    let max = running().max().unwrap_or(0);
    assert!(
        min >= 2,
        "{track}: a craft only reached lap {min}: {:?}",
        forks.laps
    );
    assert!(
        max - min <= 1,
        "{track}: laps spread {min}..={max}: {:?}",
        forks.laps
    );
}

#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn a_pulse_field_splits_at_the_fork_on_05_track() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let source = image.display().to_string();
    let mut archives = oag_pulse::open(&source).expect("mounting the disc");
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::expand(&blob).expect("expanding it");
    let track = race::catalogue::tracks(&definition)
        .into_iter()
        .find(|t| t.id == "05_Track" && !t.reversed)
        .expect("05_Track is on the disc")
        .entry_name();
    let Some((forks, routes)) = run(&source, &track, 60 * 150, false) else {
        return;
    };
    assert_eq!(routes, 1, "05_Track forks once");
    assert_split("05_Track", &forks, routes, 1);
}

#[test]
#[ignore = "needs the decrypted 2048 package in data/extracted/vita/"]
fn a_2048_field_splits_at_both_forks_on_altima() {
    let Some(source) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let source = source.display().to_string();
    let Some((forks, routes)) = run(&source, oag_2048::race::DEFAULT_TRACK, 60 * 210, true) else {
        return;
    };
    assert_eq!(routes, 2, "altima forks twice");
    assert_split("altima", &forks, routes, 2);
}

/// A craft whose driver chose the route but that is physically on the ring's
/// side of the fork - shoved across the divider - follows the ring rather
/// than steering back through the wall: `Ai_ChooseBranch`'s re-commit
/// (`0x08854ae4`). Without it the driver would aim at a line up to 108 units
/// away on `05_Track`.
#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn a_craft_shoved_onto_the_other_side_of_a_fork_follows_that_side() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let source = image.display().to_string();
    let mut archives = oag_pulse::open(&source).expect("mounting the disc");
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::expand(&blob).expect("expanding it");
    let track = race::catalogue::tracks(&definition)
        .into_iter()
        .find(|t| t.id == "05_Track" && !t.reversed)
        .expect("05_Track is on the disc")
        .entry_name();
    let loaded = race::load_sim(&race::Options {
        source,
        mode: oag_race::Mode::SingleRace,
        track: Some(track),
        ..race::Options::default()
    })
    .expect("loading 05_Track");
    let mut setup = loaded.setup;
    crate::perturb::apply(&mut setup, 0.0);
    let mut race = race::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    for slot in 2..8 {
        race.core.sim.world.ships[slot].active = false;
    }

    // The ring point in the bypassed stretch furthest from the route.
    let course = race.core.sim.course().expect("a ring").clone();
    let route = &course.routes()[0];
    let n = course.len();
    let span = (route.merge + n - route.split) % n;
    let (ring_at, stray) = (0..span)
        .map(|i| (route.split + i) % n)
        .map(|i| {
            let p = course.position(i).expect("in range");
            let d = route
                .positions
                .iter()
                .map(|q| (*q - p).length())
                .fold(f32::INFINITY, f32::min);
            (i, d)
        })
        .fold((0, 0.0f32), |a, b| if b.1 > a.1 { b } else { a });
    assert!(
        stray > 50.0,
        "the route never leaves the ring's side: {stray:.1}"
    );

    let on_route = race.core.sim.line_of(1).len() - route.len() / 2;
    let position = course.position(ring_at).expect("in range");
    let tangent = course.tangent(ring_at).expect("in range");
    {
        let ship = &mut race.core.sim.world.ships[1];
        ship.driver.branching = oag_ai::branch::Branching {
            route: 1,
            decided_at: 0,
            entered: true,
            visits: 1,
            pending: 0,
        };
        ship.driver.index = on_route as u32;
        ship.physics.body.position = position;
        ship.physics.body.linear_velocity = tangent * 50.0;
    }
    // Placed at the ring's centre line, the craft drops onto its hover height
    // first, and no re-commit runs in the air; then it waits for its
    // round-robin tick, one in eight.
    for _ in 0..60 {
        race.tick_sim_only(&PlayerInputs::none());
        if race.core.sim.world.ships[1].driver.branching.route != 1 {
            break;
        }
    }
    let branching = race.core.sim.world.ships[1].driver.branching;
    assert_eq!(
        branching.route, 0,
        "a craft {stray:.0} units from its route, on the ring, still follows the route"
    );
}

/// `05_Track` forward's entry name on the Pulse disc, and the disc's path.
fn pulse_05_track() -> Option<(String, String)> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let source = image.display().to_string();
    let mut archives = oag_pulse::open(&source).expect("mounting the disc");
    let blob = archives
        .read_name(oag_pulse::names::GAME_PLUGIN_DEFINITION)
        .expect("the game plugin definition");
    let definition = oag_tables::fexml::expand(&blob).expect("expanding it");
    let track = race::catalogue::tracks(&definition)
        .into_iter()
        .find(|t| t.id == "05_Track" && !t.reversed)
        .expect("05_Track is on the disc")
        .entry_name();
    Some((source, track))
}

/// The re-commit's placement score reproduces the original's own two scores at five
/// captured re-commits on `05_Track` (`scripts/psp-fork-recommit.py` captures 3-5;
/// `docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`, "The score is height,
/// not distance along" and "The re-commit scores a projected record against a control
/// point"): `f20`, the craft against its lap cursor's record on path 0, projected onto
/// the curve, and `f12`, the craft against path 1's control point nearest that record's
/// control point. The craft is on path 1's deck, under path 0, so `f20` is its height
/// below path 0's lifted surface; scored along the tangent it reads under 3. Scored at
/// the nearest spline samples instead, `f20` is up to 0.044 out and `f12` 0.105.
#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn the_fork_score_is_the_originals_at_its_captured_re_commits() {
    use oag_core::math::Vec3;
    let Some((source, track)) = pulse_05_track() else {
        return;
    };
    let loaded = race::load_sim(&race::Options {
        source,
        mode: oag_race::Mode::SingleRace,
        track: Some(track),
        ..race::Options::default()
    })
    .expect("loading 05_Track");
    let race = race::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    );
    let spline = race.core.sim.spline();
    // A path's control points, as the spline lays them out: four samples a point.
    let points = |path: u16| -> Vec<usize> {
        (0..spline.len())
            .filter(|&i| spline.path_of(i) == Some(path))
            .step_by(4)
            .collect()
    };
    let (primary, alternate) = (points(0), points(1));
    assert_eq!(
        (primary.len(), alternate.len()),
        (254, 258),
        "05_Track's two sides"
    );
    // (cursor point on path 0, craft position, f20, f12), as captured.
    let hits = [
        (52, [-661.84, 31.78, -510.53], 38.905, 0.518),
        (50, [-651.21, 33.89, -519.32], 32.769, 0.871),
        (45, [-612.13, 41.41, -520.16], 11.549, 3.080),
        (43, [-603.78, 41.88, -517.36], 8.076, 2.616),
        (56, [-688.37, 29.26, -507.47], 50.888, 1.625),
    ];
    for (point, position, f20, f12) in hits {
        let position = Vec3::from(position);
        let (own, cursor) =
            race::fork_own_score(spline, primary[point], position).expect("a record on path 0");
        let query = Vec3::from_array(spline.control(0, cursor).expect("in range").lifted_pos());
        let sibling = (0..alternate.len())
            .filter_map(|k| spline.control(1, k))
            .min_by(|a, b| {
                let da = Vec3::from_array(a.lifted_pos()).distance_squared(query);
                let db = Vec3::from_array(b.lifted_pos()).distance_squared(query);
                da.total_cmp(&db)
            })
            .expect("path 1 has points");
        let there = race::fork_point_score(sibling, position);
        assert!(
            cursor == point && (own - f20).abs() < 0.01 && (there - f12).abs() < 0.01,
            "cursor point {point} (ours {cursor}): own {own:.3} against the original's {f20}, \
             sibling {there:.3} against {f12}"
        );
    }
}

/// A craft committed to the ring that comes down onto route 1's deck under it is
/// moved onto route 1 at touchdown, as the original moves it (at its first check,
/// one tick in eight; `ai-branch-choice.md`, "Re-commits on `05_Track`, measured").
/// The original's driver at level 0, as that capture ran, Elite, seed 3, over 1,500
/// ticks: four craft land on the deck and every re-commit is one of them. Scored along
/// the tangent each waited 188-213 ticks on the deck; scored at the best point over the
/// sibling's stretch, a craft at the merge flipped between the two sides every tick
/// from tick 1,238.
/// One re-commit a run saw: the craft, the tick, the routes it moved between,
/// whether it was in the air, how long since it last touched down, and where.
#[derive(Debug)]
struct Recommit {
    slot: usize,
    tick: u64,
    from: u16,
    to: u16,
    airborne: bool,
    after_touchdown: Option<u64>,
    position: [f32; 3],
}

/// The field's re-commits over `ticks` of a Single Race at VENOM, the player
/// parked; `original` flies the original's driver at level 0.
fn recommits(
    source: String,
    track: String,
    difficulty: oag_ai::Difficulty,
    seed: u64,
    ticks: u64,
    original: bool,
) -> Vec<Recommit> {
    let loaded = race::load_sim(&race::Options {
        source,
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        difficulty,
        track: Some(track),
        seed: Some(seed),
        ..race::Options::default()
    })
    .expect("loading the circuit");
    let mut race = race::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    );
    if original {
        assert!(race.core.sim.use_original_ai(None, 0));
    }
    let count = race.core.sim.ship_count() as usize;
    let mut touchdown = vec![None::<u64>; count];
    let mut airborne = vec![false; count];
    let mut seen = vec![0u32; count];
    let mut route = vec![0u16; count];
    let mut events = Vec::new();
    for tick in 1..=ticks {
        race.tick_sim_only(&PlayerInputs::none());
        for slot in 0..count {
            let ship = &race.core.sim.world.ships[slot];
            let up = ship.physics.time_airborne > 0.0;
            if airborne[slot] && !up {
                touchdown[slot] = Some(tick);
            }
            airborne[slot] = up;
            let now = race.core.sim.recommits_of(slot);
            if now > seen[slot] {
                seen[slot] = now;
                events.push(Recommit {
                    slot,
                    tick,
                    from: route[slot],
                    to: ship.driver.branching.route,
                    airborne: up,
                    after_touchdown: touchdown[slot].map(|t| tick - t),
                    position: ship.physics.body.position.to_array(),
                });
            }
            route[slot] = ship.driver.branching.route;
        }
    }
    events
}

#[test]
#[ignore = "needs the Pulse disc in data/images/"]
fn a_craft_landing_on_the_other_side_of_05_tracks_fork_follows_it_at_touchdown() {
    /// The original runs `Ai_ChooseBranch` one tick in eight, so a re-commit
    /// comes at most seven ticks after the touchdown it follows.
    const WITHIN: u64 = 8;
    let Some((source, track)) = pulse_05_track() else {
        return;
    };
    let events = recommits(source, track, oag_ai::Difficulty::Elite, 3, 1_500, true);
    assert!(events.len() >= 4, "four landings on the deck: {events:?}");
    for e in &events {
        assert!(
            e.to == 1 && e.after_touchdown.is_some_and(|d| d <= WITHIN),
            "slot {} re-committed onto route {} {:?} ticks after touchdown: {events:?}",
            e.slot,
            e.to,
            e.after_touchdown
        );
        // **Not in the air** (ours, `RaceSim::recommit`): the original's
        // captured re-commits all came within 5 of the deck.
        assert!(
            !e.airborne,
            "slot {} re-committed in the air: {e:?}",
            e.slot
        );
    }
    // **One tick in eight, phased by the racer's index** (`racer+0x360`,
    // `0x08854930`): every craft's re-commit falls on `tick - slot` of one
    // residue modulo eight.
    let phase = |e: &Recommit| (e.tick + 8 - (e.slot as u64 % 8)) % 8;
    assert!(
        events.iter().all(|e| phase(e) == phase(&events[0])),
        "re-commits off the round robin: {:?}",
        events.iter().map(|e| (e.slot, e.tick)).collect::<Vec<_>>()
    );
}

/// The original re-commits a ring craft onto route 1 just short of `05_Track`'s
/// merge, 9 times in 262 passages, at x -736 to -705, z 177-206
/// (`docs/ghidra/functions/psp-pulse-usa/ai-branch-choice.md`, "Re-commits on
/// `05_Track`"). **An open defect, not a gate:** there the two lines run within a
/// track width of each other, and the mouth rule (ours, kept for 2048 `sol`) skips a
/// sibling that close, so ours makes none. Runs with `OAG_REVIEW_FINDINGS=1`; dropping
/// the mouth rule turns it green and 2048 sol at Skilled red.
#[test]
#[ignore = "open defect: the mouth rule skips 05's pre-merge re-commit; set OAG_REVIEW_FINDINGS=1"]
fn a_craft_short_of_05_tracks_merge_is_re_committed_as_the_original_does() {
    if std::env::var_os("OAG_REVIEW_FINDINGS").is_none() {
        return;
    }
    let Some((source, track)) = pulse_05_track() else {
        return;
    };
    let events = recommits(source, track, oag_ai::Difficulty::Elite, 2, 1_400, true);
    let pre_merge: Vec<&Recommit> = events
        .iter()
        .filter(|e| {
            let [x, _, z] = e.position;
            (-740.0..=-690.0).contains(&x) && (170.0..=220.0).contains(&z)
        })
        .collect();
    assert!(
        !pre_merge.is_empty() && pre_merge.iter().all(|e| e.from == 0 && e.to == 1),
        "no ring-to-route re-commit short of the merge: {events:?}"
    );
}

/// At Omega `park`'s fork mouth our craft runs just over the ring's edge, so the
/// ring's record scores it about 1.1 and route 3's control point a hair better (0.91).
/// A strict compare moves it onto route 3 while it drives the ring, and our driver then
/// steers for route 3 for about 50 ticks. `RECOMMIT_MARGIN` (ours) holds it on the ring
/// (`docs/gameplay/ai.md`, "The re-commit's guards").
#[test]
#[ignore = "needs the Omega package in data/images/"]
fn a_near_tie_at_omega_parks_fork_mouth_keeps_the_ring() {
    let Some(image) = oag_testdata::exact("data/images/omega-ps4-eu.pkg") else {
        return;
    };
    let events = recommits(
        image.display().to_string(),
        r"Data\Environments2048\park\track.vex".to_string(),
        oag_ai::Difficulty::Elite,
        1,
        1_000,
        false,
    );
    let at_mouth: Vec<&Recommit> = events
        .iter()
        .filter(|e| e.from == 0 && e.to == 3 && e.position[0] < 850.0)
        .collect();
    assert!(
        at_mouth.is_empty(),
        "re-committed onto route 3 at the mouth: {at_mouth:?}"
    );
}

/// 2048 sets every opponent's turn flag every tick (`racer+0x988`, measured 308 of 308
/// on Vita3K; `docs/ghidra/functions/vita-2048-eu-v104/ai-controls.md`), and its
/// `Ai_ChooseBranch` gates on that flag (`0x8119ae9e`), so its re-commit is not held
/// to a round robin: a field's re-commits fall on more than one residue of
/// `tick - slot` modulo eight.
#[test]
#[ignore = "needs the decrypted 2048 package in data/extracted/vita/"]
fn wipeout_2048s_re_commit_runs_every_tick() {
    let Some(vita) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    // Long enough for three re-commits: a field that no longer shoves its craft off their
    // routes re-commits rarely (2 by tick 2,300 on seed 3, 3 by 3,000). With the contact push
    // reaching the aim through the lane ring (`docs/gameplay/ai.md`, "The push reaches the aim
    // through the original's lane ring") the third comes between 4,000 and 6,000.
    let events = recommits(
        vita.display().to_string(),
        r"Data\art\published\environments\cathedral\track.vex".to_string(),
        oag_ai::Difficulty::Elite,
        3,
        6_000,
        false,
    );
    let phases: std::collections::BTreeSet<u64> = events
        .iter()
        .map(|e| (e.tick + 8 - (e.slot as u64 % 8)) % 8)
        .collect();
    assert!(
        events.len() >= 3 && phases.len() >= 2,
        "re-commits held to one round-robin phase: {:?}",
        events.iter().map(|e| (e.slot, e.tick)).collect::<Vec<_>>()
    );
}
