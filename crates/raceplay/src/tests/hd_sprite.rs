//! HD's sprite flare at the draw: `Race::hd_sprite_quad`.
//!
//! The law itself is tested where it lives, `oag_fx::exhaust::hd`; what
//! these pin is the part only a `Race` can decide - which craft gets a quad
//! at all, and that the camera and the nozzle feed the law the way the
//! original's draw does (`docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md`,
//! "Ninth session" and "Tenth session").

use super::*;
use crate::effects::FOLLOWED_SLOT;
use oag_fx::exhaust::hd::{Sprite, SpriteShape, SpriteTuning};

/// A grid whose flares are HD's, with every craft's nozzle authored at its
/// own origin so the world-space nozzle is the craft's position.
fn race_with_hd_flares() -> Race {
    let mut race = race_with_a_grid();
    race.view.hd_trail_active = true;
    race.view.nozzles = vec![Some(Vec3::ZERO); oag_gameplay::MAX_SHIPS];
    for slot in 0..oag_gameplay::MAX_SHIPS {
        for _ in 0..10 {
            race.view.hd_sprite[slot].advance(|| 0.5);
        }
    }
    race
}

/// The camera's right and up, read off the view matrix the way the frame
/// does.
fn camera_axes(race: &Race) -> (Vec3, Vec3) {
    let camera = race.view.view(&race.core);
    (
        Vec3::new(camera.x_axis.x, camera.y_axis.x, camera.z_axis.x),
        Vec3::new(camera.x_axis.y, camera.y_axis.y, camera.z_axis.y),
    )
}

/// The owner gate: the craft the view belongs to gets no sprite, every other
/// craft the camera can look into the nozzle of gets one.
#[test]
fn the_players_own_craft_gets_no_sprite_and_an_opponent_ahead_does() {
    let mut race = race_with_hd_flares();
    // Slot 1 straight ahead of the player on the +X straight, facing the
    // same way: the chase camera behind slot 0 looks along +X into slot 1's
    // nozzle, a few units off - well inside `Flare Fadeout Dist`.
    let player = race.core.ship().physics.body.position;
    race.core.sim.world.ships[1].physics.body.position = player + Vec3::X * 8.0;
    race.core.sim.world.ships[1].physics.body.orientation =
        race.core.ship().physics.body.orientation;
    let (right, up) = camera_axes(&race);
    assert!(
        race.hd_sprite_quad(FOLLOWED_SLOT, right, up, Mat4::ZERO)
            .is_empty(),
        "the original turns the viewing player's craft away at 0x002a0bb4"
    );
    let quad = race.hd_sprite_quad(1, right, up, Mat4::ZERO);
    assert_eq!(quad.len(), 6, "an opponent ahead is one quad");
    // Its alpha is the fade, and on axis inside the fadeout the fade is the
    // walk itself - not the walk ceilinged or the walk squared.
    let expected = race.view.hd_sprite[1].alpha_walk();
    let alpha = quad[0].colour[3];
    assert!(
        alpha > 0.0 && alpha <= expected + 1e-6,
        "{alpha} vs {expected}"
    );
    // Off HD nothing draws at all, whatever the slot.
    race.view.hd_trail_active = false;
    assert!(race.hd_sprite_quad(1, right, up, Mat4::ZERO).is_empty());
}

/// The hemisphere and the range, through the race's own camera: an opponent
/// whose nozzle points away yields nothing, and so does one past the fade
/// range - the original builds no quad for a fade that is not positive.
#[test]
fn an_opponent_facing_the_camera_or_beyond_the_fadeout_range_draws_nothing() {
    let mut race = race_with_hd_flares();
    let player = race.core.ship().physics.body.position;
    let (right, up) = camera_axes(&race);
    // Turned about: the nozzle now points along +X, away from the eye.
    race.core.sim.world.ships[1].physics.body.position = player + Vec3::X * 8.0;
    race.core.sim.world.ships[1].physics.body.orientation =
        race.core.ship().physics.body.orientation * Quat::from_rotation_y(std::f32::consts::PI);
    assert!(
        race.hd_sprite_quad(1, right, up, Mat4::ZERO).is_empty(),
        "a non-positive view dot is the original's early-out, no quad"
    );
    // Facing the right way but past `Dist + Range` from the eye.
    race.core.sim.world.ships[1].physics.body.orientation =
        race.core.ship().physics.body.orientation;
    race.core.sim.world.ships[1].physics.body.position = player + Vec3::X * 200.0;
    assert!(
        race.hd_sprite_quad(1, right, up, Mat4::ZERO).is_empty(),
        "past Dist + Range the fade is 0 and no quad is built"
    );
}

/// 2048's window law takes the camera distance times `tan(vfov / 2) / tan(32.5 deg)` of the
/// projection the view draws with: a wider lens ends a far craft's window sooner
/// (`engine-flare.md`, "In the race").
#[test]
fn a_wider_projection_dims_a_far_window_sprite() {
    let mut race = race_with_a_grid();
    race.view.hd_trail_active = true;
    race.view.nozzles = vec![Some(Vec3::ZERO); oag_gameplay::MAX_SHIPS];
    let tuning = SpriteTuning {
        shape: SpriteShape::Window {
            start: 12.0,
            fade_in: 20.0,
            range: 100.0,
            fade_out: 120.0,
            reference_half_fov_deg: 32.5,
        },
        noise: (1.0, 1.0),
        occluder_radius: 1.2,
        ..SpriteTuning::HD
    };
    race.view.hd_sprite = std::array::from_fn(|_| Sprite::with(tuning));
    let player = race.core.ship().physics.body.position;
    race.core.sim.world.ships[1].physics.body.position = player + Vec3::X * 120.0;
    race.core.sim.world.ships[1].physics.body.orientation =
        race.core.ship().physics.body.orientation;
    let base = |vfov_deg: f32| {
        let projection =
            oag_render::camera::projection(vfov_deg.to_radians(), 16.0 / 9.0, 0.1, 1000.0);
        race.sprite_flares(projection, |_| false)
            .expect("the tuning carries a query")
            .crafts
            .iter()
            .find(|craft| craft.slot == 1)
            .expect("lit")
            .base
    };
    let (rest, fast) = (base(60.0), base(87.0));
    assert!(fast < rest - 0.2, "{rest} then {fast}");
}
