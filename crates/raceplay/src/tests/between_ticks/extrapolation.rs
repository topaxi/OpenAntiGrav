//! `Race::set_extrapolate_local`: the local craft and its chase camera drawn at `t = 1 + alpha`
//! along the previous tick to the current one, never on a tick that struck the craft.

use super::*;
use crate::between_ticks::{sweep_transform, sweep_view};

fn extrapolating_race() -> Race {
    let mut race = gliding_race();
    race.set_extrapolate_local(true);
    race
}

fn drawn(race: &Race, slot: usize) -> Vec3 {
    translation(race.view.ship_model_matrix_of(&race.core, slot))
}

#[test]
fn a_sweep_past_one_carries_the_motion_on() {
    let previous = pose(0.0, Vec3::ZERO);
    let current = pose(20.0, Vec3::new(3.0, 1.0, 0.0));
    assert_eq!(sweep_transform(previous, current, 1.0), current);
    let ahead = sweep_transform(previous, current, 2.0);
    assert!(
        ahead.abs_diff_eq(pose(40.0, Vec3::new(6.0, 2.0, 0.0)), 1e-4),
        "one more tick of the same motion is\n{}\nnot\n{ahead}",
        pose(40.0, Vec3::new(6.0, 2.0, 0.0))
    );
    let inverse = |view: Mat4| view.inverse();
    let view = sweep_view(inverse(previous), inverse(current), 1.5);
    assert!(
        view.abs_diff_eq(inverse(pose(30.0, Vec3::new(4.5, 1.5, 0.0))), 1e-4),
        "a view past the tick is the camera past it"
    );
}

#[test]
fn a_sheared_view_extrapolates_its_eye_and_keeps_turning() {
    let at = |degrees: f32| {
        let heading = degrees.to_radians();
        let forward = Vec3::new(heading.cos(), -0.1, heading.sin()).normalize();
        let eye = Vec3::new(degrees * 0.1, 5.0, 0.0);
        oag_render::camera::chase::sheared_look_at(eye, eye + forward * 10.0, Vec3::Y)
    };
    assert!(!crate::between_ticks::is_rotation(at(0.0)));
    for from in [0.0_f32, 90.0, 181.0, 270.0] {
        let (previous, current) = (at(from), at(from + 2.0));
        assert_eq!(sweep_view(previous, current, 1.0), current);
        let drawn = sweep_view(previous, current, 1.5);
        let want = at(from + 3.0);
        assert!(
            drawn.abs_diff_eq(want, 2e-2),
            "from {from}: drew\n{drawn}\nwant\n{want}"
        );
    }
}

#[test]
fn the_local_craft_and_its_camera_are_drawn_past_the_tick() {
    let mut race = extrapolating_race();
    race.tick(&PlayerInputs::none());
    let before = translation(crate::drawable::model_matrix_of(
        &race.core.sim.world.ships[0],
    ));
    let eye_before = race.view.camera_position(&race.core);
    let other_before = translation(crate::drawable::model_matrix_of(
        &race.core.sim.world.ships[1],
    ));
    race.tick(&PlayerInputs::none());
    let after = translation(crate::drawable::model_matrix_of(
        &race.core.sim.world.ships[0],
    ));
    let eye_after = race.view.camera_position(&race.core);
    let other_after = translation(crate::drawable::model_matrix_of(
        &race.core.sim.world.ships[1],
    ));
    // The fixture glides: each tick's travel is the same, so one more tick is the line on.
    assert!(before.distance(after) > 1e-3, "the fixture did not move");
    let _ = (before, other_before);

    race.set_draw_alpha(0.25);
    let want = after + (after - before) * 0.25;
    assert!(
        drawn(&race, 0).abs_diff_eq(want, 1e-3),
        "the local craft is at {}, not {want}",
        drawn(&race, 0)
    );
    let eye = race.view.camera_position(&race.core);
    let eye_want = eye_after + (eye_after - eye_before) * 0.25;
    assert!(
        eye.abs_diff_eq(eye_want, 1e-3),
        "the eye is at {eye}, not {eye_want}"
    );
    // Another craft is still drawn between the two ticks.
    let other_want = other_before.lerp(other_after, 0.25);
    assert!(
        drawn(&race, 1).abs_diff_eq(other_want, 1e-3),
        "a remote craft is at {}, not {other_want}",
        drawn(&race, 1)
    );
}

#[test]
fn off_it_draws_between_the_ticks_and_at_alpha_one_it_is_the_tick() {
    let mut on = extrapolating_race();
    let mut off = gliding_race();
    for race in [&mut on, &mut off] {
        race.tick(&PlayerInputs::none());
    }
    let current = crate::drawable::model_matrix_of(&off.core.sim.world.ships[0]);
    off.set_draw_alpha(0.25);
    let interpolated = off.view.ship_model_matrix_of(&off.core, 0);
    assert_ne!(interpolated, current, "the fixture did not move");
    on.set_extrapolate_local(false);
    on.set_draw_alpha(0.25);
    assert_eq!(on.view.ship_model_matrix_of(&on.core, 0), interpolated);
    assert_eq!(on.view.view(&on.core), off.view.view(&off.core));

    on.set_extrapolate_local(true);
    for race in [&mut on, &mut off] {
        race.set_draw_alpha(1.0);
    }
    assert_eq!(on.view.ship_model_matrix_of(&on.core, 0), current);
    assert_eq!(on.view.view(&on.core), off.view.view(&off.core));
    assert_eq!(on.view.view(&on.core), on.view.tick_view(&on.core));
}

#[test]
fn the_setting_leaves_the_simulation_alone() {
    let (mut on, mut off) = (extrapolating_race(), gliding_race());
    for tick in 0..30 {
        on.set_draw_alpha(0.5);
        let inputs = PlayerInputs::none();
        on.tick(&inputs);
        off.tick(&inputs);
        assert_eq!(
            on.core.sim.state_hash(),
            off.core.sim.state_hash(),
            "tick {tick}"
        );
    }
}

#[test]
fn a_wall_impact_tick_is_never_extrapolated() {
    let mut race = Race::start(
        setup_with(
            hulled_handling(),
            vec![upward_plane(-40.0, oag_physics::Surface::Wall)],
        ),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.set_extrapolate_local(true);
    let push = |race: &mut Race, y: f32| {
        let body = &mut race.core.sim.world.ships[0].physics.body;
        body.position = Vec3::new(20.0, y, 0.0);
        body.linear_velocity = Vec3::new(0.0, -50.0, 0.0);
        body.orientation = Quat::IDENTITY;
        body.angular_velocity = Vec3::ZERO;
    };
    // Two ticks clear of the wall: the craft moves and draws past the tick.
    push(&mut race, -20.0);
    race.tick(&PlayerInputs::none());
    push(&mut race, -22.0);
    let clear = race.tick(&PlayerInputs::none());
    assert!(!clear.wall.impact, "the fixture touched the wall too early");
    race.set_draw_alpha(0.5);
    let tick = crate::drawable::model_matrix_of(&race.core.sim.world.ships[0]);
    assert_ne!(
        race.view.ship_model_matrix_of(&race.core, 0),
        tick,
        "a clear tick was not extrapolated"
    );

    // The tick that meets the wall.
    push(&mut race, -39.7);
    let hit = race.tick(&PlayerInputs::none());
    assert!(
        hit.wall.impact,
        "the fixture never reached the wall - not what this test means to check"
    );
    let tick = crate::drawable::model_matrix_of(&race.core.sim.world.ships[0]);
    for alpha in [0.0, 0.25, 0.9] {
        race.set_draw_alpha(alpha);
        assert_eq!(
            race.view.ship_model_matrix_of(&race.core, 0),
            tick,
            "an impact tick was drawn past itself at alpha {alpha}"
        );
        assert_eq!(race.ship_swept_from(0), None);
    }
}

#[test]
fn a_craft_contact_tick_is_never_extrapolated() {
    let mut race = extrapolating_race();
    race.tick(&PlayerInputs::none());
    race.set_draw_alpha(0.5);
    let clear = race.view.ship_model_matrix_of(&race.core, 0);
    assert_ne!(
        clear,
        crate::drawable::model_matrix_of(&race.core.sim.world.ships[0])
    );
    race.set_draw_alpha(1.0);

    // Craft 1 dropped onto craft 0 and closing: the tick resolves a pair contact.
    let at = race.core.sim.world.ships[0].physics.body.position;
    race.core.sim.world.ships[1].physics.body.position = at + Vec3::new(0.0, 0.0, 1.0);
    race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::new(30.0, 0.0, -8.0);
    race.core.sim.world.ships[0].physics.body.linear_velocity = Vec3::new(30.0, 0.0, 8.0);
    race.tick(&PlayerInputs::none());
    assert!(
        race.view.pair_contacts[0].is_some(),
        "the fixture's craft never touched"
    );
    let tick = crate::drawable::model_matrix_of(&race.core.sim.world.ships[0]);
    race.set_draw_alpha(0.5);
    assert_eq!(
        race.view.ship_model_matrix_of(&race.core, 0),
        tick,
        "a craft contact tick was drawn past itself"
    );
    assert_eq!(
        race.view.view(&race.core),
        race.view.tick_view(&race.core),
        "the camera was extrapolated across a craft contact"
    );

    // The next tick is clean and goes back to drawing past the tick.
    race.core.sim.world.ships[1].physics.body.position = at + Vec3::new(0.0, 40.0, 40.0);
    race.tick(&PlayerInputs::none());
    assert!(race.view.pair_contacts[0].is_none());
    race.set_draw_alpha(0.5);
    assert_ne!(
        race.view.ship_model_matrix_of(&race.core, 0),
        crate::drawable::model_matrix_of(&race.core.sim.world.ships[0])
    );
}

#[test]
fn a_split_race_draws_between_the_ticks_as_ever() {
    let mut split = extrapolating_race();
    split.set_viewport_count(2);
    let mut single = gliding_race();
    for race in [&mut split, &mut single] {
        race.tick(&PlayerInputs::none());
        race.set_draw_alpha(0.25);
    }
    assert_eq!(drawn(&split, 0), drawn(&single, 0));
}
