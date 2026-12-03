//! Every title's particles come out of its original's shared pool
//! (`docs/ghidra/functions/ps3-hdfury-eu/particle-pool.md`), through the race loader's own
//! entry point.
//!
//! 2048, Omega and Pulse's PS2 disc author an effect that passes the 256 an instance holds
//! without a pool, so one instance of it must keep more. Pulse's PSP disc and Pure author none
//! (their heaviest single instances peak at 152 and 229), so there the title's pool is what a
//! stage of many instances stops at.

use std::sync::Arc;

use oag_assets::Archives;
use oag_core::Rng;
use oag_core::math::Vec3;
use oag_fx::psys::{Effect, MAX_PARTICLES, Stage, System, TICK_HZ};
use oag_title::{Title, engine_effects};

fn load(path: &str, title: &Title, open: Open, name: &'static str) -> Option<Effect> {
    let source = oag_testdata::exact(path)?;
    let mut archives = open(&source.display().to_string()).expect("the source opens");
    let platform = archives.layout.platform;
    let (effect, _) = crate::assets::listed_particle_effect(
        &mut archives,
        title.race.effect_dir_for("track"),
        title.effects,
        name,
        title.looks.particle_laws.applies(platform),
        title.effects.colour_walk,
        title.effects,
    )
    .expect("the effect loads");
    Some(effect)
}

type Open = fn(&str) -> oag_assets::Result<Archives>;

/// The most particles one instance holds over `ticks`.
fn peak_of_one(effect: &Effect, ticks: usize) -> usize {
    let (mut system, mut rng) = (System::new(), Rng::new(1));
    system.ignite(effect, Vec3::ZERO, 1.0);
    (0..ticks)
        .map(|_| {
            system.advance(effect, 1.0 / TICK_HZ, Vec3::ZERO, Vec3::Y, &mut rng);
            system.alive_count()
        })
        .max()
        .unwrap_or(0)
}

fn check_one_instance_passes_its_own_slots(effect: &Effect, pool: usize, at_least: usize) {
    assert_eq!(effect.pool, Some(pool));
    let peak = peak_of_one(effect, 600);
    assert!(
        peak >= at_least && at_least > MAX_PARTICLES,
        "{peak} particles, the pool holds {pool}"
    );
}

/// `instances` of `effect` playing at once hold the pool and never more, where the same stage
/// without one holds more than the pool. Room is counted at the start of a tick, so a slot freed
/// during a tick is filled on the next and the peak sits just under.
fn check_the_stage_stops_at_the_pool(effect: Effect, pool: usize, instances: usize) {
    assert_eq!(effect.pool, Some(pool));
    let peak = |effect: Effect| {
        let effect = Arc::new(effect);
        let (mut stage, mut rng) = (Stage::new(), Rng::new(1));
        for i in 0..instances {
            stage.play(&effect, Vec3::X * i as f32, 1.0);
        }
        (0..600)
            .map(|_| {
                stage.advance(1.0 / TICK_HZ, &mut rng);
                stage.alive_count()
            })
            .max()
            .unwrap_or(0)
    };
    let mut unpooled = effect.clone();
    unpooled.pool = None;
    let (held, free) = (peak(effect), peak(unpooled));
    assert!(free > pool, "{free} unpooled, the pool holds {pool}");
    assert!(held <= pool && held > pool - pool / 20, "{held} of {pool}");
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulses_psp_effects_share_a_pool_of_2048() {
    let Some(effect) = load(
        "data/images/pulse-psp-usa.chd",
        oag_pulse::TITLE,
        oag_pulse::open,
        engine_effects::MISSILE_FLARE_EFFECT,
    ) else {
        return;
    };
    check_the_stage_stops_at_the_pool(effect, 2048, 24);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn pulses_ps2_rocket_blast_keeps_more_than_256_particles() {
    let Some(effect) = load(
        "data/images/pulse-ps2-eu.chd",
        oag_pulse::TITLE,
        oag_pulse::open,
        engine_effects::CRAFT_BLAST_EFFECT,
    ) else {
        return;
    };
    check_one_instance_passes_its_own_slots(&effect, 2048, MAX_PARTICLES + 1);
}

#[test]
#[ignore = "needs data/images/pure-psp-usa.chd"]
fn pures_effects_share_a_pool_of_4096() {
    let Some(effect) = load(
        "data/images/pure-psp-usa.chd",
        oag_pure::TITLE,
        oag_pure::open,
        engine_effects::QUAKE_EFFECT,
    ) else {
        return;
    };
    check_the_stage_stops_at_the_pool(effect, 4096, 24);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_2048_detonator_emp_keeps_more_than_256_particles() {
    let Some(effect) = load(
        "data/extracted/vita/PCSF00007",
        oag_2048::TITLE,
        oag_2048::open,
        engine_effects::DETONATOR_EMP_EFFECT,
    ) else {
        return;
    };
    check_one_instance_passes_its_own_slots(&effect, 8192, 1000);
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn the_omega_detonator_emp_keeps_more_than_256_particles() {
    let Some(effect) = load(
        "data/extracted/ps4",
        oag_omega::TITLE,
        oag_omega::open,
        engine_effects::DETONATOR_EMP_EFFECT,
    ) else {
        return;
    };
    check_one_instance_passes_its_own_slots(&effect, 8192, 1000);
}
