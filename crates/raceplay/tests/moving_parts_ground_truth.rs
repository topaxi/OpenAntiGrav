//! The moving half of a world against the games' own data (`docs/physics/moving-collision.md`): a
//! disc circuit races to the same state whether or not its world has one, and no craft of any
//! class lets a wall through.
//!
//! `#[ignore]`d, needs the disc images.

use oag_core::math::{Quat, Vec3};
use oag_gameplay::PlayerInputs;
use oag_physics::collide::moving::{Keys, Part, Path, Start};
use oag_physics::{CollisionWorld, Surface, TriangleSoup};
use oag_raceplay::{Options, Race, ViewSetup};

const TICKS: usize = 1500;

/// A floor turned and set down far from every circuit.
fn far_away() -> Part {
    let soup = TriangleSoup::new(
        vec![[-9.0, 0.0, -9.0], [9.0, 0.0, -9.0], [0.0, 0.0, 9.0]],
        vec![[0, 2, 1]],
        Vec::new(),
        Surface::Floor,
        0,
    );
    let path = Path::new(Keys {
        at: Vec3::splat(50_000.0),
        turn: Quat::from_xyzw(0.0, 0.6, 0.0, 0.8),
        moves: Vec::new(),
        turns: Vec::new(),
        seconds: 1.0,
        repeats: true,
    });
    Part::new(soup, path, Start::Clock)
}

fn hashes(source: &str, parts: Vec<Part>) -> Vec<u64> {
    let mut loaded = oag_raceplay::load_sim(&Options {
        source: source.to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        weapons_override: Some(true),
        seed: Some(1),
        ..Options::default()
    })
    .expect("loading the race");
    loaded.setup.collision = loaded.setup.collision.with_parts(parts);
    let mut race = Race::start(loaded.setup, ViewSetup::headless(), loaded.modules);
    race.core.sim.set_autopilot(true);
    (0..TICKS)
        .map(|_| {
            race.tick_sim_only(&PlayerInputs::none());
            race.core.sim.state_hash()
        })
        .collect()
}

fn races_the_same(image: &str) {
    let Some(image) = oag_testdata::image(image) else {
        return;
    };
    let source = image.display().to_string();
    let still = hashes(&source, Vec::new());
    let moving = hashes(&source, vec![far_away()]);
    let apart = still.iter().zip(&moving).position(|(a, b)| a != b);
    assert_eq!(apart, None, "the first tick whose state differs");
}

#[test]
#[ignore = "needs data/images/"]
fn a_part_out_of_reach_leaves_a_pulse_race_as_it_was() {
    races_the_same("pulse-psp-eu.chd");
}

/// HD keeps the last collider of a tie, the other of the two orders.
#[test]
#[ignore = "needs data/images/"]
fn a_part_out_of_reach_leaves_an_hd_race_as_it_was() {
    races_the_same("hdfury-ps3-eu-dec.iso");
}

/// A square facing up its own `y`, `half` to each side.
fn square(half: f32, surface: Surface) -> TriangleSoup {
    TriangleSoup::new(
        vec![
            [-half, 0.0, -half],
            [half, 0.0, -half],
            [half, 0.0, half],
            [-half, 0.0, half],
        ],
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        surface,
        0,
    )
}

/// The fastest a track file may move a part.
const FASTEST: f32 = 120.0;

/// Every craft of a field, with its own handling, hull and force laws, standing and at speed, is
/// met by a wall at the fastest speed there is, head-on and at a slant.
fn no_wall_goes_through(source: &str, class: &str) {
    let loaded = oag_raceplay::load_sim(&Options {
        source: source.to_string(),
        class: class.to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        ..Options::default()
    })
    .expect("loading the race");
    let race = Race::start(loaded.setup, ViewSetup::headless(), loaded.modules);
    let mut environment = race.core.sim.step_environment();
    environment.track_sample = None;
    environment.track_sample_next = None;
    let upright = Quat::from_xyzw(0.0, 0.0, 0.0, 1.0);
    // The square's `y` turned to `-x`.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let facing = Quat::from_xyzw(0.0, 0.0, half, half);
    let mut hits = 0;
    for ship in race.core.sim.world.ships.iter().take(8) {
        for nose in (0..8).map(|n| oag_core::math::quat_from_axis_angle(Vec3::Y, n as f32 * 0.7)) {
            // Along the wall's own normal, and up to eighty degrees off it.
            for way in [(1.0, 0.0), (0.8, 0.6), (0.174, 0.985), (0.5, -0.866)] {
                for own in [0.0, 60.0, 250.0, -60.0] {
                    let velocity = Vec3::new(-way.0, 0.0, way.1) * FASTEST;
                    let start = Vec3::X * 15.0;
                    let mut world = CollisionWorld::new();
                    world.push(square(2000.0, Surface::Floor));
                    let mut world = world.with_parts(vec![Part::new(
                        square(3000.0, Surface::Wall),
                        Path::new(Keys {
                            at: start,
                            turn: facing,
                            moves: vec![(0.0, start), (2.0, start + velocity * 2.0)],
                            turns: Vec::new(),
                            seconds: 2.0,
                            repeats: false,
                        }),
                        Start::Clock,
                    )]);
                    let mut craft = ship.physics;
                    craft.body.position = Vec3::Y * 4.0;
                    craft.body.orientation = nose * upright;
                    craft.body.linear_velocity = Vec3::X * own;
                    craft.body.angular_velocity = Vec3::ZERO;
                    craft.on_grid = false;
                    let shield = craft.shield;
                    for tick in 1..=90u64 {
                        world.move_parts_to(tick, &[]);
                        let stepped = oag_physics::step(
                            &mut craft,
                            &oag_physics::ShipControls::default(),
                            &ship.handling,
                            &environment,
                            &world,
                            1.0 / 60.0,
                        );
                        assert!(!stepped.wall.caught, "{class}: caught in the open");
                        let wall = start.x + velocity.x * tick as f32 / 60.0;
                        let samples =
                            oag_physics::wall::hull_sample_points(&craft.body, &ship.handling);
                        let through = samples
                            .iter()
                            .map(|at| at.x - wall)
                            .fold(f32::MIN, f32::max);
                        assert!(
                            through < 0.6,
                            "{class}, {way:?}, own {own}: {through} through at tick {tick}"
                        );
                    }
                    hits += usize::from(craft.shield < shield);
                }
            }
        }
    }
    assert!(hits > 500, "{class}: the walls hit, {hits} times");
}

fn no_wall_goes_through_a_craft_of(source: Option<std::path::PathBuf>) {
    let Some(source) = source else {
        return;
    };
    for class in ["VENOM", "FLASH", "RAPIER", "PHANTOM"] {
        no_wall_goes_through(&source.display().to_string(), class);
    }
}

#[test]
#[ignore = "needs data/images/"]
fn no_wall_goes_through_a_pulse_craft_of_any_class() {
    no_wall_goes_through_a_craft_of(oag_testdata::image("pulse-psp-eu.chd"));
}

#[test]
#[ignore = "needs data/images/"]
fn no_wall_goes_through_a_pure_craft_of_any_class() {
    no_wall_goes_through_a_craft_of(oag_testdata::image("pure-psp-eu.chd"));
}

#[test]
#[ignore = "needs data/images/"]
fn no_wall_goes_through_an_hd_craft_of_any_class() {
    no_wall_goes_through_a_craft_of(oag_testdata::image("hdfury-ps3-eu-dec.iso"));
}

#[test]
#[ignore = "needs data/images/"]
fn no_wall_goes_through_an_omega_craft_of_any_class() {
    no_wall_goes_through_a_craft_of(oag_testdata::image("omega-ps4-eu.pkg"));
}

#[test]
#[ignore = "needs the decrypted 2048 package in data/extracted/vita/"]
fn no_wall_goes_through_a_2048_craft_of_any_class() {
    no_wall_goes_through_a_craft_of(oag_testdata::exact("data/extracted/vita/PCSF00007"));
}
