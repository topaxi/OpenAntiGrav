use oag_core::math::{Quat, Vec3, quat_from_axis_angle};

use crate::collide::moving::{Keys, Part, Path, Start};
use crate::collide::{CollisionWorld, Surface, TriangleSoup};
use crate::integrate::step;
use crate::laws::Laws;
use crate::params::{Antigrav, Dimensions, Handling, Physical};
use crate::ship::{Body, ShipControls, ShipState};
use crate::wall::{HullContacts, OpeningClip, hull_sample_points};
use crate::{Environment, Evaluated};

const TICK: f32 = 1.0 / 60.0;
/// The fastest a track file may move a part.
const FASTEST: f32 = 120.0;

/// Speeds of a part that closes on a craft.
const SQUEEZES: [f32; 12] = [
    1.0, 2.0, 3.0, 5.0, 7.5, 11.0, 17.0, 29.0, 43.0, 61.0, 97.0, FASTEST,
];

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
            shield: 100.0,
            ..Handling::ZERO.dimensions
        },
        ..Handling::ZERO
    }
}

/// The contact laws the titles differ by.
fn titles() -> [(&'static str, Laws); 4] {
    let one_sided = Laws {
        wall_one_sided: true,
        wall_steer_away: true,
        integrator_steps: 1,
        ..Laws::PULSE
    };
    let omega = Laws {
        opening_clip: OpeningClip::Slowing,
        hull_contacts: HullContacts::Nearest { shared: false },
        ..one_sided
    };
    let shared = Laws {
        hull_contacts: HullContacts::Nearest { shared: true },
        ..omega
    };
    [
        ("Pulse", Laws::PULSE),
        ("HD", one_sided),
        ("Omega", omega),
        ("2048 rules", shared),
    ]
}

/// A quad `half` wide and high about the origin, facing `-x`.
fn quad(half: f32, surface: Surface, collider: u32) -> TriangleSoup {
    TriangleSoup::new(
        vec![
            [0.0, -half, -half],
            [0.0, half, -half],
            [0.0, half, half],
            [0.0, -half, half],
        ],
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        surface,
        collider,
    )
}

fn ground() -> TriangleSoup {
    TriangleSoup::new(
        vec![
            [-900.0, 0.0, -900.0],
            [900.0, 0.0, -900.0],
            [900.0, 0.0, 900.0],
            [-900.0, 0.0, 900.0],
        ],
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        Surface::Floor,
        0,
    )
}

fn straight(turn: Quat, from: Vec3, velocity: Vec3, seconds: f32) -> Path {
    Path::new(Keys {
        at: from,
        turn,
        moves: vec![(0.0, from), (seconds, from + velocity * seconds)],
        turns: Vec::new(),
        seconds,
        repeats: false,
    })
}

struct Hit {
    world: CollisionWorld,
    craft: ShipState,
    environment: Environment,
    tick: u64,
}

impl Hit {
    fn new(laws: Laws, parts: Vec<Part>) -> Self {
        let mut world = CollisionWorld::new();
        world.push(ground());
        Self {
            world: world.with_parts(parts),
            craft: ShipState {
                body: Body {
                    position: Vec3::Y * 4.0,
                    mass: 1.0,
                    inertia: crate::forces::ship_inertia(),
                    ..Body::default()
                },
                grounded: 1.0,
                shield: 100.0,
                ..ShipState::default()
            },
            environment: Environment {
                laws,
                ..Environment::default()
            },
            tick: 0,
        }
    }

    fn step(&mut self) -> Evaluated {
        self.tick += 1;
        self.world.move_parts_to(self.tick, &[]);
        step(
            &mut self.craft,
            &ShipControls::default(),
            &handling(),
            &self.environment,
            &self.world,
            TICK,
        )
    }

    /// How far the hull's furthest sample is behind the plane through `at` that faces `normal`.
    fn behind(&self, at: Vec3, normal: Vec3) -> f32 {
        hull_sample_points(&self.craft.body, &handling())
            .iter()
            .map(|sample| (at - *sample).dot(normal))
            .fold(f32::MIN, f32::max)
    }
}

fn about_up(degrees: f32) -> Quat {
    quat_from_axis_angle(Vec3::Y, degrees.to_radians())
}

/// Every contact law, the craft standing at every angle to the wall, the wall coming on along its
/// own normal and at every slant to it, and the craft standing, fleeing and driving at it.
#[test]
fn a_wall_at_the_fastest_speed_never_goes_through_a_craft() {
    for (title, laws) in titles() {
        for nose in (0..360).step_by(15) {
            for slant in [0.0, 30.0, 60.0, 80.0, -45.0, -75.0] {
                for own in [0.0, 30.0, 200.0, -60.0, -250.0] {
                    let normal = Vec3::NEG_X;
                    let start = Vec3::X * 40.0;
                    let velocity = about_up(slant) * Vec3::NEG_X * FASTEST;
                    let path = straight(Quat::IDENTITY, start, velocity, 1.5);
                    let wall = Part::new(quad(2000.0, Surface::Wall, 0), path, Start::Clock);
                    let mut hit = Hit::new(laws, vec![wall]);
                    hit.craft.body.orientation = about_up(nose as f32);
                    hit.craft.body.linear_velocity = Vec3::X * own;
                    let what = format!("{title}, nose {nose}, slant {slant}, own {own}");
                    for tick in 1..=120u64 {
                        let caught = hit.step().wall.caught;
                        assert!(!caught, "{what}: caught in the open at tick {tick}");
                        let at = start + velocity * (tick.min(90) as f32 * TICK);
                        let behind = hit.behind(at, normal);
                        assert!(behind < 0.6, "{what}: {behind} behind at tick {tick}");
                    }
                }
            }
        }
    }
}

/// What a wall coming on at `speed` does to a craft standing across its way: the shield the hit
/// costs, in its first five ticks, then the craft's fastest speed and shield after a second of
/// being pushed.
fn struck(laws: Laws, speed: f32) -> (f32, f32, f32) {
    let start = Vec3::X * 20.0;
    let path = straight(Quat::IDENTITY, start, Vec3::NEG_X * speed, 4.0);
    let wall = Part::new(quad(2000.0, Surface::Wall, 0), path, Start::Clock);
    let mut hit = Hit::new(laws, vec![wall]);
    while hit.craft.shield == 100.0 {
        hit.step();
        assert!(hit.tick < 200, "never hit");
    }
    for _ in 0..4 {
        hit.step();
    }
    let cost = 100.0 - hit.craft.shield;
    let mut fastest = 0.0f32;
    for _ in 0..60 {
        hit.step();
        fastest = fastest.max(-hit.craft.body.linear_velocity.x);
    }
    (cost, fastest, hit.craft.shield)
}

#[test]
fn a_wall_pushes_a_standing_craft_and_costs_shield_by_its_speed() {
    for (title, laws) in titles() {
        for speed in [30.0, 60.0, 120.0] {
            let (cost, fastest, left) = struck(laws, speed);
            // Taken along, and not flung.
            let along = fastest / speed;
            assert!((0.95..1.1).contains(&along), "{title}, {speed}: {fastest}");
            let share = cost / speed;
            assert!((0.03..0.06).contains(&share), "{title}, {speed}: {cost}");
            assert!(left > 80.0, "{title}, {speed}: {left}");
        }
    }
}

/// A craft fleeing at the wall's own speed is not hurt by it, and one driving into a wall that
/// comes on pays for the two speeds together.
#[test]
fn a_hit_is_measured_by_the_speed_the_two_close_at() {
    let lost = |own: f32, wall: f32| {
        let path = straight(Quat::IDENTITY, Vec3::X * 12.0, Vec3::NEG_X * wall, 1.0);
        let part = Part::new(quad(2000.0, Surface::Wall, 0), path, Start::Clock);
        let mut hit = Hit::new(Laws::PULSE, vec![part]);
        // The nose along its way, where no grip slows it.
        hit.craft.body.orientation = about_up(-90.0);
        hit.craft.body.linear_velocity = Vec3::X * own;
        for _ in 0..40 {
            hit.step();
        }
        100.0 - hit.craft.shield
    };
    let (still, both) = (lost(80.0, 0.0), lost(40.0, 40.0));
    assert!(still > 2.0);
    assert_eq!(lost(-60.0, 60.0), 0.0, "fleeing as fast");
    assert!((both / still - 1.0).abs() < 0.25, "{both} against {still}");
}

/// A gate that shuts across a craft's way takes it by the flank and does not cut it in two.
#[test]
fn a_wall_drags_a_craft_it_slides_past() {
    let path = straight(Quat::IDENTITY, Vec3::X * 2.0, Vec3::NEG_Z * 60.0, 4.0);
    let wall = Part::new(quad(2000.0, Surface::Wall, 0), path, Start::Clock);
    let mut hit = Hit::new(Laws::PULSE, vec![wall]);
    for _ in 0..3 {
        hit.step();
    }
    assert!(
        hit.craft.body.linear_velocity.z < -0.5,
        "{}",
        hit.craft.body.linear_velocity
    );
    assert!(hit.behind(Vec3::X * 2.0, Vec3::NEG_X) < 0.6);
}

/// The floor comes up at the fastest a file allows under a craft falling at it: caught, and
/// thrown no faster than the floor goes.
#[test]
fn a_floor_that_meets_a_falling_craft_is_not_a_trampoline() {
    for (title, laws) in titles() {
        let turn = quat_from_axis_angle(Vec3::Z, -core::f32::consts::FRAC_PI_2);
        let path = straight(turn, Vec3::NEG_Y * 60.0, Vec3::Y * FASTEST, 1.5);
        let floor = Part::new(quad(2000.0, Surface::Floor, 0), path, Start::Clock);
        let mut hit = Hit::new(laws, vec![floor]);
        hit.world = CollisionWorld::new().with_parts(vec![Part::new(
            quad(2000.0, Surface::Floor, 0),
            straight(turn, Vec3::NEG_Y * 60.0, Vec3::Y * FASTEST, 1.5),
            Start::Clock,
        )]);
        hit.craft.grounded = 0.0;
        hit.craft.body.linear_velocity = Vec3::Y * -80.0;
        for tick in 1..=80u64 {
            hit.step();
            let at = Vec3::Y * (tick as f32 * TICK * FASTEST - 60.0);
            let behind = hit.behind(at, Vec3::Y);
            assert!(behind < 0.6, "{title}: {behind} through it at tick {tick}");
            let speed = hit.craft.body.linear_velocity.y;
            assert!(speed < FASTEST + 25.0, "{title}: {speed} at tick {tick}");
        }
    }
}

/// The turn that points a quad's face along `facing`, a direction in the ground's plane or up or
/// down.
fn toward(facing: Vec3) -> Quat {
    if facing.y == 0.0 {
        about_up(oag_core::math::atan2(facing.z, -facing.x).to_degrees())
    } else {
        quat_from_axis_angle(Vec3::Z, -core::f32::consts::FRAC_PI_2 * facing.y)
    }
}

/// A flat of `surface` through `at` facing `facing`, moving at `velocity` for `seconds`.
fn flat(surface: Surface, at: Vec3, facing: Vec3, velocity: Vec3, seconds: f32) -> Part {
    let path = straight(toward(facing), at, velocity, seconds);
    Part::new(quad(300.0, surface, 0), path, Start::Clock)
}

/// The same, standing still in the world.
fn stand(hit: &mut Hit, at: Vec3, facing: Vec3, parts: Vec<Part>) {
    let turn = toward(facing);
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
        .map(|[y, z]| (turn * (Vec3::new(0.0, y, z) * 300.0) + at).to_array());
    let mut world = CollisionWorld::new();
    world.push(ground());
    world.push(TriangleSoup::new(
        corners.to_vec(),
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        Surface::Wall,
        1,
    ));
    hit.world = world.with_parts(parts);
}

/// A wall comes on and there is a wall behind: the craft is called caught while it is still
/// between the two, at every speed, whatever way it stands.
#[test]
fn a_craft_between_a_wall_and_a_moving_one_is_caught_before_either_passes_it() {
    for (title, laws) in titles() {
        for speed in SQUEEZES {
            for nose in (0..180).step_by(15) {
                let mut hit = Hit::new(laws, Vec::new());
                let start = Vec3::X * 12.0;
                let seconds = 20.0 / speed;
                let part = flat(
                    Surface::Wall,
                    start,
                    Vec3::NEG_X,
                    Vec3::NEG_X * speed,
                    seconds,
                );
                stand(&mut hit, Vec3::X * -8.0, Vec3::X, vec![part]);
                hit.craft.body.orientation = about_up(nose as f32);
                let what = format!("{title}, {speed}, nose {nose}");
                let caught = (1..2500u64).find(|_| hit.step().wall.caught);
                let tick = caught.unwrap_or_else(|| panic!("{what}: never caught"));
                let gap = 20.0 - speed * tick as f32 * TICK;
                // The widest the hull can stand across the gap, and no room to spare.
                assert!(gap < 10.1, "{what}: caught with {gap} left");
                assert!(gap > 0.0, "{what}: caught with {gap} left");
                let still = hit.behind(Vec3::X * -8.0, Vec3::X);
                assert!(still < 0.1, "{what}: {still} into the wall that stands");
            }
        }
    }
}

/// The same between a lift and a ceiling, and under a gate that comes down.
#[test]
fn a_craft_is_caught_from_above_and_below() {
    for (title, laws) in titles() {
        for speed in SQUEEZES {
            let mut lift = Hit::new(laws, Vec::new());
            let (from, up) = (Vec3::Y * 0.1, Vec3::Y * speed);
            let floor = flat(Surface::Floor, from, Vec3::Y, up, 40.0 / speed);
            stand(&mut lift, Vec3::Y * 30.0, Vec3::NEG_Y, vec![floor]);
            let caught = (1..2500u64).find(|_| lift.step().wall.caught);
            assert!(
                caught.is_some(),
                "{title}, {speed}: never caught under the ceiling"
            );
            let y = lift.craft.body.position.y;
            assert!((20.0..30.0).contains(&y), "{title}, {speed}: caught at {y}");

            let down = Vec3::NEG_Y * speed;
            let gate = flat(
                Surface::Wall,
                Vec3::Y * 20.0,
                Vec3::NEG_Y,
                down,
                20.0 / speed,
            );
            let mut under = Hit::new(laws, vec![gate]);
            let caught = (1..2500u64).find(|_| under.step().wall.caught);
            assert!(
                caught.is_some(),
                "{title}, {speed}: never caught under the gate"
            );
            let y = under.craft.body.position.y;
            assert!((0.0..4.5).contains(&y), "{title}, {speed}: caught at {y}");
        }
    }
}

#[test]
fn a_craft_between_two_closing_doors_is_caught() {
    for (title, laws) in titles() {
        for speed in [20.0, FASTEST] {
            let door = |side: f32| {
                let (at, facing) = (Vec3::X * 12.0 * side, Vec3::NEG_X * side);
                flat(Surface::Wall, at, facing, facing * speed, 12.0 / speed)
            };
            let mut hit = Hit::new(laws, vec![door(1.0), door(-1.0)]);
            let caught = (1..100u64).find(|_| hit.step().wall.caught);
            let tick = caught.unwrap_or_else(|| panic!("{title}, {speed}: never caught"));
            assert!(
                24.0 - 2.0 * speed * tick as f32 * TICK > 0.0,
                "{title}, {speed}: {tick}"
            );
        }
    }
}

/// A gate that leaves room for the craft pushes it against the wall and lets it be.
#[test]
fn a_craft_with_room_left_is_not_caught() {
    for (title, laws) in titles() {
        for speed in [20.0, FASTEST] {
            let mut hit = Hit::new(laws, Vec::new());
            let start = Vec3::X * 12.0;
            // The hull is four and a half across.
            let seconds = 14.0 / speed;
            let part = flat(
                Surface::Wall,
                start,
                Vec3::NEG_X,
                Vec3::NEG_X * speed,
                seconds,
            );
            stand(&mut hit, Vec3::X * -8.0, Vec3::X, vec![part]);
            for tick in 1..=300u64 {
                let caught = hit.step().wall.caught;
                assert!(!caught, "{title}, {speed}: caught at tick {tick}");
            }
            assert!(
                hit.behind(Vec3::X * -8.0, Vec3::X) < 0.2,
                "{title}, {speed}"
            );
            assert!(
                hit.behind(Vec3::X * -2.0, Vec3::NEG_X) < 0.6,
                "{title}, {speed}"
            );
        }
    }
}

/// A wall that stands at a slant gives way to a craft pushed along it.
#[test]
fn a_craft_pushed_along_a_slanted_wall_slides_out() {
    for (title, laws) in titles() {
        for speed in [20.0, FASTEST] {
            let mut hit = Hit::new(laws, Vec::new());
            let start = Vec3::X * 12.0;
            let part = flat(
                Surface::Wall,
                start,
                Vec3::NEG_X,
                Vec3::NEG_X * speed,
                30.0 / speed,
            );
            stand(
                &mut hit,
                Vec3::X * -10.0,
                Vec3::new(1.0, 0.0, 1.0),
                vec![part],
            );
            for tick in 1..=200u64 {
                let caught = hit.step().wall.caught;
                assert!(!caught, "{title}, {speed}: caught at tick {tick}");
            }
            assert!(
                hit.craft.body.position.z > 5.0,
                "{title}: slid to {}",
                hit.craft.body.position
            );
        }
    }
}
