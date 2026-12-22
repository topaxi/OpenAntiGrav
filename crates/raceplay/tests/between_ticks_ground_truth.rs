//! Drawing between ticks on a real circuit, the way the window does it: a frame
//! clock fed a fixed 240 Hz or 144 Hz period, [`between_ticks::frame_alpha`] for
//! the alpha, and the player's craft and the chase camera read through the
//! accessors the scene draws with. Disc-backed, so the motion is the real
//! physics on Pulse's own circuit rather than a fixture's straight line.

use oag_core::math::{Mat3, Mat4, Vec3};
use oag_core::{TickClock, TickRate};
use oag_display::display::{CameraView, Fov};
use oag_gameplay::PlayerInputs;
use oag_gameplay::input::Button;
use oag_raceplay::photo::Pad;
use oag_raceplay::{self as race, between_ticks};

/// What one run of frames measured.
struct Run {
    frames: usize,
    /// Frames whose drawn craft did not move from the frame before.
    still_frames: usize,
    /// The shortest and longest per-frame step, along the craft's travel.
    shortest: f32,
    longest: f32,
    /// Frames whose drawn eye did not move.
    still_eye_frames: usize,
}

/// One second of frames at `hz`, with the alpha `alpha` picks per frame:
/// [`between_ticks::frame_alpha`] for the window as it now is, `1.0` for the
/// window as it was.
fn run(hz: u64, alpha: impl Fn(&TickClock) -> f32) -> Option<Run> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut held = race::HeldButtons::new(Button::Cross.bit());
    // Past the countdown and two seconds up to speed.
    for _ in 0..oag_race::COUNTDOWN_TICKS + 120 {
        race.tick(&PlayerInputs::single(held.snapshot()));
    }

    check_photo_mode_opens_on_the_frame_on_screen(&mut race, "Pulse");

    let mut clock = TickClock::new(TickRate::from_hz(60));
    let period = 1_000_000_000 / hz;
    let frames = usize::try_from(hz).expect("a frame rate");
    let mut previous: Option<(oag_core::math::Vec3, oag_core::math::Vec3)> = None;
    let mut measured = Run {
        frames,
        still_frames: 0,
        shortest: f32::INFINITY,
        longest: 0.0,
        still_eye_frames: 0,
    };
    for frame in 0..frames {
        // The window's frame: the ticks the clock owes, then the draw.
        for _ in 0..clock.advance(period) {
            race.tick(&PlayerInputs::single(held.snapshot()));
        }
        race.set_draw_alpha(alpha(&clock));
        let drawn = race
            .view_state()
            .ship_model_matrix_of(&race.core, 0)
            .w_axis
            .truncate();
        let eye = race.view_state().camera_position(&race.core);
        race.set_draw_alpha(1.0);
        // At alpha 1 the accessor is the tick itself, bit for bit.
        let body = race.core.sim.world.ships[0].physics.body;
        assert_eq!(
            race.view_state()
                .ship_model_matrix_of(&race.core, 0)
                .w_axis
                .truncate(),
            body.position,
            "frame {frame}: alpha 1 drew something other than the tick"
        );
        if let Some((last, last_eye)) = previous {
            let along = (drawn - last).dot(body.linear_velocity.normalize());
            assert!(
                along >= 0.0,
                "frame {frame}: the drawn craft went backwards by {along}"
            );
            if along <= 1e-4 {
                measured.still_frames += 1;
            } else {
                measured.shortest = measured.shortest.min(along);
            }
            measured.longest = measured.longest.max(along);
            if eye.distance(last_eye) <= 1e-4 {
                measured.still_eye_frames += 1;
            }
        }
        previous = Some((drawn, eye));
    }
    Some(measured)
}

fn report(label: &str, run: &Run) {
    println!(
        "{label}: {} frames, craft still on {}, eye still on {}, per-frame step {:.3}..{:.3} units",
        run.frames, run.still_frames, run.still_eye_frames, run.shortest, run.longest
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn above_60_hz_the_craft_and_camera_move_on_every_frame() {
    for hz in [240u64, 144] {
        let Some(before) = run(hz, |_| 1.0) else {
            return;
        };
        let after = run(hz, |clock| between_ticks::frame_alpha(clock, true))
            .expect("the image was there a moment ago");
        report(
            &format!("{hz} Hz, every frame at the tick (before)"),
            &before,
        );
        report(&format!("{hz} Hz, between ticks (after)"), &after);
        assert!(
            before.still_frames > 0,
            "{hz} Hz: the old window never repeated a frame, so this measures nothing"
        );
        assert_eq!(
            after.still_frames, 0,
            "{hz} Hz: the drawn craft held still on some frames"
        );
        assert_eq!(
            after.still_eye_frames, 0,
            "{hz} Hz: the drawn camera held still on some frames"
        );
    }
}

/// The picture the entry is measured on: the capture size the doc's frames are.
const FRAME: (f32, f32) = (1440.0, 816.0);

/// Where `view` through a lens of `fov` radians puts the world point `at`, in pixels of [`FRAME`].
fn on_frame(view: Mat4, fov: f32, at: Vec3) -> (f32, f32) {
    let seen = view.transform_point3(at);
    let half = (fov * 0.5).tan() * -seen.z;
    let aspect = FRAME.0 / FRAME.1;
    (
        (seen.x / (half * aspect) + 1.0) * 0.5 * FRAME.0,
        (1.0 - seen.y / half) * 0.5 * FRAME.1,
    )
}

/// The farthest, in pixels, that a world point at the centre, an edge or a corner of the frame
/// `from` draws lands from there in the frame `to` draws.
fn furthest_moved(from: (Mat4, f32), to: (Mat4, f32)) -> f32 {
    let aspect = FRAME.0 / FRAME.1;
    let half = (from.1 * 0.5).tan();
    let back = from.0.inverse();
    let mut furthest = 0.0f32;
    for depth in [4.0f32, 40.0, 400.0] {
        for nx in [-1.0f32, 0.0, 1.0] {
            for ny in [-1.0f32, 0.0, 1.0] {
                let seen = Vec3::new(nx * half * aspect * depth, ny * half * depth, -depth);
                let at = back.transform_point3(seen);
                let (a, b) = (on_frame(from.0, from.1, at), on_frame(to.0, to.1, at));
                furthest = furthest.max((a.0 - b.0).hypot(a.1 - b.1));
            }
        }
    }
    furthest
}

/// Opening photo mode shows the frame that was on screen: on each camera view, the same points
/// land on the same pixels. A movement of a hair moves the picture a hair (a view that is not a
/// rotation keeps its lens), a drag still looks where the centre of that frame did, and RESET puts
/// the frame back. The race is left as it was found.
fn check_photo_mode_opens_on_the_frame_on_screen(race: &mut race::Race, title: &str) {
    let shown = |race: &race::Race| {
        let view = race.view_state();
        (
            view.view(&race.core),
            view.vertical_fov(&race.core, FRAME.0 / FRAME.1, Fov::AUTHORED),
        )
    };
    let was = race.camera_view();
    for camera in CameraView::ALL {
        race.set_camera_view(camera);
        let before = shown(race);
        assert!(race.photo_begin(false, false, None));
        let opened = shown(race);
        let centre = before
            .0
            .inverse()
            .transform_point3(Vec3::new(0.0, 0.0, -40.0));
        // A hundredth of a grid unit is a 5e-5 rad turn, a fraction of a pixel, so whatever
        // moves more than that is the lens changing.
        race.photo_step(Pad {
            drag: (0.01, 0.0),
            ..Pad::default()
        });
        let nudged = furthest_moved(opened, shown(race));
        println!(
            "{title} {}: the first movement jumps {nudged:.3} px",
            camera.name()
        );
        assert!(
            nudged < 0.5,
            "{title} {}: the first movement jumped the picture {nudged} px",
            camera.name()
        );
        race.photo_step(Pad {
            drag: (1.0, 0.0),
            ..Pad::default()
        });
        let turned_once = shown(race);
        race.photo_step(Pad {
            reset: true,
            ..Pad::default()
        });
        let reset = shown(race);
        race.photo_end();
        let turned = {
            let (before, after) = (tilt_of(before.0), tilt_of(opened.0));
            (after.0 - before.0, after.1 - before.1)
        };
        let moved = furthest_moved(before, opened);
        println!(
            "{title} {}: entry turns roll {:+.3} and pitch {:+.3} degrees, moves {moved:.3} px",
            camera.name(),
            turned.0,
            turned.1
        );
        assert!(
            moved < 0.5,
            "{title} {}: opening photo mode moved the picture {moved} px",
            camera.name()
        );
        // The lens is the one the pause left: the map from a rigid camera that the view's
        // rows carry is the same before and after, and the identity where the view is a
        // rotation.
        assert!(
            lens_of(turned_once.0).abs_diff_eq(lens_of(before.0), 1e-3),
            "{title} {}: a drag changed the lens from {} to {}",
            camera.name(),
            lens_of(before.0),
            lens_of(turned_once.0)
        );
        // One unit of drag turns the camera 0.005 rad, a few pixels.
        let (a, b) = (
            on_frame(before.0, before.1, centre),
            on_frame(turned_once.0, turned_once.1, centre),
        );
        let slid = (a.0 - b.0).hypot(a.1 - b.1);
        assert!(
            slid < 8.0,
            "{title} {}: the first drag moved the centre of the picture {slid} px",
            camera.name()
        );
        assert!(
            furthest_moved(before, reset) < 0.5,
            "{title} {}: RESET did not put the entry frame back",
            camera.name()
        );
    }
    race.set_camera_view(was);
}

/// What is left of a view's linear part once its rotation is taken out: the lens. Rows are
/// orthogonalised from the back axis up, as `between_ticks::split_view` does.
fn lens_of(view: Mat4) -> Mat3 {
    let linear = Mat3::from_mat4(view);
    let rows = linear.transpose();
    let back = rows.z_axis.normalize();
    let up = (rows.y_axis - back * rows.y_axis.dot(back)).normalize();
    let rotation = Mat3::from_cols(up.cross(back), up, back).transpose();
    linear * rotation.transpose()
}

/// Where world up lands in a view: its screen angle (roll) and how far it
/// leans toward the eye (pitch), degrees.
fn tilt_of(view: oag_core::math::Mat4) -> (f32, f32) {
    let up = view.transform_vector3(oag_core::math::Vec3::Y);
    (
        up.x.atan2(up.y).to_degrees(),
        up.z.atan2(up.x.hypot(up.y)).to_degrees(),
    )
}

/// Pure's chase view is sheared, not a rotation, so a blend that decomposed it
/// drew a tilt neither tick had: half the pitch, and a roll that jumped as the
/// camera turned. Four draws a tick down Pure's own circuit, each tilt against
/// the straight line between the two ticks it sits between.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pures_camera_tilt_moves_evenly_between_two_ticks() {
    let Some(image) = oag_testdata::image("data/images/pure-psp-eu.chd") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 {
        race.tick(&PlayerInputs::none());
    }

    check_photo_mode_opens_on_the_frame_on_screen(&mut race, "Pure");

    let view = |race: &race::Race| race.view_state().view(&race.core);
    let (mut worst, mut sheared_ticks) = (0.0f32, 0u32);
    for tick in 0..900u32 {
        let before = tilt_of(view(&race));
        race.tick(&PlayerInputs::none());
        let now = view(&race);
        let after = tilt_of(now);
        let linear = Mat3::from_mat4(now);
        if !(linear * linear.transpose()).abs_diff_eq(Mat3::IDENTITY, 1e-3) {
            sheared_ticks += 1;
        }
        for k in 1..4 {
            let alpha = k as f32 / 4.0;
            race.set_draw_alpha(alpha);
            let (roll, pitch) = tilt_of(view(&race));
            race.set_draw_alpha(1.0);
            let off = |drawn: f32, from: f32, to: f32| {
                let wrap = |a: f32| (a + 180.0).rem_euclid(360.0) - 180.0;
                wrap(drawn - from - wrap(to - from) * alpha).abs()
            };
            let error = off(roll, before.0, after.0).max(off(pitch, before.1, after.1));
            assert!(
                error < 0.05,
                "tick {tick}, alpha {alpha}: drawn roll {roll}, pitch {pitch} is {error} degrees \
                 off the two ticks' {before:?} and {after:?}"
            );
            worst = worst.max(error);
        }
    }
    assert!(
        sheared_ticks > 800,
        "only {sheared_ticks} of 900 views were sheared, so this measures nothing"
    );
    println!("worst tilt off the two ticks: {worst:.4} degrees");
}
