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
                        hit.step();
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
