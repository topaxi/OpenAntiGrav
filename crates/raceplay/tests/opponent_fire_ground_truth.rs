//! An opponent fires its forward weapon on the original's law, on a real disc.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! The law is `oag_ai::weapon_ai`, read off `WeaponAi_DecideFireOrAbsorb`
//! (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`). What these tests pin
//! is that a Pulse race reaches it: the odds are read off the disc, the law is
//! the one the race runs, and it changes what the field does. Measured
//! 2026-10-03 over seeds 1 to 240 of a parked-player Eliminator on `16_Track`:
//! a forward weapon is held about 1.9 s before it goes on the original's law
//! against 10 to 12 s on this project's older rule, and the field reaches five
//! kills in a median 75 s against 108 s.

use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_raceplay::FireLaw;
use oag_tables::weapons::Weapon;

/// One game-minute at 60 Hz.
const TICKS: u64 = 60 * 60;

fn loaded(mode: oag_race::Mode, seed: u64) -> Option<race::Race> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        eliminator_kill_target: (mode == oag_race::Mode::Eliminator).then_some(5),
        seed: Some(seed),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    Some(race::Race::start(loaded.setup, loaded.view, loaded.modules))
}

/// Pulse names its `WeaponAIstats.xml`, the loader reads it, and a race the
/// original driver flies runs on the original's law without being asked to, in
/// both modes that arm the pads; flown by this project's driver it runs on ours
/// (the law follows the driver, ADR-0110).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_pulse_race_fires_on_the_original_law() {
    for mode in [oag_race::Mode::Eliminator, oag_race::Mode::SingleRace] {
        let Some(mut race) = loaded(mode, 1) else {
            return;
        };
        assert_eq!(race.core.sim.fire_law(), FireLaw::Ours, "{mode:?}");
        assert!(
            race.core.sim.use_original_ai(None, 1),
            "the original driver flies"
        );
        assert_eq!(race.core.sim.fire_law(), FireLaw::Original, "{mode:?}");
    }
}

/// A weapon the forward setup scores, as these counts take it.
fn forward(weapon: Option<Weapon>) -> bool {
    matches!(
        weapon,
        Some(
            Weapon::Rocket
                | Weapon::Missile
                | Weapon::Plasma
                | Weapon::Shuriken
                | Weapon::LeachBeam
                | Weapon::Quake
        )
    )
}

/// Ticks a forward weapon was held, over how many were spent, across the
/// field, for one game-minute of a parked-player Eliminator.
fn forward_hold(seed: u64, law: FireLaw) -> Option<(u64, u64)> {
    let mut race = loaded(oag_race::Mode::Eliminator, seed)?;
    race.core.sim.set_fire_law(law);
    let parked = PlayerInputs::single(oag_gameplay::InputSnapshot::new());
    let count = race.core.sim.world.ship_count as usize;
    let mut before: Vec<Option<Weapon>> = vec![None; count];
    let (mut held, mut spent) = (0u64, 0u64);
    for _ in 0..TICKS {
        race.tick(&parked);
        for (slot, was) in before.iter_mut().enumerate().skip(1) {
            let now = race.core.sim.world.ships[slot].pickup.weapon;
            if forward(now) {
                held += 1;
            }
            if forward(*was) && now != *was {
                spent += 1;
            }
            *was = now;
        }
    }
    Some((held, spent))
}

/// The original's law spends a forward weapon in well under half the time the
/// older rule holds one. Fails if the law is not wired: the two arms are then
/// the same rule and hold for the same time.
fn the_original_law_spends_a_forward_weapon_sooner(seed: u64) {
    let Some((held_ours, spent_ours)) = forward_hold(seed, FireLaw::Ours) else {
        return;
    };
    let (held_original, spent_original) =
        forward_hold(seed, FireLaw::Original).expect("loaded once already");
    let per = |held: u64, spent: u64| held as f32 / spent.max(1) as f32 / 60.0;
    let (ours, original) = (
        per(held_ours, spent_ours),
        per(held_original, spent_original),
    );
    println!(
        "seed {seed}: forward weapon held {original:.1} s a spend on the original's law \
         ({spent_original} spent), {ours:.1} s on ours ({spent_ours} spent)"
    );
    assert!(
        original < ours * 0.5,
        "seed {seed}: held {original:.1} s on the original's law against {ours:.1} s on ours"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_original_law_spends_a_forward_weapon_sooner_seed_1() {
    the_original_law_spends_a_forward_weapon_sooner(1);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_original_law_spends_a_forward_weapon_sooner_seed_2() {
    the_original_law_spends_a_forward_weapon_sooner(2);
}

/// One seed of [`sweep_opponent_shields`].
struct ShieldRun {
    /// Ticks to the result, `None` past the cap.
    ended: Option<u64>,
    /// Pickups opponents were granted.
    granted: u32,
    /// Shields they raised.
    shields: u32,
    /// Shields they were granted.
    shield_grants: u32,
    /// Craft-ticks spent holding a Shield.
    shield_held: u64,
    /// Craft-ticks spent holding a forward weapon.
    forward_held: u64,
    /// Forward weapons spent.
    forward_spent: u32,
    /// The opponents' mean shield at their lap crossings.
    per_lap: f32,
    /// The opponents' mean shield at the end of the run.
    end: f32,
}

fn shield_run(source: &str, mode: oag_race::Mode, seed: u64, cap: u64) -> ShieldRun {
    let loaded = race::load_sim(&race::Options {
        source: source.to_string(),
        class: "VENOM".to_string(),
        mode,
        eliminator_kill_target: (mode == oag_race::Mode::Eliminator).then_some(5),
        seed: Some(seed),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    assert!(
        race.core.sim.use_original_ai(None, 1),
        "the original driver flies"
    );
    let count = race.core.sim.world.ship_count as usize;
    let mut laps = vec![1u32; count];
    let (mut lap_sum, mut lap_n) = (0.0f32, 0u32);
    let mut ended = None;
    let (mut holding, mut shielded) = (vec![false; count], vec![false; count]);
    let (mut granted, mut shields, mut shield_grants, mut shield_held) = (0, 0, 0, 0);
    let mut held_weapon: Vec<Option<Weapon>> = vec![None; count];
    let (mut forward_held, mut forward_spent) = (0u64, 0u32);
    for tick in 0..cap {
        race.tick_sim_only(&PlayerInputs::none());
        for slot in 1..count {
            let ship = &race.core.sim.world.ships[slot];
            let now = ship.pickup.weapon;
            forward_held += u64::from(forward(now));
            forward_spent += u32::from(forward(held_weapon[slot]) && now != held_weapon[slot]);
            held_weapon[slot] = now;
            let full = now.is_some();
            let up = ship.physics.shield_pickup_timer > 0.0;
            granted += u32::from(full && !holding[slot]);
            let shield = ship.pickup.weapon == Some(Weapon::Shield);
            shield_grants += u32::from(shield && !holding[slot]);
            shield_held += u64::from(shield);
            shields += u32::from(up && !shielded[slot]);
            (holding[slot], shielded[slot]) = (full, up);
            if ship.standing.lap != laps[slot] {
                laps[slot] = ship.standing.lap;
                lap_sum += ship.physics.shield;
                lap_n += 1;
            }
        }
        if race.core.results().is_some() {
            ended = Some(tick);
            break;
        }
    }
    let ships = &race.core.sim.world.ships[1..count];
    let end = ships.iter().map(|ship| ship.physics.shield).sum::<f32>() / ships.len() as f32;
    let per_lap = lap_sum / lap_n.max(1) as f32;
    ShieldRun {
        ended,
        granted,
        shields,
        shield_grants,
        shield_held,
        forward_held,
        forward_spent,
        per_lap,
        end,
    }
}

/// What opponents raising a held Shield does to a race: per seed, ticks to the
/// result, opponent pickups granted and Shields raised, Shields granted,
/// craft-ticks holding one, craft-ticks holding a forward weapon and forward
/// weapons spent, and the opponents' mean per-lap and end-of-run
/// shield, with the player parked and the original driver flying the field. `OAG_SWEEP_SOURCE` the image (default Pulse USA), `OAG_SWEEP_MODE`
/// `eliminator` (five kills, capped at 60,000 ticks) or `single` (two
/// minutes), `OAG_SWEEP_SEEDS` `first-last` (default `1-24`), `OAG_SWEEP_OUT`
/// the file (`docs/gameplay/ai.md`, "Opponents raise a held Shield").
#[test]
#[ignore = "a scratch sweep; set OAG_SWEEP"]
fn sweep_opponent_shields() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let source = match std::env::var("OAG_SWEEP_SOURCE") {
        Ok(source) => source,
        Err(_) => {
            let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
                return;
            };
            image.display().to_string()
        }
    };
    let (mode, cap) = match std::env::var("OAG_SWEEP_MODE").as_deref() {
        Ok("single") => (
            oag_race::Mode::SingleRace,
            oag_race::COUNTDOWN_TICKS + 120 * 60,
        ),
        _ => (oag_race::Mode::Eliminator, 60_000),
    };
    let seeds = std::env::var("OAG_SWEEP_SEEDS").unwrap_or_else(|_| "1-24".to_string());
    let (first, last) = seeds.split_once('-').expect("seeds as first-last");
    let seeds: Vec<u64> =
        (first.parse::<u64>().expect("a seed")..=last.parse::<u64>().expect("a seed")).collect();
    let path = std::env::var("OAG_SWEEP_OUT").expect("OAG_SWEEP_OUT");
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut lines: Vec<(u64, String)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    while let Some(&seed) =
                        seeds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        let run = shield_run(&source, mode, seed, cap);
                        let ended = run
                            .ended
                            .map_or("never".to_string(), |tick| tick.to_string());
                        done.push((
                            seed,
                            format!(
                                "{seed} {ended} {} {} {} {} {} {} {:.1} {:.1}\n",
                                run.granted,
                                run.shields,
                                run.shield_grants,
                                run.shield_held,
                                run.forward_held,
                                run.forward_spent,
                                run.per_lap,
                                run.end,
                            ),
                        ));
                    }
                    done
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a race thread"))
            .collect()
    });
    lines.sort_by_key(|&(seed, _)| seed);
    let out: String = lines.into_iter().map(|(_, line)| line).collect();
    std::fs::write(&path, out).expect("writing the sweep");
}
