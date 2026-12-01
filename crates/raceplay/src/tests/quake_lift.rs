//! What a Quake's wave does to the craft it reaches: the smoothed wave height
//! `Ship::quake_lift`, the hit it gates, and the camera it lifts.
//!
//! The unit laws are in `oag_weapons::projectile::quake`'s tests; these are the
//! wiring of them through `Race::tick`.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_title::Origin;
use oag_title::weapons::QuakeHit;
use oag_weapons::projectile::quake::{LAUNCH_LEAD, Wave};

fn quake_race() -> Race {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::SingleRace;
    setup.weapons = Some(one_quake_table());
    let mut race = Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ships[1].handling = hulled_handling();
    race.tick(&PlayerInputs::default());
    race
}

fn quake_hits(race: &mut Race) -> usize {
    race.core
        .sim
        .drain_cues()
        .into_iter()
        .filter(|e| e.cue == Cue::QuakeHit && e.slot == 0)
        .count()
}

/// A wave the other craft fired, born so its bump arrives on slot 0 this tick.
fn wave_on_the_player(race: &Race, age: f32) -> Wave {
    let progress = race.core.sim.world.ships[0]
        .standing
        .progress
        .expect("the first tick locates the craft");
    let lead = race.core.sim.quake_hit.rise_lead().unwrap_or(LAUNCH_LEAD);
    let mut wave = Wave::launch(1, progress - lead, 1.0, &Default::default());
    wave.damage = 5.0;
    wave.slowdown_time = 2.0;
    wave.age = age;
    wave
}

#[test]
fn a_wave_reaching_the_player_lifts_it_and_hits_once() {
    let mut race = quake_race();
    let _ = race.core.sim.drain_cues();
    race.core.sim.world.quake = Some(wave_on_the_player(&race, 0.3));
    let mut hits = 0;
    let mut peak = 0.0f32;
    for _ in 0..3 {
        race.tick(&PlayerInputs::default());
        hits += quake_hits(&mut race);
        peak = peak.max(race.core.sim.world.ships[0].quake_lift);
    }
    assert!(peak > 0.1, "the wave never lifted the craft: {peak}");
    assert_eq!(hits, 1, "the hit lands once on the rising edge");
}

#[test]
fn the_lift_keeps_decaying_after_the_wave_is_gone() {
    let mut race = quake_race();
    // Born one tick short of its end, so it expires this tick and is dropped.
    let mut wave = wave_on_the_player(&race, 4.999);
    wave.owner = 1;
    race.core.sim.world.quake = Some(wave);
    race.core.sim.world.ships[0].quake_lift = 1.0;
    race.tick(&PlayerInputs::default());
    assert!(
        race.core.sim.world.quake.is_none(),
        "the wave should have expired"
    );
    let after_expiry = race.core.sim.world.ships[0].quake_lift;
    assert!(
        after_expiry > 0.0 && after_expiry < 1.0,
        "the lift froze or vanished with the wave: {after_expiry}"
    );
    race.tick(&PlayerInputs::default());
    assert!(race.core.sim.world.ships[0].quake_lift < after_expiry);
}

#[test]
fn the_cockpit_view_rises_with_the_lift() {
    let mut race = quake_race();
    race.view.camera_view = oag_display::display::CameraView::Internal;
    let level = race.view.tick_view_unshaken(&race.core);
    race.core.sim.world.ships[0].quake_lift = 2.0;
    let lifted = race.view.tick_view_unshaken(&race.core);
    assert_ne!(level, lifted, "the cockpit eye ignores the wave height");
}

/// What the player's cockpit looked like at the tick a wave lifted the craft most.
struct Flown {
    hits: usize,
    peak: f32,
    view: Mat4,
    level: Mat4,
    lifted: Mat4,
}

/// The cockpit rig's view of the player's craft with the Quake lift forced to `lift`.
fn cockpit_view_with(race: &Race, lift: f32) -> Mat4 {
    oag_render::camera::internal::view(
        race.view.camera_target(&race.core),
        &race.view.internal_params,
        race.core.ship().physics.roll_phase,
        race.core.ship().physics.camera_lean,
        lift,
    )
}

/// A real wave over the player under `law`, in the cockpit view.
fn fly_wave_in_the_cockpit(law: QuakeHit) -> Flown {
    let mut race = quake_race();
    race.core.sim.quake_hit = law;
    race.view.camera_view = oag_display::display::CameraView::Internal;
    let _ = race.core.sim.drain_cues();
    race.core.sim.world.quake = Some(wave_on_the_player(&race, 0.3));
    let mut flown = Flown {
        hits: 0,
        peak: 0.0,
        view: Mat4::IDENTITY,
        level: Mat4::IDENTITY,
        lifted: Mat4::IDENTITY,
    };
    for _ in 0..3 {
        race.tick(&PlayerInputs::default());
        flown.hits += quake_hits(&mut race);
        let lift = race.core.sim.world.ships[0].quake_lift;
        if lift > flown.peak {
            flown.peak = lift;
            flown.view = race.view.tick_view_unshaken(&race.core);
            flown.level = cockpit_view_with(&race, 0.0);
            flown.lifted = cockpit_view_with(&race, lift);
        }
    }
    flown
}

#[test]
fn a_title_that_lifts_the_eye_shows_the_wave_in_the_cockpit() {
    let flown = fly_wave_in_the_cockpit(QuakeHit::WaveHeight {
        origin: Origin::Chosen,
    });
    assert!(flown.peak > 0.1, "the wave never lifted the craft");
    assert_ne!(flown.level, flown.lifted, "the lift must move the eye");
    assert_eq!(flown.view, flown.lifted, "the eye did not ride the wave");
    assert_eq!(flown.hits, 1);
}

/// Pure's law: the hit still lands once and the smoothed height still rises (it is
/// the gate's state), but the cockpit view is the level one at the tick it peaks.
#[test]
fn a_title_that_holds_the_eye_level_keeps_the_hit_and_not_the_lift() {
    let flown = fly_wave_in_the_cockpit(QuakeHit::WaveHeightEyeLevel {
        origin: Origin::Chosen,
        eye_origin: Origin::Chosen,
    });
    assert!(flown.peak > 0.1, "the wave never lifted the craft");
    assert_ne!(flown.level, flown.lifted, "the lift must move the eye");
    assert_eq!(flown.view, flown.level, "the eye rode a wave it should not");
    assert_eq!(flown.hits, 1, "the hit gate must survive a level eye");
}

/// The firer's own lift, tick by tick, from a Quake it launches at rest.
fn firers_lift_at_rest(law: QuakeHit, ticks: usize) -> Vec<f32> {
    let mut race = quake_race();
    race.core.sim.quake_hit = law;
    assert!(race.core.sim.launch_quake(0), "the Quake would not launch");
    (0..ticks)
        .map(|_| {
            race.tick(&PlayerInputs::default());
            race.core.sim.world.ships[0].quake_lift
        })
        .collect()
}

/// The firer's `|ship + 0x6a20|` on RPCS3 after Wipeout HD's player fired its own Quake from
/// the grid, one 1/60 s tick at a time, the first tick with a wave onward
/// (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "The firer's own lift", run rest 1).
const HD_FIRER_LIFT_AT_REST: [f32; 6] = [0.390, 0.608, 0.728, 0.618, 0.118, 0.0];

#[test]
fn a_rising_wave_lifts_its_own_firer_as_much_as_hd_does() {
    let lifts = firers_lift_at_rest(
        QuakeHit::WaveRise {
            origin: Origin::Measured,
            lead: QuakeHit::RISE_LEAD,
        },
        // The fixture's course is a short ring: a longer run sees the wave come round again.
        12,
    );
    for (tick, (ours, original)) in lifts.iter().zip(HD_FIRER_LIFT_AT_REST).enumerate() {
        assert!(
            (ours - original).abs() < 0.03,
            "tick {tick}: ours {ours}, HD {original} (all {lifts:?})"
        );
    }
    assert!(
        lifts[HD_FIRER_LIFT_AT_REST.len()..]
            .iter()
            .all(|&h| h == 0.0),
        "the firer is lifted past the tick HD drops it: {lifts:?}"
    );
}

#[test]
fn a_firer_is_not_lifted_by_the_wave_pulse_starts_ahead_of_it() {
    let lifts = firers_lift_at_rest(
        QuakeHit::WaveHeight {
            origin: Origin::Chosen,
        },
        20,
    );
    assert!(lifts.iter().all(|&h| h == 0.0), "{lifts:?}");
}

/// The drawn ride of the firer's hull and cameras, tick by tick, on a title whose own law does
/// not lift it, with QUAKE LIFTS SHIPS on.
fn firers_drawn_ride_with_quake_fx(law: QuakeHit, ticks: usize) -> Vec<f32> {
    let mut race = quake_race();
    race.core.sim.quake_hit = law;
    race.view.quake_fx = Some(Default::default());
    assert!(race.core.sim.launch_quake(0), "the Quake would not launch");
    (0..ticks)
        .map(|_| {
            race.tick(&PlayerInputs::default());
            race.view.wave_ride(&race.core, 0).length()
        })
        .collect()
}

#[test]
fn quake_lifts_ships_lifts_its_own_firer_as_much_as_hd_does_on_pulse_and_pure() {
    let pulse = QuakeHit::WaveHeight {
        origin: Origin::Chosen,
    };
    let pure = QuakeHit::WaveHeightEyeLevel {
        origin: Origin::Chosen,
        eye_origin: Origin::Chosen,
    };
    for law in [pulse, pure] {
        let rides = firers_drawn_ride_with_quake_fx(law, 12);
        for (tick, (ours, original)) in rides.iter().zip(HD_FIRER_LIFT_AT_REST).enumerate() {
            assert!(
                (ours - original).abs() < 0.03,
                "{law:?} tick {tick}: ours {ours}, HD {original} (all {rides:?})"
            );
        }
        assert!(
            rides[HD_FIRER_LIFT_AT_REST.len()..]
                .iter()
                .all(|&h| h == 0.0),
            "{rides:?}"
        );
    }
}
