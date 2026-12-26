//! What Omega's craft-against-craft law does to a whole race of eight, against Pulse's: how often
//! the craft touch, how far a hit throws and turns them, what it costs their shields, and whether
//! the field still finishes
//! (`docs/ghidra/functions/ps4-omega-eu/craft-pair-contact.md`, "A race of eight").
//!
//! The player's slot is parked and the other seven fly the original driver, as in
//! `omega_original_ai_ground_truth`.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     --no-capture -E 'test(omega_pair_law_races)'
//! ```

use oag_gameplay::PlayerInputs;
use oag_title::pre_race::Sourced;

const CIRCUITS: [(&str, &str); 4] = [
    (r"Data\Environments\01_Vineta_K\track.vex", "Venom"),
    (r"Data\Environments\talons_junction\track.vex", "Venom"),
    (r"Data\Environments\01_Vineta_K\track.vex", "Phantom"),
    (r"Data\Environments\talons_junction\track.vex", "Phantom"),
];

#[derive(Default)]
struct Tally {
    finished: usize,
    /// Craft that did not finish with an empty pool.
    wrecked: usize,
    seconds: f32,
    respawns: u32,
    /// Distinct touches: a run of consecutive ticks a craft spends in contact.
    episodes: u32,
    contact_ticks: u32,
    /// `|dv|` across the first tick of each touch, per touch.
    throw: Vec<f32>,
    /// `|domega|` across the first tick of each touch.
    turn: Vec<f32>,
    pair_shield: f32,
    worst_craft_shield: f32,
}

fn fly(track: &str, class: &str, seed: u64, omega_law: bool) -> Option<Tally> {
    let source = oag_testdata::exact("data/extracted/ps4")?
        .display()
        .to_string();
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source,
        class: class.into(),
        mode: oag_race::Mode::SingleRace,
        track: Some(track.into()),
        seed: Some(seed),
        ribbon: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let mut setup = loaded.setup;
    if !omega_law {
        // Pulse's pair law on the same craft: no spin, no weights, `1.1`.
        let mut laws = *setup.craft_laws.expect("Omega's craft laws");
        laws.update.pair_restitution_from_file = Sourced::measured(false);
        laws.update.pair_spins = Sourced::measured(false);
        laws.update.pair_immovability = Sourced::measured(false);
        setup.craft_laws = Some(Box::leak(Box::new(laws)));
    }
    let mut race =
        oag_raceplay::Race::start(setup, oag_raceplay::ViewSetup::headless(), loaded.modules);
    assert!(race.core.sim.use_original_ai(None, 1));
    let mut t = Tally::default();
    let mut touching = [false; 8];
    let seconds = |race: &oag_raceplay::Race| {
        race.core
            .sim
            .world
            .tick
            .saturating_sub(oag_race::COUNTDOWN_TICKS) as f32
            / 60.0
    };
    while seconds(&race) <= 300.0
        && !(1..8).all(|s| race.core.sim.world.ships[s].standing.finished())
    {
        let before: Vec<_> = (0..8)
            .map(|s| {
                let body = &race.core.sim.world.ships[s].physics.body;
                (body.linear_velocity, body.angular_velocity)
            })
            .collect();
        let ticks: Vec<u32> = (0..8)
            .map(|s| race.core.sim.pair_contact_ticks_of(s))
            .collect();
        race.tick_sim_only(&PlayerInputs::none());
        for s in 1..8 {
            let now = race.core.sim.pair_contact_ticks_of(s) > ticks[s];
            if now {
                t.contact_ticks += 1;
                if !touching[s] {
                    t.episodes += 1;
                    let body = &race.core.sim.world.ships[s].physics.body;
                    t.throw.push((body.linear_velocity - before[s].0).length());
                    t.turn.push((body.angular_velocity - before[s].1).length());
                }
            }
            touching[s] = now;
        }
    }
    t.seconds = seconds(&race);
    for s in 1..8 {
        let ship = &race.core.sim.world.ships[s];
        t.finished += usize::from(ship.standing.finished());
        t.wrecked += usize::from(!ship.standing.finished() && ship.physics.shield <= 0.0);
        t.respawns += race.core.sim.respawns_of(s);
        let lost = race.core.sim.pair_shield_lost_of(s);
        t.pair_shield += lost;
        t.worst_craft_shield = t.worst_craft_shield.max(lost);
    }
    Some(t)
}

/// What one law did over every race of the sweep.
#[derive(Default)]
struct Pooled {
    races: usize,
    finished: usize,
    wrecked: usize,
    touches: u32,
    contact_ticks: u32,
    throw: Vec<f32>,
    turn: Vec<f32>,
    pair_shield: f32,
    worst_craft_shield: f32,
    last_home: f32,
}

fn quantile(v: &mut [f32], q: f32) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(((v.len() as f32 - 1.0) * q) as usize)
        .copied()
        .unwrap_or(0.0)
}

#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn omega_pair_law_races() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let mut pooled = [Pooled::default(), Pooled::default()];
    for (track, class) in CIRCUITS {
        for seed in 1_u64..=6 {
            for omega_law in [false, true] {
                let Some(t) = fly(track, class, seed, omega_law) else {
                    return;
                };
                println!(
                    "{track} {class} seed {seed} {}: finished {}/7 wrecked {} last home {:.1} s \
                     respawns {} touches {} contact ticks {} pair shield {:.1} worst craft {:.1}",
                    if omega_law { "Omega" } else { "Pulse" },
                    t.finished,
                    t.wrecked,
                    t.seconds,
                    t.respawns,
                    t.episodes,
                    t.contact_ticks,
                    t.pair_shield,
                    t.worst_craft_shield
                );
                let p = &mut pooled[usize::from(omega_law)];
                p.races += 1;
                p.finished += t.finished;
                p.wrecked += t.wrecked;
                p.touches += t.episodes;
                p.contact_ticks += t.contact_ticks;
                p.throw.extend(t.throw);
                p.turn.extend(t.turn);
                p.pair_shield += t.pair_shield;
                p.worst_craft_shield = p.worst_craft_shield.max(t.worst_craft_shield);
                p.last_home += t.seconds;
            }
        }
    }
    for (name, p) in ["Pulse's pair law", "Omega's pair law"]
        .iter()
        .zip(pooled.iter_mut())
    {
        let races = p.races as f32;
        println!(
            "{name}: {} races, finished {}/{} wrecked {} unaccounted {}, touches/race {:.1} \
             contact ticks/race {:.1}, throw median {:.2} p90 {:.2} p99 {:.2}, turn median {:.4} \
             p90 {:.4} p99 {:.4}, pair shield/race {:.1} worst craft {:.1}, race seconds {:.1}",
            p.races,
            p.finished,
            p.races * 7,
            p.wrecked,
            p.races * 7 - p.finished - p.wrecked,
            p.touches as f32 / races,
            p.contact_ticks as f32 / races,
            quantile(&mut p.throw, 0.5),
            quantile(&mut p.throw, 0.9),
            quantile(&mut p.throw, 0.99),
            quantile(&mut p.turn, 0.5),
            quantile(&mut p.turn, 0.9),
            quantile(&mut p.turn, 0.99),
            p.pair_shield / races,
            p.worst_craft_shield,
            p.last_home / races
        );
    }
}
