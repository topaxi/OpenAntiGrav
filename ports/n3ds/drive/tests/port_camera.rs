//! The camera and the air brake flaps as a console's race has them, on the disc's own data.

use n3ds_drive::TICK_SECONDS;
use n3ds_drive::field::Field;
use oag_gameplay::InputSnapshot;
use oag_raceplay::race_camera::Picture;

const ASPECT: f32 = 400.0 / 240.0;

fn picture(field: &mut Field) -> Picture {
    let fov = field.fov;
    field.race.camera_picture(fov, ASPECT)
}

/// Red if the tick stops following the craft with the race's own camera, or stops moving the
/// flaps the renderers read, or a look back leaves the picture as it was.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_camera_follows_its_craft_and_its_air_brakes_open() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    let slot = field.race.core.player_slot();
    field.race.core.sim.set_autopilot(true);
    let start = picture(&mut field);
    let seconds = |s: f32| (s / TICK_SECONDS as f32) as u32;
    for _ in 0..seconds(20.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    let ship = field.race.core.sim.world.ships[slot].physics.body.position;
    let followed = picture(&mut field);
    assert!(
        followed.eye.distance(start.eye) > 100.0,
        "the eye stayed at the grid: {} to {}",
        start.eye,
        followed.eye
    );
    assert!(
        followed.eye.distance(ship) < 40.0,
        "the eye is {} from the craft",
        followed.eye.distance(ship)
    );

    let mut back = InputSnapshot::EMPTY;
    back.buttons.inject_press(n3ds_drive::Button::Triangle);
    field.tick(back);
    assert_ne!(picture(&mut field).view, followed.view);
    field.tick(InputSnapshot::EMPTY);

    field.race.core.sim.set_autopilot(false);
    let mut brake = InputSnapshot::EMPTY;
    brake.airbrake_left = 1.0;
    for _ in 0..seconds(1.0) {
        field.tick(brake);
    }
    let [left, right] = field.race.flap_levels(slot);
    assert!(field.race.flap_amount() > 0.0);
    assert!(left > right && left > 10.0, "levels {left} and {right}");
}

/// Red if a weapon hit or a wall leaves a console's camera still.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_consoles_camera_shakes_on_a_hit_and_on_a_wall() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let mut field = Field::load(source, &Default::default()).expect("loads");
    let slot = field.race.core.player_slot();
    field.race.core.sim.set_autopilot(true);
    let seconds = |s: f32| (s / TICK_SECONDS as f32) as u32;
    for _ in 0..seconds(8.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(!field.race.shaking_for_tests(), "shaking before anything hit");
    field.race.force_weapon_hit(slot);
    field.tick(InputSnapshot::EMPTY);
    assert!(field.race.shaking_for_tests(), "a weapon hit left it still");

    for _ in 0..seconds(3.0) {
        field.tick(InputSnapshot::EMPTY);
    }
    assert!(!field.race.shaking_for_tests(), "the hit's shake never ended");
    // Sideways every second: the circuit has a wall on that side only in places.
    let shook = (0..seconds(20.0)).any(|tick| {
        if tick % 60 == 0 {
            field.race.core.sim.force_wall_slide(slot);
        }
        field.tick(InputSnapshot::EMPTY);
        field.race.shaking_for_tests()
    });
    assert!(shook, "a wall left it still");
}
