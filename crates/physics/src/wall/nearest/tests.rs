//! Omega's hull contacts and opening clip against hand-placed planes.

use oag_core::math::{Quat, Vec3};

use super::HullContacts;
use crate::collide::{CollisionWorld, Surface, TriangleSoup};
use crate::forces::Environment;
use crate::laws::Laws;
use crate::params::{Dimensions, Handling};
use crate::ship::{Body, ShipState};
use crate::wall::{HULL_CONTACTS, WallContact, slowing_clip};

/// A hull whose half-extents are `(0.75, 0.375, 1.5)` once the global `0.75` is in.
fn handling() -> Handling {
    Handling {
        dimensions: Dimensions {
            width: 2.0,
            height: 1.0,
            length: 4.0,
            ..Handling::ZERO.dimensions
        },
        ..Handling::ZERO
    }
}

/// A wide quad through `at`, facing `normal`, reaching along `across` and their cross product.
fn plane(world: &mut CollisionWorld, at: Vec3, normal: Vec3, across: Vec3, surface: Surface) {
    let (a, b) = (across * 50.0, normal.cross(across) * 50.0);
    let corners = [at - a - b, at + a - b, at + a + b, at - a + b].map(|v| v.to_array());
    world.push(TriangleSoup::new(
        corners.to_vec(),
        vec![[0, 1, 2], [0, 2, 3]],
        Vec::new(),
        surface,
        0,
    ));
}

fn wall_at(x: f32) -> CollisionWorld {
    let mut world = CollisionWorld::new();
    plane(
        &mut world,
        Vec3::new(x, 0.0, 0.0),
        Vec3::NEG_X,
        Vec3::Z,
        Surface::Wall,
    );
    world
}

fn contacts(world: &CollisionWorld, shared: bool) -> Vec<WallContact> {
    let mut out = [None; HULL_CONTACTS];
    let state = ShipState {
        body: Body::default(),
        ..ShipState::default()
    };
    let env = Environment::default();
    let (found, dropped) = super::hull_contacts(&state, &handling(), &env, world, shared, &mut out);
    assert_eq!(dropped, 0);
    out.into_iter().take(found).flatten().collect()
}

/// A wall `0.05` inside the right side touches the four right corners and the flank. Each is
/// pushed by the length of its own probe past the wall, not by the `0.05` they all share.
#[test]
fn the_depth_runs_along_the_probe() {
    let found = contacts(&wall_at(0.7), false);
    assert_eq!(found.len(), 5);
    let past = 1.0 - 0.7 / 0.75;
    for contact in &found {
        let reach = contact.point.length();
        assert!((contact.depth - reach * past).abs() < 1.0e-5, "{contact:?}");
        assert_eq!(contact.normal, Vec3::NEG_X);
    }
    // The corner's `0.1145` against the flank's `0.0559`.
    assert!((found[0].depth - 0.114_58).abs() < 1.0e-4);
    assert!((found[4].depth - 0.055_9).abs() < 1.0e-4);
}

/// Two walls through one corner: the nearer to the box centre alone makes the contact, and one
/// that faces away makes none however near it stands.
#[test]
fn a_point_touches_the_nearest_triangle_facing_it_alone() {
    let mut two = wall_at(0.7);
    plane(
        &mut two,
        Vec3::new(0.6, 0.0, 0.0),
        Vec3::NEG_X,
        Vec3::Z,
        Surface::Wall,
    );
    let found = contacts(&two, false);
    assert_eq!(found.len(), 5);
    let near = 1.0 - 0.6 / 0.75;
    for contact in &found {
        assert!((contact.depth - contact.point.length() * near).abs() < 1.0e-5);
    }

    let mut away = wall_at(0.7);
    plane(
        &mut away,
        Vec3::new(0.6, 0.0, 0.0),
        Vec3::X,
        Vec3::Z,
        Surface::Wall,
    );
    let past = 1.0 - 0.7 / 0.75;
    for contact in contacts(&away, false) {
        assert!((contact.depth - contact.point.length() * past).abs() < 1.0e-5);
    }
}

/// On a floor all four lower corners touch, the two left ones first, front before rear.
#[test]
fn the_left_points_come_first() {
    let mut floor = CollisionWorld::new();
    plane(
        &mut floor,
        Vec3::new(0.0, -0.3, 0.0),
        Vec3::Y,
        Vec3::Z,
        Surface::Floor,
    );
    let points: Vec<Vec3> = contacts(&floor, false).iter().map(|c| c.point).collect();
    // The hull's nose is `-z` and its left `-x`.
    assert_eq!(
        points,
        [
            Vec3::new(-0.75, -0.375, -1.5),
            Vec3::new(-0.75, -0.375, 1.5),
            Vec3::new(0.75, -0.375, -1.5),
            Vec3::new(0.75, -0.375, 1.5),
        ]
    );
}

/// Under the 2048 rules the five points of a side share the wall: each corner is halved with the
/// one above or below it and again with the one before or behind it, and the front pair then gives
/// the flank its part.
#[test]
fn points_that_touch_together_share_the_push() {
    let found = contacts(&wall_at(0.7), true);
    let pushes: Vec<f32> = found.iter().map(|c| -c.normal.x).collect();
    // Front lower, rear lower, front upper, rear upper, flank.
    let expected = [0.165, 0.25, 0.165, 0.25, 0.33];
    for (push, expected) in pushes.iter().zip(expected) {
        assert!((push - expected).abs() < 1.0e-6, "{pushes:?}");
    }
}

/// A wall across the nose that would send the craft left while its left corner is the one touching
/// is turned to send it right, by a quarter more. Under the plain rules it is left as it stands.
#[test]
fn a_wall_that_catches_one_corner_turns_the_nose_past_it() {
    // Faces back and to the left, so the left front corners reach it only where it is cut short.
    let normal = Vec3::new(-0.6, 0.0, 0.8);
    let along = Vec3::new(0.8, 0.0, 0.6);
    let mut world = CollisionWorld::new();
    // From the corner's own reach leftwards: a quad ending `0.2` short of the middle.
    let start = Vec3::new(-0.7, 0.0, -1.4);
    let corners = [
        start - along * 0.3 - Vec3::Y,
        start - along * 0.3 + Vec3::Y,
        start + along * 0.2 + Vec3::Y,
        start + along * 0.2 - Vec3::Y,
    ];
    for order in [[0, 1, 2, 3], [0, 3, 2, 1]] {
        let [a, b, c, _] = order.map(|i| corners[i]);
        if (b - a).cross(c - a).dot(normal) > 0.0 {
            world.push(TriangleSoup::new(
                order.map(|i| corners[i].to_array()).to_vec(),
                vec![[0, 1, 2], [0, 2, 3]],
                Vec::new(),
                Surface::Wall,
                0,
            ));
        }
    }
    let plain = contacts(&world, false);
    assert_eq!(plain.len(), 2, "both left front corners");
    assert!((plain[0].normal - normal).length() < 1.0e-6);
    // The two corners then halve what is across the edge that joins them.
    let turned = contacts(&world, true);
    let expected = Vec3::new(0.6 * 1.25 * 0.5, 0.0, 0.8 * 0.5);
    assert!(
        (turned[0].normal - expected).length() < 1.0e-6,
        "{turned:?}"
    );
}

fn falling(height: f32, speed: f32, touching_secs: f32) -> (ShipState, CollisionWorld) {
    let mut floor = CollisionWorld::new();
    plane(&mut floor, Vec3::ZERO, Vec3::Y, Vec3::Z, Surface::Floor);
    let mut state = ShipState {
        body: Body {
            position: Vec3::new(0.0, height, 0.0),
            linear_velocity: Vec3::new(10.0, -speed, 0.0),
            orientation: Quat::IDENTITY,
            ..Body::default()
        },
        ..ShipState::default()
    };
    state.clip.touching_secs = touching_secs;
    (state, floor)
}

/// Falling onto a floor, the clip gives back the whole overshoot and takes the speed into the floor
/// by the share of the segment behind it. Along the floor nothing is lost but what the title's own
/// `1 - |down|` leaves, here nothing. A second step later the run counter has moved on.
#[test]
fn the_opening_clip_moves_the_craft_back_and_takes_its_fall() {
    let dt = 0.02;
    let (mut state, floor) = falling(1.0, 40.0, 0.0);
    let env = Environment::default();
    let before = state.body;
    let moved = slowing_clip(&mut state, &handling(), &env, &floor, dt);

    // The probe is the velocity's direction at a reach of `20`, cut to the box's half-height and
    // then by the same rule across: `0.75 / 4.851` more.
    let direction = before.linear_velocity.normalize();
    let up = 0.375 / (20.0 * -direction.y);
    let across = 0.75 / (20.0 * direction.x);
    let probe = direction * 20.0 * up * across;
    let segment = before.linear_velocity * dt + probe;
    let share = 1.0 - 1.0 / -segment.y;
    assert!(share <= 0.0, "this one stands clear: {share}");
    assert_eq!((moved, state.clip.run), (Vec3::ZERO, 0));

    let (mut state, floor) = falling(0.6, 40.0, 0.0);
    let moved = slowing_clip(&mut state, &handling(), &env, &floor, dt);
    let share = 1.0 - 0.6 / -segment.y;
    let back = -(probe * dt + segment * share);
    assert!((moved - back).length() < 1.0e-5, "{moved} for {back}");
    let kept = state.body.linear_velocity;
    assert!((kept.y + 40.0 * (1.0 - share)).abs() < 1.0e-3, "{kept}");
    assert!((kept.x - 10.0).abs() < 1.0e-4, "{kept}");
    assert_eq!(state.clip.run, 1);
    assert_eq!(state.body.position.y, 0.6, "the caller applies the move");
}

/// Once a craft has ridden for a tenth of a second, a shallow overshoot comes back by `(2 f)^2`
/// with what the run's first steps add.
#[test]
fn a_settled_craft_gets_part_of_a_shallow_overshoot_back() {
    let dt = 0.02;
    let env = Environment::default();
    let lift = |touching: f32, run: u32| {
        let (mut state, floor) = falling(0.6, 40.0, touching);
        state.clip.run = run;
        slowing_clip(&mut state, &handling(), &env, &floor, dt).y
    };
    let whole = lift(0.0, 5);
    // The first step of a run gives it all back whatever the craft was doing.
    assert_eq!(lift(1.0, 0), whole);
    let settled = lift(1.0, 5);
    assert!(settled > 0.0 && settled < whole, "{settled} of {whole}");
    let between = lift(1.0, 2);
    assert!(settled < between && between < whole);
    // The sixtieth step in a row is the last.
    assert!(lift(1.0, 59) > 0.0);
    assert_eq!(lift(1.0, 60), 0.0);
}

/// The two laws are the title's to choose, and Pulse's stays the default.
#[test]
fn pulse_keeps_every_triangle() {
    assert_eq!(Laws::PULSE.hull_contacts, HullContacts::EveryTriangle);
}

/// Where the momentum rides the body, a contact's spin goes through the world-axis tensor: on a craft
/// rolled a quarter turn, whose yaw axis lies level, that is another one than the body's own.
#[test]
fn a_carried_momentum_takes_a_contact_through_the_world_axis_tensor() {
    let mut nose = CollisionWorld::new();
    plane(
        &mut nose,
        Vec3::new(0.0, 0.0, -1.45),
        Vec3::Z,
        Vec3::X,
        Surface::Wall,
    );
    let inertia = Vec3::new(17.0, 24.0, 17.0);
    let spin = |momentum_rides_body: bool| {
        let mut state = ShipState {
            body: Body {
                // Rolled a quarter turn, its right side up.
                orientation: Quat::from_xyzw(0.0, 0.0, 0.5_f32.sqrt(), 0.5_f32.sqrt()),
                position: Vec3::new(0.0, 0.0, 0.0),
                linear_velocity: Vec3::new(4.0, 0.0, -20.0),
                mass: 1.0,
                inertia,
                ..Body::default()
            },
            ..ShipState::default()
        };
        let env = Environment {
            laws: Laws {
                hull_contacts: HullContacts::Nearest { shared: false },
                momentum_rides_body,
                ..Laws::PULSE
            },
            ..Environment::default()
        };
        let hit = crate::wall::resolve(&mut state, &handling(), &env, &nose);
        assert!(hit.contacts > 0);
        state.body.angular_velocity
    };
    let (world, body) = (spin(true), spin(false));
    // The body's yaw axis is the world's `x` here: the two divide the same push by `17` and `24`.
    assert!(world.y.abs() > 1.0e-4 && body.y.abs() > 1.0e-4);
    assert!(
        (world - body).length() > 0.02 * world.length(),
        "{world} and {body}"
    );
}

/// A title's own wall friction stands in for the average, and only where there is any.
#[test]
fn a_titles_wall_friction_leaves_a_floor_without_one() {
    let zone = Laws {
        wall_friction: Some(0.025),
        ..Laws::PULSE
    };
    assert_eq!(zone.contact_friction(0.035), 0.025);
    assert_eq!(zone.contact_friction(0.0), 0.0);
    assert_eq!(Laws::PULSE.contact_friction(0.035), 0.035);
}
