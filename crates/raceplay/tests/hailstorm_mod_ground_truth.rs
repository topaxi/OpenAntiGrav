//! The Hailstorm test guest (`assets/mods/tests/hailstorm`) in a real race: a projectile weapon
//! built from commands alone (`docs/architecture/wasm-extensions/world-point.md`). The player's
//! volley sends one rocket at every rival, each rocket flies in the module's state blob and is
//! drawn at its point every tick, and every rival is struck: damaged, pushed (the blast's drain
//! arms its stun) and stunned more the further ahead it was. The race reproduces its state hash
//! tick for tick when run again and after a rollback into the volley's flight.
//!
//! **`#[ignore]`d and never run in CI**: it needs `data/images/pulse-psp-eu.chd` and the
//! `extensions` feature:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --features extensions \
//!     --run-ignored only -E 'test(/hailstorm_mod_ground_truth::/)' --no-capture
//! ```
//!
//! Single Race, full field, our driver flying the player's craft. The Hailstorm is put in the
//! player's hands, as a weapon pad does under the module's `pickup-roll`; every other pickup is
//! taken from every craft each tick, so nothing but the volley can stun a rival.
#![cfg(feature = "extensions")]

use std::sync::Arc;

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::Button;
use oag_physics::CraftState;
use oag_raceplay as race;
use oag_tables::weapons::{ModKind, Weapon};

const TRACK: &str = "Data\\Environments\\16_Track\\track.vex";
const MOD: &str = "assets/mods/tests/hailstorm";
/// The tick the player fires: the field strung out a little after the start.
const FIRE: u32 = 900;
/// The guest's climb and longest homing (`guest/src/lib.rs`, `CLIMB_TICKS`, `HOME_TICKS`), and
/// a tick for the strike to land.
const FLIGHT: u32 = 27 + 240 + 2;
/// The guest's `Rocket` record and how many it keeps.
const ROCKET_LEN: usize = 30;
const ROCKETS: usize = 30;

fn hailstorm() -> Option<race::extensions::Source> {
    let manifest = oag_testdata::exact(&format!("{MOD}/oag-mod.toml"))?;
    let module = oag_mod::Mod::open(manifest.parent().unwrap()).expect("the test mod opens");
    let extension = module.manifest.extension.clone().expect("[extension]");
    let rules = extension.rules.expect("a rules module");
    let wasm = module
        .read(&rules.module)
        .unwrap()
        .expect("the committed module");
    Some(race::extensions::Source {
        mod_id: module.manifest.id.clone(),
        version: module.manifest.version.to_string(),
        module: rules.module,
        titles: module.manifest.titles.clone(),
        api: extension.api,
        memory_pages: extension.memory_pages,
        state_bytes: extension.state_bytes,
        drives_ai_pickup: false,
        scope: race::extensions::Scope::Rules,
        read: Arc::new(move || Ok(wasm.clone())),
        strings: Arc::new(|_| Default::default()),
        icons: Vec::new(),
        effects: module
            .manifest
            .effects
            .iter()
            .map(|(name, effect)| (name.clone(), effect.file.clone()))
            .collect(),
        shaders: Vec::new(),
        sounds: Vec::new(),
        files: Arc::new(|_| Err("no files".into())),
        pickup: module.manifest.pickup.clone(),
        pickup_titles: Vec::new(),
        pickup_odds: module.manifest.pickup_odds.clone(),
        options: Default::default(),
        channels: race::extensions::Declared::default(),
    })
}

fn race_with(source: &race::extensions::Source) -> Option<race::Race> {
    let image = oag_testdata::image("data/images/pulse-psp-eu.chd")?;
    let loaded = race::load_sim(&race::Options {
        source: image.display().to_string(),
        track: Some(TRACK.to_string()),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        no_effects: true,
        extensions: vec![source.clone()],
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    race.core.sim.set_autopilot(true);
    Some(race)
}

fn input(fire: bool) -> PlayerInputs {
    let mut input = oag_gameplay::input::Input::new();
    let held = Button::Cross.bit() | if fire { Button::Square.bit() } else { 0 };
    input.begin_frame(Button::Cross.bit());
    input.begin_frame(held);
    PlayerInputs::single(oag_gameplay::InputSnapshot {
        buttons: input,
        ..oag_gameplay::InputSnapshot::new()
    })
}

/// One tick: no pickup anywhere but the player's Hailstorm before it is fired, fire pressed on
/// [`FIRE`].
fn step(race: &mut race::Race, tick: u32) {
    let hailstorm = Some(Weapon::Extension(ModKind::FIRST));
    for (slot, ship) in race.core.sim.world.ships.iter_mut().enumerate() {
        ship.pickup.weapon = if slot == 0 && tick <= FIRE {
            hailstorm
        } else {
            None
        };
    }
    race.tick(&input(tick == FIRE));
}

/// Rockets in the air, read off the module's state blob.
fn in_flight(race: &race::Race) -> usize {
    let blob = race
        .core
        .sim
        .extension_state(0)
        .expect("the module's state");
    (0..ROCKETS).filter(|i| blob[i * ROCKET_LEN] != 0).count()
}

struct Strike {
    tick: u32,
    stun: f32,
    shield: f32,
    kick: f32,
}

#[test]
#[ignore = "needs a Pulse disc image and --features extensions"]
fn a_volley_strikes_every_rival_and_the_race_reproduces_its_hash() {
    let Some(source) = hailstorm() else { return };
    let Some(mut race) = race_with(&source) else {
        return;
    };
    let mut hashes = Vec::new();
    for tick in 0..FIRE {
        step(&mut race, tick);
        hashes.push(race.core.sim.state_hash());
    }
    let world = &race.core.sim.world;
    let rivals: Vec<usize> = (1..usize::from(world.ship_count))
        .filter(|&slot| world.ships[slot].physics.craft_state == CraftState::Racing)
        .collect();
    assert!(rivals.len() >= 3, "a field to fire at: {rivals:?}");
    let progress = |race: &race::Race, slot: usize| race.core.sim.race_distance_of(slot);
    let from = progress(&race, 0).expect("the player's place");
    let gaps: Vec<f32> = rivals
        .iter()
        .map(|&slot| progress(&race, slot).expect("a place") - from)
        .collect();

    let mut strikes: Vec<Option<Strike>> = rivals.iter().map(|_| None).collect();
    let mut flying = 0;
    let mut snapshot = None;
    for tick in FIRE..FIRE + FLIGHT {
        let before: Vec<(f32, f32, oag_core::math::Vec3)> = rivals
            .iter()
            .map(|&slot| {
                let ship = &race.core.sim.world.ships[slot].physics;
                (ship.stun_timer, ship.shield, ship.body.linear_velocity)
            })
            .collect();
        if tick == FIRE + 40 {
            snapshot = Some((race.snapshot_sim(), hashes.len()));
        }
        step(&mut race, tick);
        hashes.push(race.core.sim.state_hash());
        flying = flying.max(in_flight(&race));
        for (i, &slot) in rivals.iter().enumerate() {
            let ship = &race.core.sim.world.ships[slot].physics;
            let (stun, shield, velocity) = before[i];
            // A tick spends a 60th of any stun; more than that back is a blast's.
            let gained = ship.stun_timer - (stun - 1.0 / 60.0).max(0.0);
            if gained > 0.25 && strikes[i].is_none() {
                strikes[i] = Some(Strike {
                    tick,
                    stun: gained,
                    shield: shield - ship.shield,
                    kick: (ship.body.linear_velocity - velocity).length(),
                });
            }
        }
    }
    assert_eq!(flying, rivals.len(), "one rocket in the air per rival");
    assert_eq!(in_flight(&race), 0, "every rocket has landed");
    for ((&slot, strike), gap) in rivals.iter().zip(&strikes).zip(&gaps) {
        let Some(strike) = strike else {
            panic!("rival {slot} ({gap:.0} units ahead) was never struck");
        };
        println!(
            "slot {slot:2}: {gap:7.1} ahead, struck at tick {} (+{}), stun +{:.3} s, shield -{:.2}, kick {:.1}",
            strike.tick,
            strike.tick - FIRE,
            strike.stun,
            strike.shield,
            strike.kick
        );
        assert!(
            strike.stun >= oag_physics::wall::STUN_PER_CONTACT - 1.0e-3,
            "slot {slot}: the push's drain arms the blast's stun"
        );
        assert!(strike.shield > 0.0, "slot {slot}: damaged");
        let strength = (gap / 300.0).clamp(0.0, 1.0);
        let extra = strike.stun - oag_physics::wall::STUN_PER_CONTACT;
        assert!(
            (extra - 0.7 * strength).abs() < 0.02,
            "slot {slot}: {extra:.3} s over the blast's stun for a strength of {strength:.2}"
        );
    }

    // Again from the start, and again from a rollback into the volley's flight: the same
    // hashes tick for tick.
    let mut again = race_with(&source).unwrap();
    for (tick, hash) in (0..FIRE + FLIGHT).zip(&hashes) {
        step(&mut again, tick);
        assert_eq!(
            again.core.sim.state_hash(),
            *hash,
            "a second run at tick {tick}"
        );
    }
    let (snapshot, at) = snapshot.unwrap();
    race.restore_sim(&snapshot);
    for (tick, hash) in (FIRE + 40..FIRE + FLIGHT).zip(&hashes[at..]) {
        step(&mut race, tick);
        assert_eq!(
            race.core.sim.state_hash(),
            *hash,
            "after the rollback at tick {tick}"
        );
    }
}
