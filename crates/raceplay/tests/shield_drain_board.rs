//! Scratch board: where Pure's own craft on Chenghou lose their shield, by source.
//!
//! `#[ignore]`d and gated on `OAG_SWEEP`; prints one `DRAIN` line per craft and a `TOTAL`.
//! Every per-tick pool change is charged to the first source that moved that tick: a barrel
//! roll (`rolls_armed_of`), a wall charge, a craft bump, a weapon, else `other`/`gain`.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

#[test]
#[ignore = "scratch board; set OAG_SWEEP"]
fn shield_drain_by_source() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let (Some(pure), Some(pulse)) = (
        oag_testdata::image("data/images/pure-psp-usa.chd"),
        oag_testdata::image("data/images/pulse-psp-usa.chd"),
    ) else {
        return;
    };
    let seeds: u64 = std::env::var("OAG_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let track = std::env::var("OAG_TRACK")
        .unwrap_or_else(|_| r"Data\Environments\04_Chenghou_Project\track.vex".into());
    let craft = std::env::var("OAG_CRAFT_TITLE").unwrap_or_else(|_| "pure".into());
    let craft_path = if craft == "pure" { &pure } else { &pulse };
    let mut sums = [0.0f32; 8];
    let mut n = 0.0f32;
    let mut rolls = 0.0f32;
    for seed in 1..=seeds {
        let loaded = race::load_sim(&race::Options {
            source: if std::env::var("OAG_SOURCE").as_deref() == Ok("pulse") {
                pulse.display().to_string()
            } else {
                pure.display().to_string()
            },
            class: "PHANTOM".into(),
            mode: oag_race::Mode::SingleRace,
            difficulty: oag_ai::Difficulty::Elite,
            track: Some(track.clone()),
            seed: Some(seed),
            craft_source: Some(craft_path.display().to_string()),
            weapons_override: Some(false),
            ..race::Options::default()
        })
        .expect("load");
        let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
        if std::env::var("OAG_AI").as_deref() != Ok("ours") {
            assert!(race.core.sim.use_original_ai(None, 3), "original driver");
        }
        let count = race.core.sim.ship_count() as usize;
        let player = race.core.sim.world.human_slots().next().unwrap_or(0);
        let measured: Vec<usize> = (0..count).filter(|s| *s != player).collect();
        let mut prev: Vec<f32> = measured
            .iter()
            .map(|s| race.core.sim.world.ships[*s].physics.shield)
            .collect();
        let start = prev.clone();
        // wall, pair, weapon, roll, respawn-tick, other-loss, gain
        let mut by = vec![[0.0f32; 7]; count];
        let mut last = vec![(0.0f32, 0.0f32, 0.0f32, 0u32, 0u32); count];
        let mut samples: Vec<(usize, u64, f32, &'static str)> = Vec::new();
        for tick in 1..=16_000u64 {
            race.tick_sim_only(&PlayerInputs::none());
            let sim = &race.core.sim;
            for (i, &slot) in measured.iter().enumerate() {
                let now = sim.world.ships[slot].physics.shield;
                let d = now - prev[i];
                prev[i] = now;
                let cur = (
                    sim.wall_shield_charged_of(slot),
                    sim.pair_shield_lost_of(slot),
                    sim.weapon_shield_lost_of(slot),
                    sim.rolls_armed_of(slot),
                    sim.respawns_of(slot),
                );
                let l = last[slot];
                last[slot] = cur;
                if d.abs() < 1e-6 {
                    continue;
                }
                let (k, name) = if d > 0.0 {
                    (6, "gain")
                } else if cur.3 > l.3 {
                    (3, "roll")
                } else if cur.0 > l.0 {
                    (0, "wall")
                } else if cur.1 > l.1 {
                    (1, "pair")
                } else if cur.2 > l.2 {
                    (2, "weapon")
                } else if cur.4 > l.4 {
                    (4, "respawn")
                } else {
                    (5, "other")
                };
                by[slot][k] += -d;
                if k == 5 && samples.len() < 12 {
                    samples.push((slot, tick, d, name));
                }
            }
            if measured.iter().all(|s| {
                let sh = &sim.world.ships[*s];
                sh.standing.finished() || sh.physics.craft_state != oag_physics::CraftState::Racing
            }) {
                break;
            }
        }
        let sim = &race.core.sim;
        for (i, &slot) in measured.iter().enumerate() {
            let b = by[slot];
            println!(
                "DRAIN seed {seed} slot {slot} start {:.1} end {:.1} lap {} | wall {:.1} pair {:.1} weapon {:.1} roll {:.1} (armed {}, spent {:.1}) respawn-tick {:.1} other {:.1} gain {:.1} | resp {}",
                start[i],
                prev[i],
                sim.world.ships[slot].standing.lap,
                b[0],
                b[1],
                b[2],
                b[3],
                sim.rolls_armed_of(slot),
                sim.roll_shield_spent_of(slot),
                b[4],
                b[5],
                -b[6],
                sim.respawns_of(slot)
            );
            for (k, v) in b.iter().enumerate() {
                sums[k] += v;
            }
            sums[7] += start[i] - prev[i];
            rolls += sim.rolls_armed_of(slot) as f32;
            n += 1.0;
        }
        for s in samples {
            println!(
                "OTHER seed {seed} slot {} tick {} delta {:.3}",
                s.0, s.1, s.2
            );
        }
    }
    println!(
        "TOTAL rolls armed per craft {:.2}; per craft: wall {:.1} pair {:.1} weapon {:.1} roll {:.1} respawn {:.1} other {:.1} gain {:.1} | net drop {:.1}",
        rolls / n,
        sums[0] / n,
        sums[1] / n,
        sums[2] / n,
        sums[3] / n,
        sums[4] / n,
        sums[5] / n,
        -sums[6] / n,
        sums[7] / n
    );
}
