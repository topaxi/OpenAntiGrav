use oag_core::math::{Quat, Vec3, quat_from_axis_angle};

use crate::collide::moving::{Keys, Part, Path, Start};
use crate::collide::{CollisionWorld, Surface, TriangleSoup};
use crate::params::{Antigrav, Dimensions, Handling, Physical};
use crate::ship::{Body, ShipControls, ShipState};
use crate::{Environment, step};

const TICK: f32 = 1.0 / 60.0;

/// Round numbers, not a craft of any game.
fn handling() -> Handling {
    Handling {
        antigrav: Antigrav {
            grip_air: 1.0,
            grip_ground: 2.0,
            landing_rebound: 2.0,
            rebound: 1.0,
            rebound_jump_time: 0.5,
            ride_height: 5.5,
        },
        physical: Physical {
            flight_gravity: 40.0,
            mass: 1.0,
            normal_gravity: 20.0,
            track_gravity: 20.0,
        },
        dimensions: Dimensions {
            width: 6.0,
            height: 3.0,
            length: 12.0,
            ..Handling::ZERO.dimensions
        },
        ..Handling::ZERO
    }
}

fn plate(half: f32) -> TriangleSoup {
    TriangleSoup::new(
        vec![
            [-half, 0.0, -half],
            [half, 0.0, -half],
            [half, 0.0, half],
            [-half, 0.0, half],
        ],
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        Surface::Floor,
        0,
    )
}

fn keys(moves: &[(f32, Vec3)], turns: &[(f32, Quat)], repeats: bool) -> Path {
    let last = |times: Vec<f32>| times.last().copied().unwrap_or_default();
    let seconds = last(moves.iter().map(|key| key.0).collect())
        .max(last(turns.iter().map(|key| key.0).collect()));
    Path::new(Keys {
        at: Vec3::ZERO,
        turn: Quat::IDENTITY,
        moves: moves.to_vec(),
        turns: turns.to_vec(),
        seconds,
        repeats,
    })
}

struct Ride {
    world: CollisionWorld,
    craft: ShipState,
    tick: u64,
}

impl Ride {
    fn new(path: Path, carries: bool, at: Vec3) -> Self {
        let part = Part::new(plate(400.0), path, Start::Clock).carrying(carries);
        Self {
            world: CollisionWorld::new().with_parts(vec![part]),
            craft: ShipState {
                body: Body {
                    position: at,
                    mass: 1.0,
                    inertia: crate::forces::ship_inertia(),
                    ..Body::default()
                },
                grounded: 1.0,
                ..ShipState::default()
            },
            tick: 0,
        }
    }

    /// One tick, and what the floor's speed under the craft changed by.
    fn step(&mut self) -> Vec3 {
        self.tick += 1;
        self.world.move_parts_to(self.tick, &[]);
        let under = self.craft.body.position;
        let _ = step(
            &mut self.craft,
            &ShipControls::default(),
            &handling(),
            &Environment::default(),
            &self.world,
            TICK,
        );
        use crate::Raycaster as _;
        self.world.motion(0, under).expect("the floor").change
    }
}

const REST: Vec3 = Vec3::new(0.0, 4.0, 0.0);

/// Sideways and back, with every change of speed a floor can make: from rest, to rest, turned
/// round.
fn sliding(speed: f32) -> Path {
    keys(
        &[
            (0.0, Vec3::ZERO),
            (3.0, Vec3::ZERO),
            (4.0, Vec3::new(speed, 0.0, speed * 0.5)),
            (5.0, Vec3::ZERO),
            (8.0, Vec3::ZERO),
        ],
        &[],
        false,
    )
}

#[test]
fn a_sliding_floor_takes_a_standing_craft_along() {
    for speed in [10.0, 100.0] {
        let mut ride = Ride::new(sliding(speed), true, REST);
        for _ in 0..3 * 60 {
            ride.step();
        }
        let before = ride.craft.body.position;
        for _ in 0..60 {
            ride.step();
        }
        let gone = ride.craft.body.position - before;
        // A tick ahead: the craft ends a tick where the floor will be on the next one.
        let along = Vec3::new(speed, 0.0, speed * 0.5) * (61.0 / 60.0);
        assert!((gone - along).length() < 0.05, "{speed}: {gone}");
        for _ in 0..3 * 60 {
            ride.step();
        }
        let back = ride.craft.body.position - before;
        assert!(back.length() < 0.2, "{speed}: back at {back}");
        assert!(ride.craft.body.linear_velocity.length() < 0.5);
    }
}

#[test]
fn a_floor_that_does_not_carry_slides_away_under_the_craft() {
    let mut ride = Ride::new(sliding(40.0), false, REST);
    for _ in 0..4 * 60 {
        ride.step();
    }
    let at = ride.craft.body.position;
    assert!(at.x.abs() < 1e-3 && at.z.abs() < 1e-3, "{at}");
}

/// The craft's speed never changes by more in a tick than the floor's does, but for what the
/// hover spring does to a craft on a floor that stands still.
#[test]
fn a_craft_s_speed_never_jumps_by_more_than_the_floor_s() {
    let bob = |speed: f32| {
        keys(
            &[
                (0.0, Vec3::ZERO),
                (2.0, Vec3::ZERO),
                (3.0, Vec3::Y * speed),
                (4.0, Vec3::ZERO),
                (6.0, Vec3::ZERO),
            ],
            &[],
            false,
        )
    };
    for (path, name) in [
        (sliding(120.0), "sliding"),
        (sliding(7.0), "sliding slowly"),
        (bob(8.0), "slow lift"),
        (bob(30.0), "lift"),
        (bob(120.0), "fast lift"),
    ] {
        let mut ride = Ride::new(path, true, REST);
        for tick in 0..6 * 60 {
            let before = ride.craft.body.linear_velocity;
            let floor = ride.step().length();
            let craft = (ride.craft.body.linear_velocity - before).length();
            // The tick's own forces on top: gravity and the spring that answers it.
            let own = craft - floor;
            assert!(
                own < 5.0,
                "{name}, tick {tick}: {craft} against the floor's {floor}"
            );
        }
    }
}

#[test]
fn a_lift_carries_a_craft_up_and_never_comes_through_it() {
    for speed in [5.0, 30.0, 120.0] {
        let mut ride = Ride::new(
            keys(
                &[
                    (0.0, Vec3::ZERO),
                    (2.0, Vec3::ZERO),
                    (4.0, Vec3::Y * speed * 2.0),
                ],
                &[],
                false,
            ),
            true,
            REST,
        );
        for tick in 1..=10 * 60u64 {
            ride.step();
            let seconds = tick as f32 * TICK;
            let floor = (seconds - 2.0).clamp(0.0, 2.0) * speed;
            let over = ride.craft.body.position.y - floor;
            assert!(over > 1.0, "{speed}: {over} over the floor at tick {tick}");
            if seconds > 2.1 && seconds < 4.0 {
                assert!(
                    over < 6.5,
                    "{speed}: {over} over the rising floor at {seconds}"
                );
            }
        }
        let rest = ride.craft.body.position.y - speed * 2.0;
        assert!(
            (2.0..6.0).contains(&rest),
            "{speed}: at rest {rest} over it"
        );
    }
}

/// Faster than gravity takes it down, the craft is left behind and falls after it.
#[test]
fn a_floor_that_drops_away_is_not_followed_down() {
    let path = keys(
        &[(0.0, Vec3::ZERO), (2.0, Vec3::ZERO), (3.0, Vec3::Y * -60.0)],
        &[],
        false,
    );
    let mut ride = Ride::new(path, true, REST);
    for _ in 0..2 * 60 {
        ride.step();
    }
    let mut flew = false;
    for _ in 0..30 {
        let before = ride.craft.body.linear_velocity.y;
        ride.step();
        // Less than what gravity alone and its share pressing the craft down do in a tick.
        assert!(ride.craft.body.linear_velocity.y > before - 2.0);
        flew |= ride.craft.grounded == 0.0;
    }
    assert!(flew, "the floor took the craft down with it");
    for _ in 0..6 * 60 {
        ride.step();
    }
    let rest = ride.craft.body.position.y + 60.0;
    assert!((2.0..6.0).contains(&rest), "back over it: {rest}");
}

#[test]
fn a_turntable_turns_the_craft_with_it() {
    let quarter = |n: f32| quat_from_axis_angle(Vec3::Y, core::f32::consts::FRAC_PI_2 * n);
    let turns = [
        (0.0, quarter(0.0)),
        (2.0, quarter(0.0)),
        (4.0, quarter(1.0)),
        (6.0, quarter(1.0)),
    ];
    let mut ride = Ride::new(keys(&[], &turns, false), true, Vec3::new(20.0, 4.0, 0.0));
    for _ in 0..6 * 60 {
        ride.step();
    }
    let body = &ride.craft.body;
    let turned = quarter(1.0) * Vec3::new(20.0, 4.0, 0.0);
    let off = body.position - turned;
    assert!(
        Vec3::new(off.x, 0.0, off.z).length() < 1.0,
        "{}",
        body.position
    );
    let nose = body.forward().dot(quarter(1.0) * Vec3::NEG_Z);
    assert!(nose > 0.99, "the nose turned with it: {nose}");
}

/// What moves is the difference of the two speeds: a craft on a floor that rises steadily hovers
/// as high as on one that stands still.
#[test]
fn the_spring_damps_against_the_floor_s_own_speed() {
    let height = |speed: f32| {
        let path = keys(
            &[(0.0, Vec3::ZERO), (10.0, Vec3::Y * speed * 10.0)],
            &[],
            false,
        );
        let mut ride = Ride::new(path, false, REST);
        for _ in 0..8 * 60 {
            ride.step();
        }
        ride.craft.body.position.y - speed * 8.0
    };
    let (still, rising) = (height(0.0), height(12.0));
    // The craft is a tick ahead of the floor.
    assert!(
        (still + 12.0 * TICK - rising).abs() < 0.05,
        "{still} against {rising}"
    );
}

/// A craft that comes onto a floor already moving is not snatched along: grip brings it to the
/// floor's speed.
#[test]
fn a_craft_that_drives_onto_a_moving_floor_is_brought_along_by_grip() {
    for (way, seconds) in [(Vec3::X, 2), (Vec3::Z, 9)] {
        let mut ride = Ride::new(
            keys(&[(0.0, Vec3::ZERO), (40.0, way * 40.0 * 20.0)], &[], false),
            true,
            REST,
        );
        ride.tick = 60;
        ride.craft.body.position += way * 20.0;
        let mut most = 0.0f32;
        for _ in 0..seconds * 60 {
            let before = ride.craft.body.linear_velocity;
            ride.step();
            most = most.max((ride.craft.body.linear_velocity - before).dot(way));
        }
        let speed = ride.craft.body.linear_velocity.dot(way);
        assert!(
            (speed - 20.0).abs() < 0.5,
            "{way}: {speed} after {seconds} s"
        );
        assert!(most < 1.0, "{way}: no jump, at most {most} in a tick");
    }
}
