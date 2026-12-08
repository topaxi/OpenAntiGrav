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
//! kind. `OAG_SWEEP_SEEDS` (`1-4` by default) picks the seeds;
//! `OAG_SWEEP_STALE_TICKS` and `OAG_SWEEP_SHIELD_RANGE` override `oag_ai::Tuning`'s
//! `stale_absorb_ticks` and `shield_threat_range`. The player's slot is parked, so every
//! count is the opponents' own.
//!
//! How a spend is told apart: a weapon leaving a slot is **fired** if anything it
//! makes was seen while it was held (its launch cue, a projectile of its kind
//! owned by the slot, a Turbo, Shield or Autopilot timer starting), **lost** if
//! the craft was out of the race, and **absorbed** otherwise. A hit is the
//! weapon's own craft-hit cue; a Mine, Bomb or Shuriken has none, so one of those
//! that vanishes within [`CHARGE_REACH`] of a craft whose energy fell that tick counts.

use std::collections::{BTreeMap, BTreeSet};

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
    let mut tuning = race.core.sim.ai_tuning();
    if let Some(ticks) = env_parse("OAG_SWEEP_STALE_TICKS") {
        tuning.stale_absorb_ticks = ticks;
    }
    if let Some(range) = env_parse("OAG_SWEEP_SHIELD_RANGE") {
        tuning.shield_threat_range = range;
    }
    race.core.sim.set_ai_tuning(tuning);
    let count = race.core.sim.world.ship_count as usize;
    let mut out: BTreeMap<String, Count> = BTreeMap::new();
    let mut held: Vec<Option<Weapon>> = vec![None; count];
    let mut last: Vec<Option<Weapon>> = vec![None; count];
    let mut used = vec![false; count];
    let mut shields: Vec<f32> = (0..count)
        .map(|s| race.core.sim.world.ships[s].physics.shield)
        .collect();
    let mut timers: Vec<[f32; 3]> = vec![[0.0; 3]; count];
    let mut shots: BTreeMap<usize, (u8, Weapon, oag_core::math::Vec3)> = BTreeMap::new();
    let mut beams = [None::<u8>; 64];
    let mut repulsers = [None::<u8>; 64];
    let mut quake = None::<u8>;
    let parked = PlayerInputs::none();
    let mut tick = 0;
    while tick < CAP {
        race.tick(&parked);
        tick += 1;
        let sim = &mut race.core.sim;
        // What each slot put out this tick, by kind.
        let mut sig: BTreeSet<(usize, Weapon)> = BTreeSet::new();
        for event in sim.drain_cues() {
            let slot = usize::from(event.slot);
            if let Some(w) = launch_of(event.cue) {
                sig.insert((slot, w));
            }
            if let Some(w) = hit_of(event.cue) {
                out.entry(kind(w)).or_default().hits += 1;
            }
        }
        let world = &sim.world;
        let mut now_shots = BTreeMap::new();
        for (index, p) in world.projectiles.slots.iter().enumerate() {
            let Some(w) = p.kind else { continue };
            if shots.get(&index).is_none_or(|s| s.0 != p.owner || s.1 != w) {
                sig.insert((usize::from(p.owner), w));
            }
            now_shots.insert(index, (p.owner, w, p.position));
        }
        let fell: Vec<usize> = (0..count)
            .filter(|&s| world.ships[s].physics.shield < shields[s] - 1e-3)
            .collect();
        for (index, (owner, w, at)) in &shots {
            if !matches!(w, Weapon::Mine | Weapon::Bomb | Weapon::Shuriken) || *owner == 0 {
                continue;
            }
            if now_shots
                .get(index)
                .is_some_and(|c| c.0 == *owner && c.1 == *w)
            {
                continue;
            }
            if fell.iter().any(|&s| {
                s != usize::from(*owner)
                    && (world.ships[s].physics.body.position - *at).length() < CHARGE_REACH
            }) {
                out.entry(kind(*w)).or_default().hits += 1;
            }
        }
        shots = now_shots;
        let wave = world.quake.as_ref().map(|q| q.owner);
        if let Some(owner) = wave
            && quake != Some(owner)
        {
            sig.insert((usize::from(owner), Weapon::Quake));
        }
        quake = wave;
        for (i, beam) in world.leach_beams.iter().enumerate() {
            let owner = beam.as_ref().map(|b| b.owner);
            if let Some(b) = beam
                && beams[i] != owner
            {
                sig.insert((usize::from(b.owner), Weapon::LeachBeam));
                if b.kind == oag_weapons::projectile::leach_beam::Kind::Locked {
                    out.entry(kind(Weapon::LeachBeam)).or_default().hits += 1;
                }
            }
            beams[i] = owner;
        }
        for (i, r) in world.repulsers.iter().enumerate() {
            let owner = r.as_ref().map(|r| r.owner);
            if let Some(owner) = owner
                && repulsers[i] != Some(owner)
            {
                sig.insert((usize::from(owner), Weapon::Repulser));
            }
            repulsers[i] = owner;
        }
        for s in 0..count {
            let ship = &world.ships[s];
            shields[s] = ship.physics.shield;
            let t = [
                ship.physics.turbo_timer,
                ship.physics.shield_pickup_timer,
                ship.autopilot_timer,
            ];
            for (i, w) in [Weapon::Turbo, Weapon::Shield, Weapon::Autopilot]
                .into_iter()
                .enumerate()
            {
                if t[i] > timers[s][i] + 1e-4 {
                    sig.insert((s, w));
                }
            }
            timers[s] = t;
            if s == 0 {
                continue;
            }
            let now = ship.pickup.weapon;
            let granted = ship.pickup.last != last[s] || (held[s].is_none() && now.is_some());
            last[s] = ship.pickup.last;
            let gone = !ship.in_world() || !ship.active;
            let settle = |was: Weapon, fired: bool, out: &mut BTreeMap<String, Count>| {
                let c = out.entry(kind(was)).or_default();
                if fired {
                    c.fired += 1;
                } else if gone {
                    c.lost += 1;
                } else {
                    c.absorbed += 1;
                }
            };
            if let Some(was) = held[s]
                && sig.contains(&(s, was))
            {
                used[s] = true;
            }
            if granted {
                if let Some(was) = held[s].take() {
                    settle(was, used[s], &mut out);
                }
                let new = ship.pickup.last.or(now).expect("a grant names its weapon");
                out.entry(kind(new)).or_default().picked += 1;
                if now == Some(new) {
                    held[s] = now;
                    used[s] = false;
                } else {
                    // Granted and spent within the tick.
                    settle(new, sig.contains(&(s, new)), &mut out);
                }
            } else if now != held[s] {
                if let Some(was) = held[s] {
                    settle(was, used[s], &mut out);
                }
                held[s] = now;
                used[s] = false;
            }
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

fn env_parse<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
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
    let mut rows =
        String::from("track\tlaw\tseed\tkind\tpicked\tfired\tabsorbed\theld_end\tlost\thits\n");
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
