//! The look-back view: what holding the look-back button does to the picture, and what it
//! leaves alone (`docs/ghidra/functions/psp-pulse-usa/look-back.md`).

use super::*;
use oag_display::display::CameraView;
use oag_gameplay::PlayerInputs;
use oag_race::chase_rig::Target;

fn race() -> Race {
    Race::start(
        setup(Handling::default()),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    )
}

fn flown(race: &mut Race, ticks: u32) {
    let mut input = HeldButtons::new(oag_gameplay::input::Button::Cross.bit());
    for _ in 0..ticks {
        race.tick(&PlayerInputs::single(input.snapshot()));
    }
}

/// Held, the picture is the backward rig's: its eye `length` behind the craft and
/// [`oag_render::camera::backward::EYE_RISE`] above, looking back down the craft's tail.
#[test]
fn holding_look_back_selects_the_backward_rig() {
    let mut race = race();
    flown(&mut race, 30);
    let ship = race.core.ship();
    let target = Target {
        position: ship.physics.body.position,
        forward: ship.physics.body.forward(),
        up: ship.physics.body.up(),
    };
    let params = race.view.backward_params;
    let lift = ship.quake_lift;

    race.set_look_back(true);
    assert!(race.looks_back());
    let expected = oag_render::camera::backward::eye(target, &params, lift);
    let eye = race.view.camera_position(&race.core);
    assert!(
        (eye - expected).length() < 1e-3,
        "{eye:?} against {expected:?}"
    );
    // Looking backwards: the view's own -Z is the craft's tail.
    let view = race.view.view(&race.core);
    let looking = view.inverse().transform_vector3(-Vec3::Z);
    assert!(looking.dot(target.forward) < -0.99, "{looking:?}");

    race.set_look_back(false);
    assert!(!race.looks_back());
    let chase = race.view.camera_position(&race.core);
    assert!((chase - target.position).dot(target.forward) < 0.0);
    assert!((chase - expected).length() > 1.0);
}

/// The field is `<BackwardCamera fov>`, not the chase rig's, so a block authoring its own
/// value moves the projection.
#[test]
fn the_look_back_field_is_the_backward_blocks() {
    let mut race = race();
    let aspect = 480.0 / 272.0;
    let fov = oag_display::display::Fov::AUTHORED;
    race.view.backward_params.fov = race.view.chase_params.fov + 20.0;
    let chase = race.view.vertical_fov(&race.core, aspect, fov);
    race.set_look_back(true);
    let back = race.view.vertical_fov(&race.core, aspect, fov);
    assert!(back > chase, "{back} against {chase}");
}

/// The own hull leaves the picture with the eye inside it, on every view the player saved,
/// and the HUD with it where the title says so.
#[test]
fn looking_back_hides_the_own_hull_and_the_huds_where_the_title_says() {
    let mut race = race();
    flown(&mut race, 30);
    for view in CameraView::ALL {
        race.set_camera_view(view);
        race.set_look_back(true);
        assert!(!race.view.draws_own_ship(&race.core), "{view}");
        assert!(race.hides_own_hull(), "{view}");
        race.set_look_back(false);
    }
    race.set_camera_view(CameraView::Close);
    assert!(race.hud_shown());
    race.set_look_back(true);
    assert!(!race.hud_shown());
    race.view.look_back_hides_hud = false;
    assert!(race.hud_shown());
}

/// Each press and each release is a cut: the between-ticks blend, the motion blur and a
/// temporal upscaler must not sweep a picture from the nose to the tail.
#[test]
fn each_press_and_release_is_a_camera_cut() {
    let mut race = race();
    let before = race.view.camera_cuts(&race.core);
    race.set_look_back(true);
    race.set_look_back(true);
    assert_eq!(race.view.camera_cuts(&race.core), before + 1);
    race.set_look_back(false);
    assert_eq!(race.view.camera_cuts(&race.core), before + 2);
}

/// A camera that takes the picture over (here an imposed pose, as the intro, the finish
/// director and photo mode impose theirs) refuses the look-back, as the original's
/// `PlayerStatus_Update` does while its override camera is active.
#[test]
fn an_imposed_camera_refuses_the_look_back() {
    let mut race = race();
    race.set_look_back(true);
    assert!(race.looks_back());
    race.view.camera_override = Some(CameraOverride {
        eye: Vec3::new(0.0, 50.0, 0.0),
        orientation: Quat::IDENTITY,
        fov_deg: None,
        shape: None,
    });
    assert!(!race.looks_back());
}

/// Render-only: holding the button for half the run moves no simulation state.
#[test]
fn looking_back_changes_no_simulation_state() {
    let mut control = race();
    let mut held = race();
    let mut a = HeldButtons::new(oag_gameplay::input::Button::Cross.bit());
    let mut b = HeldButtons::new(oag_gameplay::input::Button::Cross.bit());
    for tick in 0..120u32 {
        held.set_look_back(tick % 40 < 20);
        control.tick(&PlayerInputs::single(a.snapshot()));
        held.tick(&PlayerInputs::single(b.snapshot()));
        assert_eq!(
            control.core.ship().physics.body.position,
            held.core.ship().physics.body.position,
            "tick {tick}"
        );
        assert_eq!(
            control.core.sim.world.rng, held.core.sim.world.rng,
            "tick {tick}"
        );
    }
}
