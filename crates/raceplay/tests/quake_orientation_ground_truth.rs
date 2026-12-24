//! The Quake wave's effect frame, per title.
//!
//! **Pulse.** `Quake_Update` (`0x0891d268`) builds row 1 of the `WO_QUAKE`
//! frame as `-(+0x20)` of the record `AiTrack_LocatePosition` fills at the
//! span's midpoint - the track's interpolated `down` axis negated - and not as
//! world up. On a banked stretch the two differ; dropping the `orient` call in
//! `RaceView::advance_quake_visual` takes this to world up everywhere. The anchor
//! is the midpoint itself.
//!
//! **HD's** wave takes the same path, and only because its `Title` lifts the
//! extent law for `WO_QUAKE`: with the effect not listed `quake_frame_up` is
//! `None` everywhere, the frame never being built.
//!
//! **Pure.** `Quake_Update` (`0x08879d54`) loads `(0, 1, 0)` for the frame's
//! `Y` and calls no track lookup, and raises the anchor `10 * ((across x Y) x
//! across)` above the midpoint (`psp-pure-usa/quake.md`): world up on a banked
//! circuit where the track's up leans, and an anchor `5..=10` units above the
//! road. Dropping `oag_pure::effects`'s `extents`, its `QuakeUp::World` or its
//! `lift` fails the matching assertion here.
//!
//! **The ride.** An HD, a 2048 and an Omega race then take a wave under the
//! player: the road is lifted by HD's `StaticQuake` vertex program
//! (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "The road: a vertex program,
//! and the registers it reads"), mirrored here over the registers the race feeds
//! it, so a camera or hull the wave does not carry ends up under it. The law
//! that carries them is the same page's "The lift's law" and "2048 and Omega".
//!
//! **`#[ignore]`d and never run in CI**: it needs a disc image.

use oag_core::math::Vec3;
use oag_display::display::CameraView;
use oag_gameplay::PlayerInputs;
use oag_physics::collide::{Ray, Raycaster};
use oag_raceplay as race;

/// What a title's wave builds, as the test asserts it.
#[derive(Clone, Copy)]
enum Frame {
    /// The track's up, the anchor on the road; `must_lean` demands a banked
    /// stretch on the sampled circuit, and `washes` that the wave tints the
    /// screen (Pulse's PSP does, HD draws none).
    Track { must_lean: bool, washes: bool },
    /// World up, the anchor lifted, and the wave's own wash: Pure's.
    WorldLifted,
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_quake_frame_leans_with_the_banked_track() {
    let _ = lean_with_the_track(
        "pulse-psp-usa.chd",
        Frame::Track {
            must_lean: true,
            washes: true,
        },
    );
}

/// HD's Talon's Junction is flat where the wave runs, so only "the frame is
/// built, and is the track's up" is asked of it. The ride is checked on the same
/// load.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_hd_quake_frame_is_built_from_the_track() {
    let race = lean_with_the_track(
        "hdfury-ps3-eu-dec.iso",
        Frame::Track {
            must_lean: false,
            washes: false,
        },
    );
    if let Some(mut race) = race {
        the_road_wave_stands_where_the_running_original_puts_it(&mut race);
        the_loaded_look_back_eye_has_no_rise("HD", &mut race);
        a_quake_never_puts_the_camera_or_hull_under_the_road("HD", race);
    }
}

/// A fired wave on the running original: where its craft stood and which way it faced, then the
/// wave's age and the two edge points (`quakePointA`, `quakePointB`) in the `StaticQuake`
/// registers (`docs/ghidra/functions/ps3-hdfury-eu/quake.md`, "Where the wave stands").
struct Fired {
    craft: [f32; 3],
    forward: [f32; 3],
    seen: &'static [(f32, [f32; 3], [f32; 3])],
}

const FIRED_ON_TALONS: [Fired; 4] = [
    Fired {
        craft: [-132.06, -49.60, -175.41],
        forward: [0.9899, -0.0028, -0.1420],
        seen: &[
            (0.5829, [57.93, -50.96, -206.07], [58.04, -50.37, -166.00]),
            (1.4929, [321.46, -40.01, -186.81], [313.72, -49.70, -148.84]),
        ],
    },
    Fired {
        craft: [181.60, -36.62, 201.16],
        forward: [-0.9882, -0.0726, -0.1347],
        seen: &[
            (0.9762, [-98.80, -62.26, 108.15], [-86.11, -63.50, 70.60]),
            (1.1817, [-153.15, -66.91, 90.93], [-141.14, -68.41, 53.31]),
        ],
    },
    Fired {
        craft: [179.31, -36.78, 200.32],
        forward: [-0.9655, -0.0708, -0.2507],
        seen: &[
            (2.3749, [-428.52, 37.36, 92.91], [-424.10, 45.41, 50.40]),
            (2.4794, [-424.81, 67.80, 99.63], [-417.30, 75.95, 56.20]),
            (2.6807, [-385.09, 117.99, 110.42], [-375.01, 120.38, 64.14]),
        ],
    },
    Fired {
        craft: [-414.18, 19.33, 64.77],
        forward: [-0.1319, 0.9787, 0.1572],
        seen: &[
            (3.6467, [-791.61, 4.93, -108.66], [-755.90, 0.47, -85.79]),
            (3.7672, [-751.33, 1.65, -127.19], [-724.08, 1.01, -97.32]),
            (3.9799, [-697.62, -0.37, -158.97], [-674.62, 1.48, -127.80]),
            (3.9955, [-693.99, -0.52, -161.48], [-671.04, 1.43, -130.28]),
            (4.0693, [-676.88, -1.28, -173.22], [-654.37, 1.04, -142.36]),
        ],
    },
];

/// The road lifts along the line the original lifts it along, at the same age, from the shot to
/// a kilometre down the road.
fn the_road_wave_stands_where_the_running_original_puts_it(race: &mut race::Race) {
    race.core.sim.world.quake = None;
    let kept = race.core.sim.world.ships[0];
    let dt = race.core.sim.dt();
    let mut worst = 0.0f32;
    for fired in &FIRED_ON_TALONS {
        let body = &mut race.core.sim.world.ships[0].physics.body;
        body.position = Vec3::from_array(fired.craft);
        let forward = Vec3::from_array(fired.forward);
        body.orientation = oag_core::math::Quat::from_rotation_arc(-Vec3::Z, forward);
        race.tick(&PlayerInputs::none());
        assert!(race.core.sim.launch_quake(0), "the Quake would not launch");
        let mut before: Option<(f32, Vec3, Vec3)> = None;
        let mut left = fired.seen;
        while let Some(&(age, a, b)) = left.first() {
            race.tick(&PlayerInputs::none());
            let wave = race.core.sim.world.quake.expect("a wave in flight");
            let line = race.quake_wave();
            let now = (
                wave.age,
                Vec3::from_slice(&line.point_a[..3]),
                Vec3::from_slice(&line.point_b[..3]),
            );
            if wave.age >= age {
                let from = before.unwrap_or(now);
                let part = ((age - from.0) / dt).clamp(0.0, 1.0);
                let ours = (from.1.lerp(now.1, part), from.2.lerp(now.2, part));
                let off = ours
                    .0
                    .distance(Vec3::from_array(a))
                    .max(ours.1.distance(Vec3::from_array(b)));
                println!(
                    "HD wave at age {age:.3}: edge points {off:.2} from the original's; ours {:?}",
                    ours.0
                );
                worst = worst.max(off);
                left = &left[1..];
            }
            before = Some(now);
        }
        race.core.sim.world.quake = None;
    }
    // The firer's own lift from its grid slot, `|ship + 0x6a20|` a tick from the first with a
    // wave (same page, "The firer's own lift", run rest 1).
    race.core.sim.world.ships[0] = kept;
    race.core.sim.world.ships[0].physics.body.position = Vec3::new(-132.28, -49.60, -175.29);
    race.tick(&PlayerInputs::none());
    assert!(race.core.sim.launch_quake(0), "the Quake would not launch");
    let lifts: Vec<f32> = (0..6)
        .map(|_| {
            race.tick(&PlayerInputs::none());
            race.core.sim.world.ships[0].quake_lift
        })
        .collect();
    println!("HD firer's own lift: {lifts:.3?}");
    race.core.sim.world.quake = None;
    race.core.sim.world.ships[0] = kept;
    race.tick(&PlayerInputs::none());
    for (ours, original) in lifts.iter().zip([0.390, 0.608, 0.728, 0.618, 0.118, 0.0]) {
        assert!(
            (ours - original).abs() < 0.1,
            "the firer rode {lifts:?}, the original's {original}"
        );
    }
    assert!(
        worst < 0.6,
        "the road wave stood {worst:.2} units off the original's"
    );
}

const VITA_PACKAGE: &str = "data/extracted/vita/PCSF00007";
const OMEGA_IMAGE: &str = "data/images/omega-ps4-eu.pkg";

/// 2048 and Omega lift the static shapes named `wohdtrack`, and carry the craft by their own executable's copy of HD's law
/// (`quake.md`, "2048 and Omega"). Dropping the flag from `psp2::quake_lift`
/// marks no road; switching a title back to `QuakeHit::WaveHeight` leaves the
/// eye and the hull under the lifted road.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_quake_lifts_the_road_and_carries_the_camera_and_hull() {
    if let Some(path) = oag_testdata::exact(VITA_PACKAGE) {
        a_lifted_road_and_a_riding_craft("2048", &path, 400..800);
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_omega_quake_lifts_the_road_and_carries_the_camera_and_hull() {
    if let Some(path) = oag_testdata::image(OMEGA_IMAGE) {
        a_lifted_road_and_a_riding_craft("Omega", &path, 100..400);
    }
}

/// QUAKE LIFTS SHIPS is drawn only. Off, a Pulse or Pure race has no marked vertex and
/// keeps Pulse's ripple; on, the circuit's own road spans are marked, the camera and
/// hull ride the wave, and the simulation is bit for bit the one with it off.
/// Reverting the `dress_quake_fx` call in `load()` turns these red.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn quake_fx_is_drawn_only_on_pulse() {
    quake_fx_on_and_off("Pulse", "pulse-psp-usa.chd", true);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn quake_fx_is_drawn_only_on_pulse_ps2() {
    quake_fx_on_and_off("Pulse PS2", "pulse-ps2-eu.chd", true);
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn quake_fx_is_drawn_only_on_pure() {
    quake_fx_on_and_off("Pure", "pure-psp-usa.chd", false);
}

fn quake_fx_on_and_off(label: &str, image: &str, ripples: bool) {
    let Some(path) = oag_testdata::image(image) else {
        return;
    };
    let load = |quake_fx: bool| {
        race::load(&race::Options {
            source: path.display().to_string(),
            mode: oag_race::Mode::SingleRace,
            quake_fx,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let marked = |loaded: &race::Loaded| {
        marked_vertices(&loaded.track_model)
            + loaded.pad_model.as_ref().map_or(0, marked_vertices)
            + loaded.weapon_pad_model.as_ref().map_or(0, marked_vertices)
    };
    let off = load(false);
    assert_eq!(marked(&off), 0, "{label}: off marks road vertices");
    assert_eq!(off.ripples.track.is_some(), ripples, "{label}: off ripple");

    let on = load(true);
    assert_eq!(
        on.setup.quake_hit, off.setup.quake_hit,
        "{label}: the simulation's law moved"
    );
    assert!(on.ripples.track.is_none(), "{label}: on keeps the ripple");
    let count = marked(&on);
    println!(
        "{label}: {count} of {} track and pad vertices lift",
        on.track_model.vertices.len()
    );
    assert!(count > 1000, "{label}: only {count} vertices lift");
    for livery in &on.liveries {
        assert_eq!(marked_vertices(&livery.hull), 0, "{label}: hull marked");
    }
    let road: Vec<Vec3> = on
        .track_model
        .vertices
        .iter()
        .filter(|v| oag_mesh::mesh::unpack_quake(v.quake).0)
        .map(|v| Vec3::from_array(v.position))
        .collect();
    let race = race::Race::start(on.setup, on.view, on.modules);
    the_simulation_does_not_notice(
        label,
        race::Race::start(off.setup, off.view, off.modules),
        {
            let again = load(true);
            race::Race::start(again.setup, again.view, again.modules)
        },
    );
    // The table names road batches: a mark on a batch placed wrongly in the model
    // lands scenery far off the spline.
    let off_road = road
        .iter()
        .step_by(7)
        .filter(|p| {
            let (_, sample, _) = race.core.sim.spline().nearest(**p).expect("a sample");
            let width = sample.half_width_left.max(sample.half_width_right);
            (**p - Vec3::from_array(sample.pos)).length() > width + 25.0
        })
        .count();
    let sampled = road.len().div_ceil(7);
    println!("{label}: {off_road} of {sampled} sampled marked vertices are off the road");
    assert!(
        off_road * 100 < sampled,
        "{label}: {off_road} of {sampled} marked vertices are off the road"
    );
    a_quake_never_puts_the_camera_or_hull_under_the_road(label, race);
}

/// The same wave over the same race with the option off and on: equal state hashes and
/// heights every tick, while the drawn hull of the one with it rides.
fn the_simulation_does_not_notice(label: &str, mut off: race::Race, mut on: race::Race) {
    for race in [&mut off, &mut on] {
        for _ in 0..600 {
            race.tick(&PlayerInputs::none());
        }
        let stats = race.core.sim.quake_stats().expect("a Quake");
        let progress = race.core.sim.world.ships[0]
            .standing
            .progress
            .expect("the player is on the course");
        race.core.sim.world.quake = Some(oag_weapons::projectile::quake::Wave::launch(
            1,
            progress - BACK,
            1.0,
            &stats,
        ));
    }
    let mut apart = 0.0f32;
    let mut hd_height = 0.0f32;
    let mut taller = 0.0f32;
    for tick in 0..120 {
        off.tick(&PlayerInputs::none());
        on.tick(&PlayerInputs::none());
        assert_eq!(
            on.core.sim.state_hash(),
            off.core.sim.state_hash(),
            "{label}: tick {tick} state"
        );
        assert_eq!(
            on.core.sim.world.ships[0].quake_lift.to_bits(),
            off.core.sim.world.ships[0].quake_lift.to_bits(),
            "{label}: tick {tick} height"
        );
        let drawn = |race: &race::Race| race.ship_model_matrix().w_axis.truncate();
        let ridden = (drawn(&on) - drawn(&off)).length();
        apart = apart.max(ridden);
        // HD's law over the same wave, kept here beside the view's own: the drawn ride is
        // `QUAKE_FX_HEIGHT_SCALE` times it.
        let sim = &on.core.sim;
        let at = sim.world.ships[0].physics.body.position;
        let raw = sim.world.quake.map_or(0.0, |wave| {
            let line = on.quake_wave();
            let ends = oag_weapons::projectile::quake::CrossLine {
                left: Vec3::from_slice(&line.point_a[..3]),
                right: Vec3::from_slice(&line.point_b[..3]),
            };
            wave.raw_rise(&ends, at)
        });
        let cap = sim
            .world
            .quake
            .map_or(0.0, |w| oag_weapons::projectile::quake::amplitude(w.age));
        hd_height = oag_weapons::projectile::quake::rise_lift(hd_height, raw, cap, sim.dt());
        if hd_height > 4.0 {
            taller = taller.max(ridden / hd_height);
            assert!(
                (ridden - hd_height).abs() < 0.02 * hd_height,
                "{label}: tick {tick}: drawn ride {ridden} against HD's {hd_height}"
            );
        }
    }
    assert!(taller > 0.0, "{label}: HD's lift never rose past 4 units");
    println!("{label}: the drawn hull rode {apart:.2} apart");
    assert!(
        apart > 8.0,
        "{label}: the option moved the drawn hull {apart}"
    );
}

/// How many of a model's vertices carry `GpuVertex::quake`.
fn marked_vertices(model: &oag_mesh::mesh::Model) -> usize {
    model
        .vertices
        .iter()
        .filter(|v| oag_mesh::mesh::unpack_quake(v.quake).0)
        .count()
}

/// `road_draws` brackets the draws the road shapes make up: every circuit material ships the
/// program, so without the road scope nearly every draw carries `quake`.
fn a_lifted_road_and_a_riding_craft(
    title: &str,
    source: &std::path::Path,
    road_draws: std::ops::Range<usize>,
) {
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let (flagged, all) = quake_draws(&loaded.track_model);
    println!(
        "{title}: {flagged} of {all} track draws, {} of {} vertices carry `quake`",
        marked_vertices(&loaded.track_model),
        loaded.track_model.vertices.len()
    );
    assert!(
        road_draws.contains(&flagged),
        "{title}: {flagged} of {all} draws lift under a Quake, expected the road's {road_draws:?}"
    );
    // A craft rides on its own drawn hull; a marked hull would be lifted a
    // second time by the vertex program.
    for livery in &loaded.liveries {
        assert_eq!(
            marked_vertices(&livery.hull),
            0,
            "{title}: {}'s hull would be lifted twice",
            livery.team
        );
    }
    // The loader builds the circuit as the originals' circuit loops light it: 2048's and Omega's
    // node-bound and skinned draws take no vertex light (`weapon-lights.md`, "Which draws take them").
    let unlit = loaded
        .track_model
        .vertices
        .iter()
        .any(|v| oag_mesh::mesh::unpack_quake(v.quake).1 == Some(oag_mesh::mesh::UNLIT_BOUND));
    assert_eq!(unlit, title != "HD", "{title}: draws with no vertex light");
    let road: Vec<[f32; 3]> = loaded
        .track_model
        .vertices
        .iter()
        .filter(|v| oag_mesh::mesh::unpack_quake(v.quake).0)
        .map(|v| v.position)
        .collect();
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..5 {
        race.tick(&PlayerInputs::none());
    }
    let at = race.core.sim.world.ships[0].physics.body.position;
    let near = road
        .iter()
        .filter(|p| (Vec3::from_array(**p) - at).length() < 30.0)
        .count();
    println!("{title}: {near} marked vertices within 30 units of the player's grid slot");
    assert!(near > 0, "{title}: the road under the player does not lift");
    let mut race = every_view_rides_the_whole_lift(title, race);
    the_loaded_look_back_eye_has_no_rise(title, &mut race);
    a_quake_never_puts_the_camera_or_hull_under_the_road(title, race);
}

/// Tick by tick, for a rival's wave and for the player's own, each view's eye stands `craft up *
/// lift` from where the same rig leaves it with no lift, as 2048's rigs do
/// (`docs/ghidra/functions/vita-2048-eu-v104/camera.md`, "The Quake's offset in every rig").
fn every_view_rides_the_whole_lift(title: &str, mut race: race::Race) -> race::Race {
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    let stats = race
        .core
        .sim
        .quake_stats()
        .expect("the title authors a Quake");
    let player = race.core.sim.world.ships[0];
    let progress = player
        .standing
        .progress
        .expect("the player is on the course");
    // The peak each wave must reach: the firer's own wave starts its half width (25 units) ahead
    // of the track node nearest it, so the firer rides about a unit
    // (`vita-2048-eu-v104/quake-wave.md`, "The centre's lead").
    for (who, owner, from, peak) in [
        ("a rival's wave", 1, progress - BACK, 8.0..13.0),
        ("the firer's own", 0, progress, 1.0..1.25),
    ] {
        for view in [CameraView::Far, CameraView::Close, CameraView::Internal] {
            race.core.sim.world.ships[0] = player;
            race.core.sim.world.quake = None;
            race.set_camera_view(view);
            for _ in 0..120 {
                race.tick(&PlayerInputs::none());
            }
            let eye_of = |race: &race::Race| race.view_unshaken().inverse().w_axis.truncate();
            let rest = eye_of(&race);
            race.core.sim.world.quake = Some(oag_weapons::projectile::quake::Wave::launch(
                owner, from, 1.0, &stats,
            ));
            let (mut most, mut rows) = (0.0f32, Vec::new());
            for tick in 0..90 {
                race.tick(&PlayerInputs::none());
                let ship = race.core.sim.world.ships[0];
                let eye = eye_of(&race);
                race.core.sim.world.ships[0].quake_lift = 0.0;
                let level = eye_of(&race);
                race.core.sim.world.ships[0].quake_lift = ship.quake_lift;
                let ride = ship.physics.body.up() * ship.quake_lift;
                assert!(
                    (eye - level - ride).length() < 5.0e-3,
                    "{title} {view:?} {who} tick {tick}: the eye rode {:?}, the lift is {ride:?}",
                    eye - level
                );
                most = most.max(ship.quake_lift);
                if ship.quake_lift > 0.0 {
                    rows.push(format!(
                        "{tick}:{:.2}/{:+.2}",
                        ship.quake_lift,
                        eye.y - rest.y
                    ));
                }
            }
            println!(
                "{title} {view:?} {who}, tick:lift/eye height over rest: {}",
                rows.join(" ")
            );
            assert!(
                peak.contains(&most),
                "{title} {view:?} {who}: the lift peaked at {most}"
            );
        }
    }
    race.core.sim.world.ships[0] = player;
    race
}

/// Pure's frame is world up on both pressings' shared circuit, and the circuit
/// has a banked stretch where the track's up would differ.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_pure_quake_frame_is_world_up_and_the_anchor_is_lifted() {
    let _ = lean_with_the_track("pure-psp-usa.chd", Frame::WorldLifted);
}

fn lean_with_the_track(image: &str, expect: Frame) -> Option<race::Race> {
    let path = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: path.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..5 {
        race.tick(&PlayerInputs::none());
    }
    let stats = race
        .core
        .sim
        .quake_stats()
        .expect("the title authors a Quake");
    let length = race.core.sim.course().expect("a course").length();
    let (mut leaned, mut built, mut washed) = (0, 0, 0);
    for step in 0..40 {
        let progress = length * (step as f32 / 40.0);
        race.core.sim.world.quake = Some(oag_weapons::projectile::quake::Wave::launch(
            0, progress, 1.0, &stats,
        ));
        race.tick(&PlayerInputs::none());
        let Some(up) = race.quake_frame_up() else {
            continue;
        };
        built += 1;
        let point = race.quake_point().expect("a road point");
        let anchor = race.quake_anchor().expect("an anchor");
        let (_, sample, _) = race.core.sim.spline().nearest(point).expect("a sample");
        let track_up = (-Vec3::from_array(sample.down)).normalize();
        let lift = anchor - point;
        if race.screen_wash().is_some() {
            washed += 1;
        }
        if track_up.dot(Vec3::Y) < 0.98 {
            leaned += 1;
        }
        match expect {
            Frame::Track { .. } => {
                // The midpoint is not the course point the wave samples at, so
                // the match is to a few hundredths, not exact.
                assert!(
                    (up - track_up).length() < 0.05,
                    "step {step}: frame up {up:?}, track up {track_up:?}"
                );
                assert!(lift.length() < 1.0e-4, "step {step}: lifted by {lift:?}");
            }
            Frame::WorldLifted => {
                assert_eq!(up, Vec3::Y, "step {step}: Pure's frame is world up");
                assert!(
                    lift.length() <= 10.001 && (5.0..=10.001).contains(&lift.y),
                    "step {step}: Pure raises the anchor 10 units along up, got {lift:?}"
                );
            }
        }
    }
    assert!(built > 0, "{image}: the wave never built its frame");
    let (banked, washes) = match expect {
        Frame::Track { must_lean, washes } => (must_lean, washes),
        Frame::WorldLifted => (true, true),
    };
    assert!(
        !banked || leaned > 0,
        "no banked stretch on the sampled circuit"
    );
    assert_eq!(
        washed > 0,
        washes,
        "{image}: the wave washed the screen on {washed} of {built} steps"
    );
    Some(race)
}

/// How many of a model's draws start on a vertex carrying `GpuVertex::quake`,
/// and how many draws it has.
fn quake_draws(model: &oag_mesh::mesh::Model) -> (usize, usize) {
    let lists = [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ];
    let all: usize = lists.iter().map(|l| l.len()).sum();
    let flagged = lists
        .iter()
        .flat_map(|list| list.iter())
        .filter(|draw| {
            let first = model.indices[draw.range.start as usize] as usize;
            oag_mesh::mesh::unpack_quake(model.vertices[first].quake).0
        })
        .count();
    (flagged, all)
}

/// The surfaces the Quake's displacement reaches are the materials that ship a
/// `StaticQuake` vertex program: on Talon's Junction 281 of 2,211 draws, read off
/// the materials themselves (`quake.wesl`, `docs/ghidra/functions/
/// ps3-hdfury-eu/quake.md`). Dropping the flag from `skin::variants` marks none,
/// and no other title marks any: Pulse's own track carries no `StaticQuake`
/// program and moves through `oag_render::ripple` instead.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_hd_road_marks_the_surfaces_a_staticquake_program_reaches() {
    let (Some(hd), Some(pulse)) = (
        oag_testdata::image("hdfury-ps3-eu-dec.iso"),
        oag_testdata::image("pulse-psp-usa.chd"),
    ) else {
        return;
    };
    let load = |path: std::path::PathBuf| {
        race::load(&race::Options {
            source: path.display().to_string(),
            mode: oag_race::Mode::SingleRace,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let (flagged, all) = quake_draws(&load(hd).track_model);
    assert!(all > 2000, "Talon's Junction has {all} draws");
    assert!(
        (200..400).contains(&flagged),
        "{flagged} of {all} HD draws carry `quake`; the disc's materials say about 281"
    );
    let (flagged, all) = quake_draws(&load(pulse).track_model);
    assert!(all > 0);
    assert_eq!(flagged, 0, "Pulse marks no surface for the shader's wave");
}

/// How far behind the player the wave leaves from, so it arrives near its peak.
const BACK: f32 = 150.0;

fn lift_at(wave: &oag_mesh_render::mesh_render::QuakeWave, p: Vec3) -> f32 {
    let xyz = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]);
    let (amplitude, radius, width) = (wave.point_b[3], wave.point_a[3], wave.offset[3]);
    if amplitude <= 0.0 || radius <= 0.0 || width <= 0.0 {
        return 0.0;
    }
    let a = xyz(wave.point_a);
    let midpoint = (a + xyz(wave.point_b)) * 0.5;
    let falloff = (1.0 - (midpoint - p).length() / radius)
        .clamp(0.0, 1.0)
        .sqrt();
    let along = (a - p).cross(xyz(wave.offset)).length() / width / radius;
    amplitude * along.clamp(0.0, std::f32::consts::FRAC_PI_2).cos() * falloff
}

/// How far `p` is above the lifted road: the collision floor straight below it
/// along the craft's up, raised by what the vertex program would raise that
/// point.
fn above_the_lifted_road(
    race: &race::Race,
    wave: &oag_mesh_render::mesh_render::QuakeWave,
    up: Vec3,
    p: Vec3,
) -> f32 {
    let hit = race
        .core
        .sim
        .collision()
        .raycast(Ray::new(p + up * 20.0, -up, 80.0), None, false)
        .expect("a floor under the point");
    let lifted = lift_at(wave, hit.point);
    let wave_up = Vec3::new(wave.up[0], wave.up[1], wave.up[2]);
    (p - hit.point).dot(up) - lifted * wave_up.dot(up)
}

/// HD, 2048 and Omega only: Pulse's and Pure's rig rises five.
fn the_loaded_look_back_eye_has_no_rise(title: &str, race: &mut race::Race) {
    let body = race.core.sim.world.ships[0].physics.body;
    race.set_look_back(true);
    let eye = race.view_unshaken().inverse().w_axis.truncate();
    race.set_look_back(false);
    let from = eye - body.position;
    assert!(from.dot(body.forward()) < -0.5, "{title}: {from:?}");
    assert!(
        from.dot(body.up()).abs() < 0.05,
        "{title}: the look-back eye stands {} up the craft",
        from.dot(body.up())
    );
}

fn a_quake_never_puts_the_camera_or_hull_under_the_road(title: &str, mut race: race::Race) {
    // Past the countdown, the craft at rest on its grid slot.
    race.core.sim.world.quake = None;
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    let stats = race
        .core
        .sim
        .quake_stats()
        .expect("the title authors a Quake");
    let player = race.core.sim.world.ships[0];
    let progress = player
        .standing
        .progress
        .expect("the player is on the course");
    let up = player.physics.body.up();

    for view in [CameraView::Far, CameraView::Close, CameraView::Internal] {
        // Slot 1's wave, so the hit lands as it does in play.
        race.core.sim.world.ships[0] = player;
        race.core.sim.world.quake = None;
        race.set_camera_view(view);
        for _ in 0..120 {
            race.tick(&PlayerInputs::none());
        }
        race.core.sim.world.quake = Some(oag_weapons::projectile::quake::Wave::launch(
            1,
            progress - BACK,
            1.0,
            &stats,
        ));
        let (mut eye_least, mut hull_least) = (f32::MAX, f32::MAX);
        let (mut road_most, mut hull_rise) = (0.0f32, 0.0f32);
        let hull_at_rest = race.ship_model_matrix().w_axis.truncate();
        let floor_at_rest = race
            .core
            .sim
            .collision()
            .raycast(Ray::new(hull_at_rest, -up, 20.0), None, false)
            .expect("a floor under the craft")
            .point;
        for _ in 0..90 {
            race.tick(&PlayerInputs::none());
            let wave = race.quake_wave();
            let eye = race.view_unshaken().inverse().w_axis.truncate();
            let hull = race.ship_model_matrix().w_axis.truncate();
            eye_least = eye_least.min(above_the_lifted_road(&race, &wave, up, eye));
            hull_least = hull_least.min(above_the_lifted_road(&race, &wave, up, hull));
            road_most = road_most.max(lift_at(&wave, floor_at_rest));
            hull_rise = hull_rise.max((hull - hull_at_rest).dot(up));
        }
        println!(
            "{title} {view:?}: eye {eye_least:.2} and hull {hull_least:.2} above the lifted \
             road at least; road rose {road_most:.2}, hull {hull_rise:.2}"
        );
        assert!(
            road_most > 8.0,
            "{title} {view:?}: the wave never reached the craft"
        );
        assert!(
            eye_least > 0.0,
            "{title} {view:?}: the eye went {eye_least} under the road"
        );
        assert!(
            hull_least > 0.0,
            "{title} {view:?}: the hull went {hull_least} under the road"
        );
    }
}
