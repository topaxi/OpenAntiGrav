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
use oag_weapons::projectile::quake::LiftLaw;
use oag_weapons::projectile::quake::{LAUNCH_LEAD, Wave, half_width};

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
    let lead = match race.core.sim.quake_law() {
        LiftLaw::Rise => half_width(age),
        LiftLaw::Smoothed => LAUNCH_LEAD,
    };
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
    race.view.rig.view = oag_display::display::CameraView::Internal;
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
    oag_mesh::camera::internal::view(
        race.view.camera_target(&race.core),
        &race.view.rig.rigs.internal,
        race.core.ship().physics.roll_phase,
        race.core.ship().physics.camera_lean,
        lift,
        oag_core::math::Vec3::ZERO,
    )
}

/// A real wave over the player under `law`, in the cockpit view.
fn fly_wave_in_the_cockpit(law: QuakeHit) -> Flown {
    let mut race = quake_race();
    race.core.sim.quake_hit = law;
    race.view.rig.view = oag_display::display::CameraView::Internal;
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
    stand_as_hd_did(&mut race);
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

/// Where that craft stood from the track node its wave left from, along the road and above it
/// (same page, "Where the wave stands").
const HD_GRID_FROM_NODE: (f32, f32) = (-2.16, 1.07);

/// Puts the player where HD's stood against the fixture's third node, 20 units down its
/// straight road.
fn stand_as_hd_did(race: &mut Race) {
    let node = Vec3::new(20.0, oag_vex::track::HOVER_LIFT, 0.0);
    let (along, above) = HD_GRID_FROM_NODE;
    let body = &mut race.core.sim.world.ships[0].physics.body;
    body.position = node + Vec3::new(along, above, 0.0);
    body.linear_velocity = Vec3::ZERO;
    race.tick(&PlayerInputs::default());
    let body = &mut race.core.sim.world.ships[0].physics.body;
    body.position = node + Vec3::new(along, above, 0.0);
    body.linear_velocity = Vec3::ZERO;
}

#[test]
fn a_rising_wave_lifts_its_own_firer_as_much_as_hd_does() {
    let lifts = firers_lift_at_rest(
        QuakeHit::WaveRise {
            origin: Origin::Measured,
        },
        // The fixture's course is a short ring: a longer run sees the wave come round again.
        10,
    );
    for (tick, (ours, original)) in lifts.iter().zip(HD_FIRER_LIFT_AT_REST).enumerate() {
        assert!(
            (ours - original).abs() < 0.08,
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
    stand_as_hd_did(&mut race);
    assert!(race.core.sim.launch_quake(0), "the Quake would not launch");
    // The title's own wave leaves from the craft, not from the node HD's leaves from.
    let node = race
        .core
        .sim
        .course
        .as_deref()
        .and_then(|course| course.progress_at(2 * Spline::STEPS_PER_SEGMENT));
    let wave = race.core.sim.world.quake.as_mut().expect("just launched");
    wave.progress = node.expect("the third node is on the ring");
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
        let rides = firers_drawn_ride_with_quake_fx(law, 10);
        for (tick, (ours, original)) in rides.iter().zip(HD_FIRER_LIFT_AT_REST).enumerate() {
            assert!(
                (ours - original).abs() < 0.08,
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

/// The player's view with its lift at `lift`, the race left as it was.
fn view_at_lift(race: &mut Race, lift: f32) -> Mat4 {
    let held = std::mem::replace(&mut race.core.sim.world.ships[0].quake_lift, lift);
    let view = race.view.tick_view_unshaken(&race.core);
    race.core.sim.world.ships[0].quake_lift = held;
    view
}

/// 2048's rigs (`0x811bd89a` far and close, `0x811be2b0` internal) and Omega's add the whole
/// offset, `craft up * h`, to the eye and to the look-at, after the spring and after the craft
/// scale: the picture moves by that vector and turns not at all. On a banked craft, so world up
/// and the craft's up are told apart (`docs/ghidra/functions/vita-2048-eu-v104/camera.md`, "The
/// Quake's offset in every rig").
#[test]
fn every_2048_and_omega_rig_moves_by_the_craft_up_times_the_lift_and_does_not_turn() {
    use oag_display::display::CameraView;
    for title in [oag_2048::TITLE, oag_omega::TITLE] {
        for view in [CameraView::Far, CameraView::Close, CameraView::Internal] {
            let mut race = quake_race();
            race.core.sim.quake_hit = title.weapons.quake_hit;
            race.view.rig.params.craft_scale = 0.75;
            race.view.rig.view = view;
            race.tick(&PlayerInputs::default());
            let body = &mut race.core.sim.world.ships[0].physics.body;
            body.orientation = Quat::from_axis_angle(body.forward(), 0.6) * body.orientation;
            let up = body.up();
            assert!(up.dot(Vec3::Y) < 0.9, "the craft must stand banked");

            let level = view_at_lift(&mut race, 0.0);
            let lifted = view_at_lift(&mut race, 8.0);
            let (from, to) = (level.inverse(), lifted.inverse());
            let moved = (to.w_axis - from.w_axis).truncate();
            assert!(
                (moved - up * 8.0).length() < 1.0e-3,
                "{view}: the eye moved {moved:?}, the craft's up times the lift is {:?}",
                up * 8.0
            );
            for (a, b) in [
                (from.x_axis, to.x_axis),
                (from.y_axis, to.y_axis),
                (from.z_axis, to.z_axis),
            ] {
                assert!((a - b).length() < 1.0e-5, "{view}: the view turned");
            }
        }
    }
}

/// The spring follows the craft's body, which the wave does not move: the lift is added to what
/// it leaves and never fed back, so it arrives and goes without lag. The wave is the craft's own,
/// which lifts it and does not hit it, so nothing else tells the two races apart.
#[test]
fn the_chase_spring_never_sees_the_lift() {
    let flown = |waved: bool| {
        let mut race = quake_race();
        race.core.sim.quake_hit = oag_2048::TITLE.weapons.quake_hit;
        if waved {
            let mut wave = wave_on_the_player(&race, 0.3);
            wave.owner = 0;
            race.core.sim.world.quake = Some(wave);
        }
        let mut peak = 0.0f32;
        let sprung: Vec<_> = (0..6)
            .map(|_| {
                race.tick(&PlayerInputs::default());
                peak = peak.max(race.core.sim.world.ships[0].quake_lift);
                race.view.rig.chase.sprung_eye()
            })
            .collect();
        (sprung, peak)
    };
    let (still, _) = flown(false);
    let (ridden, peak) = flown(true);
    assert!(peak > 5.0, "the wave lifted the craft by {peak} only");
    assert_eq!(still, ridden);
}

/// The race fixture at Phantom under `title`'s Quake, with 2048's authored class factors.
fn phantom_race(title: &oag_title::Title, mode: Mode) -> Race {
    let mut race = quake_race();
    race.core.sim.world.quake = None;
    race.core.sim.world.race[0].mode = mode;
    race.core.sim.class = "PHANTOM".into();
    race.core.sim.quake_hit = title.weapons.quake_hit;
    race.core.sim.weapons = Some(std::sync::Arc::new(
        oag_tables::weapons::parse(
            r#"<WeaponStats>
                 <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
                 <Weapon type="Quake"><Stats absorb="1" damage="2" radius="3" slowdown_time="4"
                   venomspeed="1.0" flashspeed="1.1" rapierspeed="1.3" phantomspeed="1.5"/></Weapon>
               </WeaponStats>"#,
        )
        .expect("the fixture table must parse"),
    ));
    race
}

/// `ps3-hdfury-eu/quake.md`, "Where the wave stands", and 2048's `quake-wave.md`:
/// `270 * factor * t` of travel, plus `25 + 10 t` straight on along the track.
#[test]
fn a_rising_waves_line_stands_where_the_original_puts_it() {
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        let mut race = phantom_race(title, Mode::SingleRace);
        assert!(race.core.sim.launch_quake(0));
        let line_at = |race: &Race| {
            let wave = race.core.sim.world.quake.expect("a wave in flight");
            let line = race.core.sim.quake_line(&wave).expect("on the course");
            (wave, line, (line.left + line.right) * 0.5)
        };
        // The fixture's road is one straight path of eight nodes, 10 units apart along `x`: a
        // wave walks its 70 units and steps from the last node onto the first.
        let start = line_at(&race).2.x - 25.0;
        let dt = race.core.sim.dt;
        let mut ticks = 0;
        for checked in [1, 6, 30, 150] {
            while ticks < checked {
                race.advance_quake();
                ticks += 1;
            }
            let (wave, line, middle) = line_at(&race);
            let t = ticks as f32 * dt;
            let node = (start + 270.0 * 1.5 * t).rem_euclid(70.0);
            let want = node + 25.0 + 10.0 * t;
            assert!(
                (middle.x - want).abs() < 0.05,
                "{:?} tick {ticks}: the line is at {}, not {want}",
                title.weapons.quake_hit,
                middle.x
            );
            let peak = oag_weapons::projectile::quake::amplitude(wave.age);
            assert!((wave.raw_rise(&line, middle) - peak).abs() < 1.0e-3);
        }
    }
}

#[test]
fn the_class_factor_is_every_rising_waves_and_not_an_eliminators() {
    let speed = |title: &oag_title::Title, mode| phantom_race(title, mode).core.sim.quake_speed();
    for title in [oag_hd::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        assert_eq!(speed(title, Mode::SingleRace), 405.0);
        assert_eq!(speed(title, Mode::Eliminator), 270.0);
    }
    assert_eq!(speed(oag_pulse::TITLE, Mode::SingleRace), 270.0);
}
