//! Photo mode's rewind and accumulated shot on a fixture race: the live race comes back to the
//! bit, a seek lands on the recorded run, a ship blur holds the camera while a track blur
//! follows it, and a lens sample keeps the focus plane sharp. The same claims through the game,
//! on a disc, are `oag-game`'s `photo_mode_ground_truth`.

use super::reconcile_predict::fixture;
use super::*;
use crate::photo::LensShift;
use crate::photo::effects::{Blur, Row};
use crate::photo::rewind::Rewind;
use crate::photo::shot::{Mover, Plan, Shot};
use crate::timeline::Keeper;
use oag_gameplay::PlayerInputs;
use oag_replay::Header;
use oag_title::photo::Accumulation;

const LIVE: u64 = 300;

fn inputs(tick: u64) -> PlayerInputs {
    PlayerInputs::single(
        InputSnapshot {
            stick_x: (tick as f32 * 0.07).sin() * 0.8,
            ..InputSnapshot::default()
        }
        .sanitised(),
    )
}

/// A recorded fixture race driven to `LIVE`, with its keeper fed as the session feeds it, and
/// the text of its simulation at every tick.
fn driven() -> (Box<Race>, Keeper, Vec<String>) {
    let (race, keeper, text, _) = driven_with_hashes();
    (race, keeper, text)
}

fn driven_with_hashes() -> (Box<Race>, Keeper, Vec<String>, Vec<u64>) {
    // Boxed: a `Race` is large, and a test thread's stack holds the few that a debug build copies.
    let mut race = Box::new(Race::start(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    race.start_recording(Header::new("fixture", "t", "m", "c", "d", 0));
    let mut keeper = Keeper::new(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
        &race,
    );
    let mut text = vec![format!("{:?}", race.core.sim)];
    let mut hashes = vec![race.core.sim.state_hash()];
    for tick in 0..LIVE {
        race.tick(&inputs(tick));
        race.core.sim.drain_cues();
        keeper.keep(&race);
        text.push(format!("{:?}", race.core.sim));
        hashes.push(race.core.sim.state_hash());
    }
    (race, keeper, text, hashes)
}

/// The field the frames are drawn with, in degrees, at the 16:9 the tests draw at.
fn drawn(race: &Race) -> f32 {
    race.drawn_fov_degrees(16.0 / 9.0, oag_display::display::Fov::AUTHORED)
}

fn open(race: &mut Race) {
    assert!(race.photo_begin(false, false, None));
    race.photo_offer(Some(Accumulation::HD), true);
}

/// Fails if a seek put the wrong state in, if the live state was not put back, or if the
/// recording took in the ticks the rewind played.
#[test]
fn a_rewind_lands_on_the_recorded_run_and_leaves_the_live_race_to_the_bit() {
    let (mut race, mut keeper, text, hashes) = driven_with_hashes();
    let recorded = race.recorded().expect("recording").ticks();
    open(&mut race);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("a race that is running");
    assert!(rewind.resimulates());
    // Out of order on purpose, across keyframes and on them, forward and back.
    for target in [0, 61, 17, 150, 299, 120, 121, 300, 1, 240] {
        assert_eq!(rewind.seek(&mut keeper, &mut race, target), target);
        assert_eq!(race.core.sim.world.tick, target);
        // Tick 0 is the keyframe before the plans were learned: the same state, a flag apart in
        // the text, so the hash judges it.
        if target > 0 {
            assert!(
                format!("{:?}", race.core.sim) == text[target as usize],
                "tick {target} differs from the recorded run"
            );
        } else {
            assert_eq!(race.core.sim.state_hash(), hashes[0]);
        }
    }
    rewind.end(&mut keeper, &mut race);
    assert!(
        format!("{:?}", race.core.sim) == text[LIVE as usize],
        "the live race was not put back"
    );
    assert_eq!(
        race.recorded().expect("still recording").ticks(),
        recorded,
        "the ticks the rewind played are not in the recording"
    );
}

/// Fails if playing a rewind on from a scrub (the PLAY row) lands anywhere but on the recorded run,
/// tick by tick, or goes past the live tick.
#[test]
fn playing_on_from_a_scrub_follows_the_recorded_run_to_the_live_tick() {
    let (mut race, mut keeper, text) = driven();
    open(&mut race);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("a race that is running");
    rewind.seek(&mut keeper, &mut race, 100);
    for tick in 101..=LIVE {
        assert!(rewind.step(&mut race), "tick {tick} is played");
        assert_eq!(rewind.at(), tick);
        assert!(
            format!("{:?}", race.core.sim) == text[tick as usize],
            "tick {tick} differs from the recorded run"
        );
    }
    assert!(!rewind.step(&mut race), "and it stops at the live tick");
    rewind.end(&mut keeper, &mut race);
    assert!(
        format!("{:?}", race.core.sim) == text[LIVE as usize],
        "the live race was not put back"
    );
}

/// Fails if the race that goes on after a visit is not the one that never had it.
#[test]
fn a_race_that_goes_on_after_a_rewind_hashes_as_one_that_was_not_visited() {
    let (mut visited, mut keeper, _) = driven();
    let (mut control, _, _) = driven();
    open(&mut visited);
    let mut rewind = Rewind::begin(&mut keeper, &mut visited).expect("running");
    rewind.seek(&mut keeper, &mut visited, 77);
    rewind.seek(&mut keeper, &mut visited, 200);
    rewind.end(&mut keeper, &mut visited);
    visited.photo_end();
    for tick in LIVE..LIVE + 200 {
        visited.tick(&inputs(tick));
        control.tick(&inputs(tick));
        keeper.keep(&visited);
        assert_eq!(
            visited.core.sim.state_hash(),
            control.core.sim.state_hash(),
            "tick {tick}"
        );
    }
}

/// A race that records nothing has no inputs to play: a seek stops at a whole keyframe.
#[test]
fn with_no_recording_a_seek_stops_at_the_keyframe_before_it() {
    let mut race = Box::new(Race::start(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    let mut keeper = Keeper::new(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
        &race,
    );
    for tick in 0..LIVE {
        race.tick(&inputs(tick));
        keeper.keep(&race);
    }
    open(&mut race);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("running");
    assert!(!rewind.resimulates());
    assert_eq!(rewind.seek(&mut keeper, &mut race, 150), 120);
    assert_eq!(race.core.sim.world.tick, 120);
    rewind.end(&mut keeper, &mut race);
    assert_eq!(race.core.sim.world.tick, LIVE);
}

fn blur(race: &mut Race, kind: i32, shutter: i32) {
    race.photo_effects(|effects| {
        effects.select(Row::MotionBlur);
        effects.adjust(kind);
        effects.select(Row::Shutter);
        effects.adjust_row(Row::Shutter, shutter - effects.shutter());
    });
}

#[test]
fn the_plan_spreads_its_frames_over_the_shutter_and_ends_on_the_shot() {
    let (mut race, _, _) = driven();
    open(&mut race);
    let photo = race.photo().expect("open");
    assert!(
        Plan::new(photo, LIVE, true, drawn(&race)).is_none(),
        "nothing asked, the frame on screen"
    );
    blur(&mut race, 1, 100);
    let photo = race.photo().expect("open");
    let plan = Plan::new(photo, LIVE, true, drawn(&race)).expect("a track blur");
    assert_eq!(plan.frames(), 120);
    assert_eq!(plan.blur(), Some((Blur::Track, 15.0)));
    let first = plan.frame(0);
    assert_eq!((first.stand, first.alpha), (LIVE - 15, 1.0));
    let last = plan.frame(119);
    assert_eq!((last.stand, last.alpha), (LIVE, 1.0));
    let mut time = f32::MIN;
    for index in 0..120 {
        let frame = plan.frame(index);
        let t = (frame.stand as f32 - 1.0) + frame.alpha;
        assert!(t >= time, "frame {index} goes back in time");
        time = t;
    }
    assert!(
        Plan::new(photo, LIVE, false, drawn(&race)).is_none(),
        "with no recording there is no blur to draw"
    );
    // A short shutter stays within a tick or two of the shot.
    blur(&mut race, 0, 20);
    let photo = race.photo().expect("open");
    let short = Plan::new(photo, LIVE, true, drawn(&race)).expect("still a blur");
    assert!(short.frame(0).stand >= LIVE - 1);
    // 2048's ship shutter is a twentieth of the track's.
    race.photo_offer(Some(Accumulation::WIPEOUT_2048), true);
    blur(&mut race, 1, 100);
    let photo = race.photo().expect("open");
    let ship = Plan::new(photo, LIVE, true, drawn(&race)).expect("a ship blur");
    assert_eq!(ship.frames(), 130);
    let (kind, ticks) = ship.blur().expect("blur");
    assert_eq!(kind, Blur::Ship);
    assert!((ticks - 0.75).abs() < 1e-4, "{ticks}");
}

#[test]
fn the_lens_samples_surround_the_centre_and_average_to_it() {
    let (mut race, _, _) = driven();
    open(&mut race);
    race.photo_effects(|effects| {
        effects.select(Row::DepthOfField);
        effects.adjust(1);
    });
    let photo = race.photo().expect("open");
    let plan = Plan::new(photo, LIVE, false, drawn(&race)).expect("a depth of field");
    assert_eq!(plan.frames(), 7);
    assert!(plan.has_lens());
    let shifts: Vec<LensShift> = (0..7)
        .map(|i| plan.frame(i).lens.expect("a sample"))
        .collect();
    assert_eq!((shifts[0].dx, shifts[0].dy), (0.0, 0.0));
    let radius = shifts[1].dx.hypot(shifts[1].dy);
    assert!(radius > 0.0);
    for shift in &shifts[1..] {
        assert!((shift.dx.hypot(shift.dy) - radius).abs() < 1e-4);
    }
    let mean = shifts
        .iter()
        .fold((0.0, 0.0), |m, s| (m.0 + s.dx, m.1 + s.dy));
    assert!(mean.0.abs() < 1e-3 && mean.1.abs() < 1e-3, "{mean:?}");
    assert!(
        shifts.iter().all(|s| s.focus == shifts[0].focus),
        "one focus plane"
    );
    for i in 0..7 {
        assert_eq!(plan.frame(i).stand, LIVE, "the same tick drawn again");
    }
}

/// The focus plane stays where it was and a nearer point moves: the lens, not a pan.
#[test]
fn a_lens_sample_keeps_the_focus_plane_sharp() {
    let view = Mat4::IDENTITY;
    let shift = LensShift {
        dx: 1.5,
        dy: -0.5,
        focus: 40.0,
    };
    let moved = shift.apply(view);
    let at_focus = moved.transform_point3(Vec3::new(0.0, 0.0, -40.0));
    assert!(
        at_focus.x.abs() < 1e-4 && at_focus.y.abs() < 1e-4,
        "{at_focus:?}"
    );
    let near = moved.transform_point3(Vec3::new(0.0, 0.0, -10.0));
    assert!(near.x.abs() > 0.1 || near.y.abs() > 0.1, "{near:?}");
    let far = moved.transform_point3(Vec3::new(0.0, 0.0, -200.0));
    assert!(
        far.x * near.x < 0.0 || far.y * near.y < 0.0,
        "near and far smear opposite ways"
    );
}

/// Where the camera is, in world space.
fn eye(race: &Race) -> Vec3 {
    race.view.view(&race.core).inverse().w_axis.truncate()
}

fn the_eye_and_the_craft_through(kind: i32) -> Vec<(Vec3, Vec3, Vec3)> {
    let (mut race, mut keeper, _) = driven();
    open(&mut race);
    blur(&mut race, kind, 100);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("running");
    let plan = Plan::new(
        race.photo().expect("open"),
        LIVE,
        rewind.resimulates(),
        drawn(&race),
    )
    .expect("blur");
    let mut shot = Shot::start(
        plan,
        Some(Mover {
            rewind: &mut rewind,
            keeper: &mut keeper,
        }),
        &mut race,
    );
    let mut seen = Vec::new();
    while !shot.done() {
        let alpha = shot.prepare(
            Some(Mover {
                rewind: &mut rewind,
                keeper: &mut keeper,
            }),
            &mut race,
        );
        race.set_draw_alpha(alpha);
        let slot = race.core.player_slot();
        let craft = race
            .view
            .ship_model_matrix_of(&race.core, slot)
            .w_axis
            .truncate();
        seen.push((
            eye(&race),
            craft,
            race.view.view(&race.core).transform_point3(craft),
        ));
        shot.advance();
    }
    shot.finish(
        Some(Mover {
            rewind: &mut rewind,
            keeper: &mut keeper,
        }),
        &mut race,
    );
    assert_eq!(
        race.core.sim.world.tick, LIVE,
        "the race is back at the shot's tick"
    );
    seen
}

/// Fails if a ship blur's camera rides the craft (nothing would smear), or if a track blur's
/// camera holds still (the scenery would stay sharp and the craft would smear).
#[test]
fn a_ship_blur_holds_the_camera_and_a_track_blur_follows_the_craft() {
    let ship = the_eye_and_the_craft_through(2);
    let track = the_eye_and_the_craft_through(1);
    type Seen = (Vec3, Vec3, Vec3);
    let spread = |points: &[Seen], pick: fn(&Seen) -> Vec3| {
        let first = pick(&points[0]);
        points
            .iter()
            .map(|p| pick(p).distance(first))
            .fold(0.0, f32::max)
    };
    let eyes = |p: &Seen| p.0;
    let crafts = |p: &Seen| p.1;
    let in_view = |p: &Seen| p.2;
    assert!(
        spread(&ship, eyes) < 1e-3,
        "the held camera moved {}",
        spread(&ship, eyes)
    );
    assert!(
        spread(&ship, crafts) > 0.05,
        "the craft did not move in the held camera's view: {}",
        spread(&ship, crafts)
    );
    assert!(
        spread(&track, eyes) > 0.05,
        "the following camera stood still: {}",
        spread(&track, eyes)
    );
    // The craft stays where it was in the picture of the camera that rides it, and slides
    // across the held one.
    assert!(
        spread(&track, in_view) < 0.05,
        "the craft slid in a track blur's picture: {}",
        spread(&track, in_view)
    );
    assert!(
        spread(&ship, in_view) > 0.05,
        "the craft stood still in a ship blur's picture: {}",
        spread(&ship, in_view)
    );
}

#[test]
fn the_blur_and_rewind_rows_are_offered_only_where_the_title_and_the_race_have_them() {
    use crate::photo::effects::Effects;
    let bare = Effects::new();
    assert!(!bare.rows().contains(&Row::MotionBlur));
    assert!(!bare.rows().contains(&Row::Rewind));
    let mut full = Effects::new().offering(true, true);
    assert!(full.rows().contains(&Row::MotionBlur));
    assert!(full.rows().contains(&Row::Rewind));
    assert!(
        !full.rows().contains(&Row::Shutter),
        "the shutter is shown with a blur chosen"
    );
    full.select(Row::MotionBlur);
    full.adjust(1);
    assert_eq!(full.blur(), Some(Blur::Track));
    assert!(full.rows().contains(&Row::Shutter));
    full.adjust(1);
    assert_eq!(full.blur(), Some(Blur::Ship));
    full.adjust(5);
    assert_eq!(full.blur(), Some(Blur::Ship), "it stops at the last choice");
    full.adjust(-9);
    assert_eq!(full.blur(), None);
    assert!(!full.rows().contains(&Row::Shutter));
}

#[test]
fn the_play_row_follows_the_rewind_row_and_a_push_right_turns_it_on() {
    use crate::photo::effects::Effects;
    assert!(!Effects::new().rows().contains(&Row::Play));
    let mut effects = Effects::new().offering(false, true);
    let rows = effects.rows();
    assert_eq!(&rows[rows.len() - 2..], [Row::Rewind, Row::Play]);
    effects.select(Row::Play);
    assert!(!effects.playing(), "it opens off");
    effects.adjust(1);
    assert!(effects.playing());
    assert_eq!(effects.value(Row::Play), 1);
    effects.adjust(-1);
    assert!(!effects.playing());
}

#[test]
fn the_rewind_row_goes_back_to_the_start_and_forward_to_the_live_tick() {
    use crate::photo::effects::Effects;
    let mut effects = Effects::new().offering(false, true);
    effects.set_live(100);
    assert_eq!(effects.target_tick(), 100, "it opens on the live tick");
    effects.select(Row::Rewind);
    effects.adjust(-1);
    assert_eq!(
        effects.target_tick(),
        70,
        "left is back, half a second a push"
    );
    effects.adjust(-1);
    effects.adjust(-1);
    effects.adjust(-1);
    assert_eq!(
        effects.target_tick(),
        0,
        "it stops at the start of the race"
    );
    effects.adjust(1);
    assert_eq!(effects.target_tick(), 30);
    effects.adjust(50);
    assert_eq!(effects.target_tick(), 100, "and at the live tick");
    effects.set_target_tick(45);
    assert_eq!(effects.target_tick(), 45);
    effects.set_target_tick(900);
    assert_eq!(effects.target_tick(), 100);
}

/// What a player sees the moment the race resumes: the chase camera is where it was at the live
/// tick, not where the rewind last left it. Fails if `Rewind::end` restores the simulation and
/// leaves the view where the last seek put it.
#[test]
fn leaving_a_rewind_leaves_the_camera_where_the_live_race_had_it() {
    let (mut control, _, _) = driven();
    let (mut visited, mut keeper, _) = driven();
    // Nothing imposed over the chase camera: the picture the race itself draws.
    let live = visited.view.camera_position(&visited.core);
    assert_eq!(live, control.view.camera_position(&control.core));
    let mut rewind = Rewind::begin(&mut keeper, &mut visited).expect("running");
    rewind.seek(&mut keeper, &mut visited, 5);
    assert!(
        visited.view.camera_position(&visited.core).distance(live) > 5.0,
        "the camera is back at the start of the race"
    );
    rewind.end(&mut keeper, &mut visited);
    visited.tick(&inputs(LIVE));
    control.tick(&inputs(LIVE));
    let apart = visited
        .view
        .camera_position(&visited.core)
        .distance(control.view.camera_position(&control.core));
    assert!(apart < 0.5, "the camera is {apart} units from where it was");
}

/// The close lens (field 65) with depth of field on at its opening aperture and focus, its plan,
/// and where a view-space point lands on a 1920x1080 picture through `view`.
fn a_depth_of_field_plan_on_the_close_lens() -> (Plan, impl Fn(Mat4, Vec3) -> (f32, f32)) {
    let (mut race, _, _) = driven();
    open(&mut race);
    race.photo_cycle_lens();
    race.photo_cycle_lens();
    race.photo_effects(|effects| {
        effects.select(Row::DepthOfField);
        effects.adjust(1);
    });
    let photo = race.photo().expect("open");
    assert_eq!(photo.lens(), crate::photo::Lens::Close);
    assert_eq!(photo.fov(), 65.0);
    let plan = Plan::new(photo, LIVE, false, drawn(&race)).expect("a depth of field");
    let projection =
        oag_core::math::camera::perspective(65f32.to_radians(), 16.0 / 9.0, 1.0, 4000.0);
    let pixel = move |view: Mat4, point: Vec3| {
        let ndc = (projection * view).project_point3(point);
        (ndc.x * 960.0, ndc.y * 540.0)
    };
    (plan, pixel)
}

/// The focus plane is a plane: a point at the focus distance stays where it was across the whole
/// frame, not only on the axis. Fails while a lens sample turns the camera to aim at the focus
/// point (a toe-in), which holds a sphere through the eye and not the plane.
#[test]
fn a_lens_sample_keeps_the_focus_plane_sharp_at_the_edge_of_the_frame() {
    let (plan, pixel) = a_depth_of_field_plan_on_the_close_lens();
    let shift = plan.frame(1).lens.expect("the first sample of the ring");
    let half_width = (65f32.to_radians() * 0.5).tan() * 16.0 / 9.0;
    // On the focus plane, at the right edge of the picture and mid-height.
    let edge = Vec3::new(shift.focus * half_width * 0.999, 0.0, -shift.focus);
    let (before, after) = (
        pixel(Mat4::IDENTITY, edge),
        pixel(shift.apply(Mat4::IDENTITY), edge),
    );
    let moved = (after.0 - before.0).hypot(after.1 - before.1);
    println!(
        "lens sample ({}, {}) focus {}: the edge of the focus plane moved {moved} px of 1920x1080",
        shift.dx, shift.dy, shift.focus
    );
    assert!(
        moved < 0.5,
        "a point on the focus plane at the frame's edge moved {moved} px"
    );
    // The ring is sized to the sharp band and is small at the opening values, so the plane is
    // checked again under a 0.07-unit sample, half the preview's widest blur at the opening
    // aperture: the frustum, not the ring's size, is what holds it.
    let wide = LensShift {
        dx: 0.07,
        dy: 0.0,
        focus: shift.focus,
    };
    for corner in [(1.0, 0.0), (1.0, 1.0), (-1.0, -1.0), (0.0, 1.0)] {
        let point = Vec3::new(
            shift.focus * half_width * 0.999 * corner.0,
            shift.focus * (65f32.to_radians() * 0.5).tan() * 0.999 * corner.1,
            -shift.focus,
        );
        let (before, after) = (
            pixel(Mat4::IDENTITY, point),
            pixel(wide.apply(Mat4::IDENTITY), point),
        );
        let moved = (after.0 - before.0).hypot(after.1 - before.1);
        assert!(
            moved < 0.01,
            "a wide lens sample moved the focus plane at {corner:?} by {moved} px"
        );
    }
    let far = Vec3::new(0.0, 0.0, -1.0e5);
    let (before, after) = (
        pixel(Mat4::IDENTITY, far),
        pixel(wide.apply(Mat4::IDENTITY), far),
    );
    assert!(
        (after.0 - before.0).abs() > 5.0,
        "a lens sample moves the far field: {} px",
        after.0 - before.0
    );
}

/// The picture controls' pass is built by the first frame that applies a control and freed by
/// the first frame drawn after the mode closed. Fails while nothing sets the pass back to
/// `None`, which keeps three pipelines and a target of the render size for the life of the scene.
#[test]
fn the_picture_controls_pass_is_freed_when_photo_mode_ends() {
    use super::scene_build::{bare_scene_of, livery, test_gpu};
    use super::split_blur::{AREA, target};
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let (mut race, _, _) = driven();
    let liveries: Vec<_> = (0..race.core.sim.ship_count()).map(|_| livery()).collect();
    let scene = bare_scene_of(&device, &queue, &liveries);
    let frame = |race: &Race| {
        let mut encoder = device.create_command_encoder(&Default::default());
        scene.render(
            Encoding {
                gpu: Gpu {
                    device: &device,
                    queue: &queue,
                    view: &target(&device).create_view(&Default::default()),
                },
                encoder: &mut encoder,
            },
            race,
            AREA,
            ViewSettings {
                fov: oag_display::display::Fov::AUTHORED,
                cull: true,
                pvs_cull: true,
                anim_seconds: None,
                shadows: oag_display::display::Shadows::Off,
                camera_jitter: None,
                zone_spectrum: &[],
                portal: None,
            },
            WindowEffects {
                motion_blur: oag_display::display::MotionBlur::Off,
                ..Default::default()
            },
        );
        queue.submit(Some(encoder.finish()));
    };

    frame(&race);
    assert!(
        !scene.photo_fx_built(),
        "a race that never opened the mode builds nothing"
    );
    open(&mut race);
    race.photo_effects(|effects| {
        effects.select(Row::DepthOfField);
        effects.adjust(1);
    });
    frame(&race);
    assert!(
        scene.photo_fx_built(),
        "a depth of field frame builds the pass"
    );
    frame(&race);
    assert!(
        scene.photo_fx_built(),
        "the pass is kept while the mode is open"
    );
    race.photo_end();
    frame(&race);
    assert!(!scene.photo_fx_built(), "the pass outlived the mode");
}

/// An accumulated depth of field frame is drawn with the preview's own pass, at the full
/// aperture. Fails if a frame under a lens sample asks the pass for less blur than the preview
/// does: the ring is too small to stand for the rest.
#[test]
fn a_lens_sample_frame_asks_the_pass_for_the_previews_blur() {
    let (mut race, _, _) = driven();
    open(&mut race);
    race.photo_effects(|effects| {
        effects.select(Row::DepthOfField);
        effects.adjust(1);
    });
    let preview = race.photo_fx(1.0, 4000.0).expect("a depth of field");
    let plan = Plan::new(race.photo().expect("open"), LIVE, false, drawn(&race))
        .expect("a depth of field");
    race.photo_set_shift(plan.frame(1).lens);
    assert!(race.photo().expect("open").shift().is_some());
    assert_eq!(race.photo_fx(1.0, 4000.0), Some(preview));
}

/// What the single-frame pass shows sharp, the accumulated shot keeps sharp: HD's curve is sharp
/// from `d - c` to `d + 2c`, and the preview draws that band untouched. Fails while the lens
/// samples are a thin lens focused at `d` alone, which smears both ends of the band.
#[test]
fn the_accumulated_shot_keeps_the_band_the_preview_shows_sharp() {
    let (plan, pixel) = a_depth_of_field_plan_on_the_close_lens();
    let edges = oag_post::photo_fx::Edges::new(0.2);
    let shift = plan.frame(1).lens.expect("the first sample of the ring");
    assert_eq!(shift.focus, edges.distance);
    let moved = [edges.near_focus, edges.far_focus].map(|distance| {
        let point = Vec3::new(0.0, 0.0, -distance);
        let (before, after) = (
            pixel(Mat4::IDENTITY, point),
            pixel(shift.apply(Mat4::IDENTITY), point),
        );
        (after.0 - before.0).hypot(after.1 - before.1)
    });
    println!(
        "a ring sample moves the near focus ({} units) {} px and the far focus ({} units) {} px of 1920x1080",
        edges.near_focus, moved[0], edges.far_focus, moved[1]
    );
    assert!(
        moved[0] < 0.5 && moved[1] < 0.5,
        "the ends of the sharp band moved {moved:?} px in a lens sample"
    );
}

/// A motion blur that cannot be drawn is not on offer: with no recording there is nothing to
/// play between keyframes, so the panel has no MOTION BLUR or shutter row, choosing one does
/// nothing, and the shot is the one frame. Fails while the MOTION BLUR row is offered on the
/// title's say alone.
#[test]
fn a_race_with_no_recording_is_not_offered_a_motion_blur() {
    let mut race = Box::new(Race::start(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    let mut keeper = Keeper::new(
        fixture(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
        &race,
    );
    for tick in 0..LIVE {
        race.tick(&inputs(tick));
        keeper.keep(&race);
    }
    open(&mut race);
    let rewind = Rewind::begin(&mut keeper, &mut race).expect("running");
    assert!(!rewind.resimulates(), "nothing was recorded");
    blur(&mut race, 1, 100);
    let photo = race.photo().expect("open");
    assert!(
        !photo.effects().rows().contains(&Row::MotionBlur),
        "the panel offers a MOTION BLUR row that the shot ignores"
    );
    assert!(!photo.effects().rows().contains(&Row::Shutter));
    assert_eq!(photo.effects().blur(), None, "a blur that cannot be drawn");
    assert!(
        Plan::new(photo, LIVE, rewind.resimulates(), drawn(&race)).is_none(),
        "the shot is the one frame on screen"
    );
    // A race that cannot be rewound (a finished one on its end screens) has no ticks to play
    // either, recording or not.
    let mut fixed = crate::photo::effects::Effects::new().offering(true, false);
    assert!(!fixed.rows().contains(&Row::MotionBlur));
    fixed.set_recording(true);
    assert!(!fixed.rows().contains(&Row::MotionBlur));
    // The same race with a recording is offered it.
    let (mut recorded, _, _) = driven();
    open(&mut recorded);
    assert!(
        recorded
            .photo()
            .expect("open")
            .effects()
            .rows()
            .contains(&Row::MotionBlur)
    );
}

/// The lens ring is worked out in the field the frame is drawn with, not the lens's own: a ring
/// sample moves a point at infinity by the same share of the picture's height whether the craft
/// is at rest (drawn at the lens's 65 degrees) or at speed (drawn wider, `camera.rs`'s speed
/// widen). Fails while the ring is sized from `Photo::fov`: at speed it is then too narrow by the
/// ratio of the two fields' tangents.
#[test]
fn the_lens_rings_reach_is_the_same_share_of_the_picture_in_the_field_it_is_drawn_with() {
    let (mut race, _, _) = driven();
    open(&mut race);
    race.photo_cycle_lens();
    race.photo_cycle_lens();
    race.photo_effects(|effects| {
        effects.select(Row::DepthOfField);
        effects.adjust(1);
    });
    let slot = race.core.player_slot();
    let share = |race: &mut Race, speed: f32| {
        // A craft at speed: the draw adds 0.075 degrees of field per unit a second of it.
        let body = &mut race.core.sim.world.ships[slot].physics.body;
        body.linear_velocity = body.forward() * speed;
        race.photo_repose();
        assert_eq!(race.photo().expect("open").fov(), 65.0);
        let drawn = drawn(race);
        let plan = race
            .photo_plan(LIVE, false, 16.0 / 9.0, oag_display::display::Fov::AUTHORED)
            .expect("a depth of field");
        let shift = plan.frame(1).lens.expect("the first sample of the ring");
        let far = shift
            .apply(Mat4::IDENTITY)
            .transform_point3(Vec3::new(0.0, 0.0, -1.0e6));
        let height = 2.0 * (drawn.to_radians() * 0.5).tan();
        ((far.x / -far.z).hypot(far.y / -far.z) / height, drawn)
    };
    let (at_rest, rest_fov) = share(&mut race, 0.0);
    let (at_speed, speed_fov) = share(&mut race, 150.0);
    println!(
        "drawn at {rest_fov} and {speed_fov}: a ring sample moves infinity {at_rest} and {at_speed} of the height"
    );
    assert!(speed_fov > rest_fov + 5.0, "the speed widened the field");
    assert!(
        (at_speed / at_rest - 1.0).abs() < 0.01,
        "the ring is {} of the share it has at rest",
        at_speed / at_rest
    );
}

/// Fails if a rewind into the grid draws the flaps of the live tick it left, or if leaving the
/// rewind carries the grid's flaps back into the live race.
#[test]
fn a_rewind_draws_the_flaps_of_the_tick_it_shows_and_puts_the_live_ones_back() {
    let (mut race, mut keeper, _) = driven();
    let step = race.view.flap_graphics.down_speed * race.core.sim.dt;
    let level = |tick: u64| -> f32 {
        if tick < oag_race::COUNTDOWN_TICKS {
            100.0
        } else {
            (100.0 - step * (tick - (oag_race::COUNTDOWN_TICKS - 1)) as f32).max(0.0)
        }
    };
    let live = race.view.flaps[0];
    assert!(
        (live[0] - level(LIVE)).abs() < 1e-3,
        "the live race is in the fold"
    );
    open(&mut race);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("a race that is running");
    for target in [0, 120, 271, 299, 150] {
        rewind.seek(&mut keeper, &mut race, target);
        let drawn = race.view.flaps[0];
        assert!(
            (drawn[0] - level(target)).abs() < 1e-3,
            "tick {target}: draws {drawn:?}, not {}",
            level(target)
        );
    }
    rewind.end(&mut keeper, &mut race);
    assert_eq!(race.view.flaps[0], live, "the live flaps were not put back");
}

/// Fails if the ticks a blurred shot replays leave the HUD's own state where they ran it to: a
/// message live at the shot's tick, a pickup banner, a shield flash or a gap popup would have
/// expired or come up again by the time the HUD is drawn over the shot.
#[test]
fn a_blurred_shot_leaves_the_huds_state_as_it_stood_at_the_shot() {
    let (mut race, mut keeper, _) = driven();
    open(&mut race);
    blur(&mut race, 1, 100);
    let slot = race.core.player_slot();
    race.view.huds[slot].messages.push("MESSAGE_LIVE", true);
    let before = format!("{:?}", race.view.huds);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("running");
    let plan = Plan::new(
        race.photo().expect("open"),
        LIVE,
        rewind.resimulates(),
        drawn(&race),
    )
    .expect("blur");
    let mut shot = Shot::start(
        plan,
        Some(Mover {
            rewind: &mut rewind,
            keeper: &mut keeper,
        }),
        &mut race,
    );
    while !shot.done() {
        shot.prepare(
            Some(Mover {
                rewind: &mut rewind,
                keeper: &mut keeper,
            }),
            &mut race,
        );
        shot.advance();
    }
    assert_ne!(
        format!("{:?}", race.view.huds),
        before,
        "the replayed ticks moved the HUD's state, which is what the shot must undo"
    );
    shot.finish(
        Some(Mover {
            rewind: &mut rewind,
            keeper: &mut keeper,
        }),
        &mut race,
    );
    assert_eq!(format!("{:?}", race.view.huds), before);
}

/// Runs one blurred shot over the race at `LIVE` the way the session does, start to finish.
fn take_blurred_shot(race: &mut Race, keeper: &mut Keeper, rewind: &mut Rewind) {
    let plan = Plan::new(
        race.photo().expect("open"),
        LIVE,
        rewind.resimulates(),
        drawn(race),
    )
    .expect("blur");
    let mut shot = Shot::start(plan, Some(Mover { rewind, keeper }), race);
    while !shot.done() {
        shot.prepare(Some(Mover { rewind, keeper }), race);
        shot.advance();
    }
    shot.finish(Some(Mover { rewind, keeper }), race);
}

/// Fails if the ticks a blurred shot replays leave the particle stage and its generator where
/// they ran them to: two identical shots at one tick are then different pictures (sparks that
/// were alive at the tick are aged out, or new ones are in), and so is the race the player
/// returns to.
#[test]
fn a_blurred_shot_leaves_the_particles_as_they_stood_at_the_shot() {
    let (mut race, mut keeper, _) = driven();
    open(&mut race);
    blur(&mut race, 1, 100);
    let blob = super::respawn::one_emitter_pob("WO_SHIP_COLL_SPARK_NODAMAGE", 0);
    let effect = std::sync::Arc::new(
        oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses"),
    );
    let at = race.core.sim.world.ships[race.core.player_slot()]
        .physics
        .body
        .position;
    race.view.stage.play(&effect, at, 1.0).expect("a slot");
    let state = |race: &Race| format!("{:?} {:?}", race.view.stage, race.view.stage_rng);
    let before = state(&race);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("running");

    take_blurred_shot(&mut race, &mut keeper, &mut rewind);
    let first = state(&race);
    take_blurred_shot(&mut race, &mut keeper, &mut rewind);
    assert_eq!(
        first, before,
        "the shot left the particles aged by its ticks"
    );
    assert_eq!(
        state(&race),
        first,
        "a second identical shot found other particles"
    );
}

/// Every field of the view, as the pretty `Debug` text names it.
fn view_fields(race: &Race) -> Vec<(String, String)> {
    let mut fields = fields_of(&format!("{:#?}", race.view));
    let rig = fields.iter().position(|(name, _)| name == "rig");
    let rig = rig.expect("the follow camera is a field of the view");
    let inner = fields_of(&format!("{:#?}", race.view.rig))
        .into_iter()
        .map(|(name, body)| (format!("rig.{name}"), body));
    fields.splice(rig..=rig, inner);
    fields
}

/// The top-level fields of a `{:#?}` struct, each with its whole body.
fn fields_of(text: &str) -> Vec<(String, String)> {
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in text.lines().skip(1) {
        let name = line
            .strip_prefix("    ")
            .filter(|rest| !rest.starts_with(' '))
            .and_then(|rest| rest.split_once(": "))
            .map(|(name, _)| name.to_string());
        match (name, fields.last_mut()) {
            (Some(name), _) => fields.push((name, line.to_string())),
            (None, Some((_, body))) => {
                body.push('\n');
                body.push_str(line);
            }
            (None, None) => {}
        }
    }
    fields
}

/// The fields a blurred shot may leave other than it found them: the camera side, which the shot
/// repositions on the race it ends at (`Race::photo_repose`), and the reticle that follows it.
/// Every other field of the view is a particle, effect or configuration, and holds.
const MOVED_BY_THE_SHOT: [&str; 4] = ["rig.chase", "poses", "destroy_camera", "sight"];

/// Fails if a blurred shot leaves any field of the view but the camera's other than it found it,
/// with a handle into the stage held in `projectile_flare` as the case that crosses the ticks the
/// shot replays: they detach it, and the restored stage holds it again. A field the memory does
/// not restore shows up here by name. A new field of the view does not compile until
/// `photo::effects_memory` sorts it as restored or live; this test then holds it to that.
#[test]
fn a_blurred_shot_leaves_every_view_field_but_the_cameras_as_it_found_it() {
    let (mut race, mut keeper, _) = driven();
    open(&mut race);
    blur(&mut race, 1, 100);
    let blob = super::respawn::one_emitter_pob("WO_SHIP_COLL_SPARK_NODAMAGE", 0);
    let effect = std::sync::Arc::new(
        oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses"),
    );
    let at = race.core.sim.world.ships[race.core.player_slot()]
        .physics
        .body
        .position;
    let flare = race
        .view
        .stage
        .play_riding(&effect, at, 1.0)
        .expect("a slot");
    race.view.projectile_flare[0] = Some(flare);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("running");
    let before = view_fields(&race);
    take_blurred_shot(&mut race, &mut keeper, &mut rewind);
    let after = view_fields(&race);
    assert_eq!(before.len(), after.len());
    let moved: Vec<&str> = before
        .iter()
        .zip(&after)
        .filter(|((_, a), (_, b))| a != b)
        .map(|((name, _), _)| name.as_str())
        .filter(|name| !MOVED_BY_THE_SHOT.contains(name))
        .collect();
    assert!(
        moved.is_empty(),
        "the shot left these fields changed: {moved:?}"
    );
}

/// A warning that is lit is gone on a tick at the race's start, which has no history to have
/// raised it, and is the live race's again once the rewind is left.
#[test]
fn a_rewind_to_the_start_shows_no_warning_from_the_live_race() {
    let (mut race, mut keeper, _) = driven();
    crate::tests::wrong_way::light_the_warning(&mut race);
    open(&mut race);
    let mut rewind = Rewind::begin(&mut keeper, &mut race).expect("a race that is running");
    for target in [10, 0] {
        rewind.seek(&mut keeper, &mut race, target);
        assert!(!race.wrong_way_lit(0), "lit at tick {target}");
    }
    rewind.end(&mut keeper, &mut race);
    assert!(race.wrong_way_lit(0), "the live warning was not put back");
}
