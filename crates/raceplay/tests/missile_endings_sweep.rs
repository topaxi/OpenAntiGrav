//! How Missiles end in a title's races: on a craft, on a laid charge, of age or on a wall, with
//! how long they flew and how many walls they glanced off.
//!
//! A sweep, not a check: `#[ignore]`d and a no-op unless `OAG_SWEEP` is set. Each race also
//! prints its own counts and its final state hash, so two builds' runs say which titles' races
//! moved and whether a race that moved held an ending that changed.
//!
//! ```sh
//! OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay \
//!     --run-ignored only --no-capture -E 'test(/^missile_endings_sweep::/)'
//! ```
//!
//! `OAG_SWEEP_SEEDS` (`4` by default) is how many seeds each circuit flies under each driver.
//! The player's craft is parked, so every shot is an opponent's.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_raceplay as race;
use oag_tables::weapons::Weapon;
use oag_weapons::projectile::Projectile;

/// Two more circuits than the default one.
const TOWER: &str = r"Data\art\published\environments\tower\track.vex";
const PARK: &str = r"Data\art\published\environments\park\track.vex";

/// The default circuit and two Fury circuits HD and Omega share.
const FURY: [Option<&str>; 3] = [
    None,
    Some(r"Data\Environments\talons_junction\track.vex"),
    Some(r"Data\Environments\amphiseum\track.vex"),
];

/// Pulse's default circuit and two more.
const PULSE: [Option<&str>; 3] = [
    None,
    Some(r"Data\Environments\03_Track\track.vex"),
    Some(r"Data\Environments\05_Track\track.vex"),
];

/// Pure's default circuit and two more.
const PURE: [Option<&str>; 3] = [
    None,
    Some(r"Data\Environments\07_Blue_Ridge\track.vex"),
    Some(r"Data\Environments\10_Sebenco_Climb\track.vex"),
];

/// Ticks each race flies: three minutes.
const TICKS: u64 = 60 * 180;

/// How near an ended Missile has to be to a charge that went the same tick.
const CHARGE_REACH: f32 = 12.0;

#[derive(Default, Debug)]
struct Endings {
    launched: u32,
    on_craft: u32,
    on_charge: u32,
    by_age: u32,
    on_wall: u32,
    /// Charges that went as a Missile flew by and lived.
    charges_passed: u32,
    /// Ended Missiles by walls glanced off.
    glances: [u32; 8],
    /// The longest flight, in seconds.
    longest: f32,
    /// Summed flight, in seconds.
    flown: f32,
    /// Shields raised, which our driver does at an incoming shot.
    shields: u32,
}

impl Endings {
    fn add(&mut self, race: &Self) {
        self.launched += race.launched;
        self.on_craft += race.on_craft;
        self.on_charge += race.on_charge;
        self.by_age += race.by_age;
        self.on_wall += race.on_wall;
        self.charges_passed += race.charges_passed;
        for (sum, glanced) in self.glances.iter_mut().zip(race.glances) {
            *sum += glanced;
        }
        self.longest = self.longest.max(race.longest);
        self.flown += race.flown;
        self.shields += race.shields;
    }
}

fn missile(projectile: &Projectile) -> bool {
    projectile.kind == Some(Weapon::Missile)
}

fn count(source: &str, track: Option<&str>, seed: u64, original_ai: bool) -> Endings {
    let loaded = race::load_sim(&race::Options {
        source: source.to_string(),
        track: track.map(str::to_string),
        mode: oag_race::Mode::SingleRace,
        seed: Some(seed),
        ..race::Options::default()
    })
    .unwrap_or_else(|e| panic!("{source} {track:?}: {e:#}"));
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    if original_ai {
        race.core.sim.use_original_ai(None, 1);
    }
    let parked = PlayerInputs::none();
    let mut out = Endings::default();
    let mut shielded = [false; oag_gameplay::MAX_SHIPS];
    for _ in 0..TICKS {
        let before = race.core.sim.world.projectiles.slots;
        race.tick(&parked);
        let cues = race.core.sim.drain_cues();
        let after = &race.core.sim.world.projectiles.slots;
        let gone = |index: usize, was: &Projectile| {
            let now = &after[index];
            now.kind != was.kind || now.lifetime > was.lifetime
        };
        out.launched += cues.iter().filter(|e| e.cue == Cue::Missile).count() as u32;
        for (up, ship) in shielded.iter_mut().zip(&race.core.sim.world.ships) {
            let now = ship.physics.shield_pickup_timer > 0.0;
            out.shields += u32::from(now && !*up);
            *up = now;
        }
        for (index, was) in before.iter().enumerate() {
            if !missile(was) {
                continue;
            }
            let reach = was.velocity.length() * 2.0 / 60.0 + 8.0;
            let charges = before
                .iter()
                .enumerate()
                .filter(|(other, laid)| {
                    matches!(laid.kind, Some(Weapon::Mine | Weapon::Bomb))
                        && gone(*other, laid)
                        && (laid.position - was.position).length() < CHARGE_REACH + reach
                })
                .count() as u32;
            if !gone(index, was) {
                out.charges_passed += charges;
                continue;
            }
            let flew = was.seconds_since_fired().expect("a Missile has a clock");
            let craft = cues.iter().any(|event| {
                event.cue == Cue::MissileHitShip
                    && event
                        .point
                        .is_some_and(|at| (at - was.position).length() < reach)
            });
            if craft {
                out.on_craft += 1;
            } else if charges > 0 {
                out.on_charge += 1;
            } else if (flew - 3.0).abs() < 0.05 || (flew - 5.0).abs() < 0.05 {
                out.by_age += 1;
            } else {
                out.on_wall += 1;
            }
            out.glances[usize::from(was.bounces).min(7)] += 1;
            out.longest = out.longest.max(flew);
            out.flown += flew;
        }
    }
    let driver = if original_ai { "original" } else { "ours" };
    println!(
        "{source} {track:?} seed {seed} {driver}: hash {:#018x} {out:?}",
        race.core.sim.state_hash()
    );
    out
}

fn sweep(source: Option<std::path::PathBuf>, tracks: &[Option<&str>]) {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let Some(source) = source else {
        return;
    };
    let seeds = std::env::var("OAG_SWEEP_SEEDS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(4);
    let source = source.display().to_string();
    for original_ai in [false, true] {
        let mut out = Endings::default();
        for track in tracks {
            for seed in 1..=seeds {
                out.add(&count(&source, *track, seed, original_ai));
            }
        }
        println!("{source} original_ai={original_ai}: {out:?}");
    }
}

#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn how_2048s_missiles_end() {
    sweep(
        oag_testdata::exact("data/extracted/vita/PCSF00007"),
        &[None, Some(TOWER), Some(PARK)],
    );
}

#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn how_hds_missiles_end() {
    sweep(
        oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
        &FURY,
    );
}

#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn how_omegas_missiles_end() {
    sweep(oag_testdata::image("data/images/omega-ps4-eu.pkg"), &FURY);
}

#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn how_pulses_missiles_end() {
    sweep(oag_testdata::image("data/images/pulse-psp-usa.chd"), &PULSE);
}

/// PS2's races, for their hashes.
#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn how_pulses_ps2_missiles_end() {
    sweep(oag_testdata::image("data/images/pulse-ps2-eu.chd"), &[None]);
}

#[test]
#[ignore = "a sweep: set OAG_SWEEP"]
fn how_pures_missiles_end() {
    sweep(oag_testdata::image("data/images/pure-psp-eu.chd"), &PURE);
}
