//! `ORIGINAL`'s far eye against the collision cage (`crate::race_camera`): the push a step notes,
//! what may still read it, and that our own camera and the race do not move with it.

use super::*;
use oag_display::display::{CameraView, ChaseCamera};
use oag_gameplay::PlayerInputs;
use oag_gameplay::cage::CageTrack;

/// The grid fixture on a straight with a cage, every craft past one side of it, two windows.
fn race_past_the_cage(camera: ChaseCamera) -> Race {
    let mut ai = straight_track();
    for point in &mut ai.paths[0].points {
        point.cage = [40; 8];
    }
    let mut race = race_with_a_grid();
    let cage = CageTrack::new(&ai, true).expect("a cage");
    race.core.sim.spline = std::sync::Arc::new(Spline::from_track(&ai).with_cage(Some(cage)));
    race.set_camera_view(CameraView::Far);
    race.set_chase_camera(camera);
    for ship in &mut race.core.sim.world.ships {
        ship.physics.body.position.z = 25.0;
    }
    race.set_viewport_count(2);
    race
}
/// The view of the player's window and of the second seat's.
fn views(race: &Race) -> [Mat4; 2] {
    race.view.reset_viewpoint();
    let first = race.view.view(&race.core);
    race.view.set_viewpoint(&race.core, 1);
    let second = race.view.view(&race.core);
    race.view.reset_viewpoint();
    [first, second]
}

/// A person's craft and a driven one each leave their own push for the tick's camera, which is
/// gone once read. A tick replayed without a picture leaves none.
#[test]
fn a_cage_push_is_kept_for_its_own_seat_and_read_once() {
    let mut race = race_past_the_cage(ChaseCamera::Original);
    race.core.sim.world.ships[1].physics.body.position.z = 30.0;
    let start = race.snapshot_sim();
    race.tick_sim_only(&PlayerInputs::none());
    let noted = |race: &Race| [0, 1].map(|slot| race.view.rig.noted_push(slot));
    assert_eq!(noted(&race), [Vec3::ZERO; 2], "a tick nobody saw");
    race.restore_sim(&start);
    race.tick(&PlayerInputs::none());
    let [first, second] = noted(&race);
    let (core, rig) = (&race.core, &mut race.view.rig);
    assert_ne!(first, Vec3::ZERO, "the player's step");
    assert_ne!(second, Vec3::ZERO, "the field's step");
    assert_ne!(first, second);
    assert_eq!(rig.take_push(core, 0), Vec3::ZERO, "read twice");
}

/// A craft put back on the track right after the hit was not pushed there, and neither was one
/// whose race was put back to an earlier tick.
#[test]
fn a_respawn_or_a_rewind_right_after_a_hit_drops_the_push() {
    let push = Vec3::new(0.0, 0.0, -1.0);
    let mut race = race_past_the_cage(ChaseCamera::Original);
    race.tick_sim_only(&PlayerInputs::none());
    let noted = |race: &mut Race| {
        // The step notes before the tick is counted.
        race.core.sim.world.tick -= 1;
        race.note_cage_push(0, push);
        race.core.sim.world.tick += 1;
    };
    noted(&mut race);
    assert_eq!(race.view.rig.take_push(&race.core, 0), push);

    noted(&mut race);
    race.respawn(0, None);
    assert_eq!(race.view.rig.take_push(&race.core, 0), Vec3::ZERO);

    let earlier = race.snapshot_sim();
    race.tick_sim_only(&PlayerInputs::none());
    noted(&mut race);
    race.restore_sim(&earlier);
    assert_eq!(race.view.rig.take_push(&race.core, 0), Vec3::ZERO);
}

/// `ORIGINAL` answers a push in both windows. Our own camera draws what it drew without one,
/// and the race runs the same under either.
#[test]
fn only_the_original_camera_answers_a_push_and_the_race_never_does() {
    let run = |camera: ChaseCamera, forget: bool| {
        let mut race = race_past_the_cage(camera);
        race.tick(&PlayerInputs::none());
        if !forget {
            race.core.sim.world.tick -= 1;
            for slot in 0..2 {
                race.note_cage_push(slot, Vec3::new(0.4, 0.3, 0.8));
            }
            race.core.sim.world.tick += 1;
        }
        race.view.advance_chase_camera(&race.core);
        (views(&race), race.core.sim.state_hash())
    };
    let ours = run(ChaseCamera::OpenAntiGrav, false);
    assert_eq!(ours, run(ChaseCamera::OpenAntiGrav, true));
    let original = run(ChaseCamera::Original, false);
    let unpushed = run(ChaseCamera::Original, true);
    for window in 0..2 {
        assert_ne!(original.0[window], unpushed.0[window], "window {window}");
    }
    assert_eq!(ours.1, original.1, "the camera moved the race");
}

/// The half step of a push is a tick's, and the frames drawn inside that tick go through it
/// evenly: a display faster than the race sees no jump.
#[test]
fn the_pull_in_is_even_between_two_ticks() {
    let mut race = race_with_a_grid();
    race.set_camera_view(CameraView::Far);
    race.set_chase_camera(ChaseCamera::Original);
    for _ in 0..3 {
        race.tick(&PlayerInputs::none());
    }
    let unpushed = race.view.view(&race.core);
    race.core.sim.world.tick -= 1;
    race.note_cage_push(0, Vec3::new(0.4, 0.3, 0.8));
    race.core.sim.world.tick += 1;
    race.view.advance_chase_camera(&race.core);
    assert_ne!(race.view.view(&race.core), unpushed, "the push must show");

    let mut eyes = Vec::new();
    for step in 0..=4 {
        race.set_draw_alpha(step as f32 / 4.0);
        eyes.push(race.view.view(&race.core).inverse().w_axis.truncate());
    }
    race.set_draw_alpha(1.0);
    let stride = eyes[1] - eyes[0];
    assert!(stride.length() > 1e-3, "nothing moved: {eyes:?}");
    for pair in eyes.windows(2) {
        assert!((pair[1] - pair[0] - stride).length() < 1e-3, "{eyes:?}");
    }
}
