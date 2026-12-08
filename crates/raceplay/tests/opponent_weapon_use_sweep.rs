//! What the field does with each weapon it picks up, under both fire laws: picked
//! up, fired or deployed, absorbed, held to the end, and hits landed, per weapon
//! kind, over Pulse circuits and seeds. The bar it measures: `FireLaw::Ours`
//! uses every kind at least as much as `FireLaw::Original` and lands at least
//! as many hits (`docs/gameplay/ai.md`, "Our fire law uses what it holds").
//!
//! A sweep, not a check: `#[ignore]`d and a no-op unless `OAG_SWEEP` is set.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_SWEEP_OUT=<dir> OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay \
//!     --run-ignored only --no-capture -E 'test(/^opponent_weapon_use_sweep::/)'
//! ```
//!
//! Each circuit writes `<OAG_SWEEP_OUT>/<circuit>.tsv`, one row per law, seed and
//! kind. `OAG_SWEEP_SEEDS` (`1-4` by default) picks the seeds. The player's slot
//! is parked, so every count is the opponents' own.
//!
//! How a spend is told apart: a weapon leaving a slot is **fired** if anything it
//! makes was seen while it was held (its launch cue, a projectile of its kind
//! owned by the slot, a Turbo, Shield or Autopilot timer starting), **lost** if
//! the craft was out of the race, and **absorbed** otherwise. A hit is the
//! weapon's own craft-hit cue; a Mine, Bomb or Shuriken has none, so one of those
//! that vanishes within [`CHARGE_REACH`] of a craft whose energy fell that tick counts.

use std::collections::BTreeMap;

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_raceplay::FireLaw;
use oag_tables::weapons::Weapon;

/// How near a vanished charge has to be to a craft that lost energy that tick.
const CHARGE_REACH: f32 = 30.0;

/// Ticks a race may run before it is cut off, past every opponent finishing.
const CAP: u64 = 60 * 60 * 8;

#[derive(Default, Clone, Copy)]
struct Count {
    picked: u32,
    fired: u32,
    absorbed: u32,
    held_end: u32,
    lost: u32,
    hits: u32,
}

fn kind(weapon: Weapon) -> String {
    format!("{weapon:?}")
}

fn launch_of(cue: Cue) -> Option<Weapon> {
    Some(match cue {
        Cue::Rocket => Weapon::Rocket,
        Cue::Missile => Weapon::Missile,
        Cue::Plasma => Weapon::Plasma,
        Cue::Cannon => Weapon::Cannon,
        Cue::QuakeLaunch => Weapon::Quake,
        Cue::Leach => Weapon::LeachBeam,
        Cue::ShurikenLaunch => Weapon::Shuriken,
        Cue::Repulsor => Weapon::Repulser,
        Cue::MineLaunch => Weapon::Mine,
        _ => return None,
    })
}

fn hit_of(cue: Cue) -> Option<Weapon> {
    Some(match cue {
        Cue::RocketHitShip => Weapon::Rocket,
        Cue::MissileHitShip => Weapon::Missile,
        Cue::PlasmaHitShip => Weapon::Plasma,
        Cue::CannonHitShip => Weapon::Cannon,
        Cue::QuakeHit => Weapon::Quake,
        Cue::RepulsorHit => Weapon::Repulser,
        Cue::LeachAttach => Weapon::LeachBeam,
        _ => return None,
    })
}

fn load(track: &str, seed: u64) -> Option<oag_raceplay::Race> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = oag_raceplay::load_sim(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some(format!(r"Data\Environments\{track}\track.vex")),
        seed: Some(seed),
        ..oag_raceplay::Options::default()
    })
    .unwrap_or_else(|e| panic!("{track}: {e}"));
    Some(oag_raceplay::Race::start(
        loaded.setup,
        oag_raceplay::ViewSetup::headless(),
        loaded.modules,
    ))
}

/// One race; per-kind counts.
fn run(track: &str, seed: u64, law: FireLaw) -> Option<BTreeMap<String, Count>> {
    let mut race = load(track, seed)?;
    race.core.sim.set_fire_law(law);
    assert_eq!(race.core.sim.fire_law(), law, "{track}: law not taken");
    let count = race.core.sim.world.ship_count as usize;
    let mut out: BTreeMap<String, Count> = BTreeMap::new();
    let mut held: Vec<Option<Weapon>> = vec![None; count];
    let mut used = vec![false; count];
    let mut shields: Vec<f32> = (0..count)
        .map(|s| race.core.sim.world.ships[s].physics.shield)
        .collect();
    let mut timers: Vec<[f32; 3]> = vec![[0.0; 3]; count];
    let mut charges: BTreeMap<usize, (u8, Weapon, oag_core::math::Vec3)> = BTreeMap::new();
    let parked = PlayerInputs::none();
    let mut tick = 0;
    while tick < CAP {
        race.tick(&parked);
        tick += 1;
        let sim = &mut race.core.sim;
        for event in sim.drain_cues() {
            let slot = usize::from(event.slot);
            if let Some(w) = launch_of(event.cue)
                && slot > 0
                && slot < count
                && held[slot] == Some(w)
            {
                used[slot] = true;
            }
            if let Some(w) = hit_of(event.cue) {
                out.entry(kind(w)).or_default().hits += 1;
            }
        }
        let world = &sim.world;
        let mut now_charges = BTreeMap::new();
        for (index, p) in world.projectiles.slots.iter().enumerate() {
            let Some(w) = p.kind else { continue };
            let owner = usize::from(p.owner);
            if owner > 0 && owner < count && held[owner] == Some(w) {
                used[owner] = true;
            }
            if matches!(w, Weapon::Mine | Weapon::Bomb | Weapon::Shuriken) && owner > 0 {
                now_charges.insert(index, (p.owner, w, p.position));
            }
        }
        let fell: Vec<usize> = (0..count)
            .filter(|&s| world.ships[s].physics.shield < shields[s] - 1e-3)
            .collect();
        for (index, (owner, w, at)) in &charges {
            if now_charges.get(index).is_some_and(|c| c.0 == *owner) {
                continue;
            }
            if fell.iter().any(|&s| {
                s != usize::from(*owner)
                    && (world.ships[s].physics.body.position - *at).length() < CHARGE_REACH
            }) {
                out.entry(kind(*w)).or_default().hits += 1;
            }
        }
        charges = now_charges;
        for s in 0..count {
            let ship = &world.ships[s];
            shields[s] = ship.physics.shield;
            let t = [
                ship.physics.turbo_timer,
                ship.physics.shield_pickup_timer,
                ship.autopilot_timer,
            ];
            if s > 0 {
                let rose = |i: usize| t[i] > timers[s][i] + 1e-4;
                match held[s] {
                    Some(Weapon::Turbo) if rose(0) => used[s] = true,
                    Some(Weapon::Shield) if rose(1) => used[s] = true,
                    Some(Weapon::Autopilot) if rose(2) => used[s] = true,
                    _ => {}
                }
                let now = ship.pickup.weapon;
                if now != held[s] {
                    if let Some(was) = held[s] {
                        let c = out.entry(kind(was)).or_default();
                        if used[s] {
                            c.fired += 1;
                        } else if !ship.in_world() || !ship.active {
                            c.lost += 1;
                        } else {
                            c.absorbed += 1;
                        }
                    }
                    if let Some(new) = now {
                        out.entry(kind(new)).or_default().picked += 1;
                    }
                    held[s] = now;
                    used[s] = false;
                }
            }
            timers[s] = t;
        }
        if (1..count).all(|s| world.ships[s].standing.finished()) {
            break;
        }
    }
    for s in 1..count {
        if let Some(was) = held[s] {
            out.entry(kind(was)).or_default().held_end += 1;
        }
    }
    println!("{track} seed {seed} {law:?}: {tick} ticks");
    Some(out)
}

fn seeds() -> Vec<u64> {
    let spec = std::env::var("OAG_SWEEP_SEEDS").unwrap_or_else(|_| "1-4".to_string());
    match spec.split_once('-') {
        Some((a, b)) => (a.parse().unwrap()..=b.parse().unwrap()).collect(),
        None => spec.split(',').map(|s| s.parse().unwrap()).collect(),
    }
}

fn sweep(track: &str) {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let mut rows = String::from("track\tlaw\tseed\tkind\tpicked\tfired\tabsorbed\theld_end\tlost\thits\n");
    for seed in seeds() {
        for law in [FireLaw::Original, FireLaw::Ours] {
            let Some(counts) = run(track, seed, law) else {
                return;
            };
            for (k, c) in counts {
                rows.push_str(&format!(
                    "{track}\t{law:?}\t{seed}\t{k}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                    c.picked, c.fired, c.absorbed, c.held_end, c.lost, c.hits
                ));
            }
        }
    }
    print!("{rows}");
    if let Some(dir) = std::env::var_os("OAG_SWEEP_OUT") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("sweep out dir");
        std::fs::write(dir.join(format!("{track}.tsv")), rows).expect("writing the table");
    }
}

#[test]
#[ignore = "a scratch sweep: prints only; set OAG_SWEEP to run it"]
fn circuit_03() {
    sweep("03_Track");
}

#[test]
#[ignore = "a scratch sweep: prints only; set OAG_SWEEP to run it"]
fn circuit_04() {
    sweep("04_Track");
}

#[test]
#[ignore = "a scratch sweep: prints only; set OAG_SWEEP to run it"]
fn circuit_07() {
    sweep("07_Track");
}

#[test]
#[ignore = "a scratch sweep: prints only; set OAG_SWEEP to run it"]
fn circuit_16() {
    sweep("16_Track");
}
