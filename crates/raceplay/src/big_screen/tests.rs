use super::*;
use crate::finish_camera::ViewMode;
use crate::{Race, SimSetup};
use oag_race::Mode;

fn station(x: f32) -> Station {
    Station {
        eye: Vec3::new(x, 20.0, 30.0),
        aim: Vec3::new(x, 0.0, 0.0),
    }
}

/// A craft that flies on and turns, filmed by a director over `stations`.
fn filmed(stations: &[Station]) -> Race {
    let mut race = Race::start(
        SimSetup::headless(Mode::SingleRace, 1),
        crate::ViewSetup::headless(),
        crate::extensions::Prepared::default(),
    );
    race.view.big_screen = Director::new(stations, 0.5, 1);
    race
}

/// One tick that puts the craft at `at`, turned by `turn`.
fn fly(race: &mut Race, at: Vec3, turn: f32) {
    race.view.capture_poses(&race.core);
    let body = &mut race.core.sim.world.ships[0].physics.body;
    body.position = at;
    body.orientation = oag_core::math::Quat::from_rotation_y(turn);
    race.view.advance_big_screen(&race.core);
}

/// The craft as the screen's camera sees it.
fn in_picture(race: &Race) -> Vec3 {
    let lens = race.view.big_screen_lens().expect("a picture");
    let craft = race.view.ship_model_matrix_of(&race.core, 0);
    lens.view.transform_point3(craft.w_axis.truncate())
}

#[test]
fn a_camera_bolted_to_the_craft_keeps_it_in_place_between_ticks() {
    for mode in [ViewMode::Front, ViewMode::Rear] {
        let mut race = filmed(&[station(0.0)]);
        fly(&mut race, Vec3::ZERO, 0.0);
        let director = race.view.big_screen.as_mut().expect("a director");
        director.camera.hold_mode(mode);
        fly(&mut race, Vec3::new(0.0, 0.0, -4.0), 0.03);
        fly(&mut race, Vec3::new(-0.2, 0.0, -8.0), 0.06);
        let rest = in_picture(&race);
        for alpha in [0.25, 0.5, 0.75] {
            race.set_draw_alpha(alpha);
            let off = in_picture(&race).distance(rest);
            assert!(off < 0.02, "{mode:?} at {alpha}: the craft moved {off}");
        }
    }
}

#[test]
fn a_camera_on_its_stand_turns_with_what_it_follows() {
    let mut race = filmed(&[station(0.0)]);
    for tick in 0..3u8 {
        fly(&mut race, Vec3::new(f32::from(tick) * 4.0, 0.0, 0.0), 0.0);
    }
    let end = race.view.big_screen_lens().expect("a picture");
    race.set_draw_alpha(0.5);
    let between = race.view.big_screen_lens().expect("a picture");
    assert!(!between.view.abs_diff_eq(end.view, 1e-3));
    assert!((between.fov_deg.expect("a field") - end.fov_deg.expect("a field")).abs() > 1e-4);
    race.settle_poses();
    let settled = race.view.big_screen_lens().expect("a picture");
    assert_eq!(settled.view, end.view, "no tick to blend from");
}

#[test]
fn a_cut_is_not_blended() {
    let mut race = filmed(&[station(0.0), station(300.0)]);
    fly(&mut race, Vec3::ZERO, 0.0);
    fly(&mut race, Vec3::new(1.0, 0.0, 0.0), 0.0);
    let cuts = |race: &Race| {
        race.view
            .big_screen
            .as_ref()
            .expect("a director")
            .camera
            .cuts()
    };
    let before = cuts(&race);
    fly(&mut race, Vec3::new(300.0, 0.0, 0.0), 0.0);
    assert_ne!(cuts(&race), before, "the far station takes the shot");
    let tick = race.view.big_screen_lens().expect("a picture");
    race.set_draw_alpha(0.5);
    let drawn = race.view.big_screen_lens().expect("a picture");
    assert_eq!((drawn.view, drawn.fov_deg), (tick.view, tick.fov_deg));
}
