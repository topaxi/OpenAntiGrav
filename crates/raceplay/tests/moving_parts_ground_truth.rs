//! A disc circuit races to the same state whether or not its world has a half that moves, on a
//! race of eight craft with weapons on (`docs/physics/moving-collision.md`).
//!
//! `#[ignore]`d, needs the disc images.

use oag_core::math::{Quat, Vec3};
use oag_gameplay::PlayerInputs;
use oag_physics::collide::moving::{Keys, Part, Path, Start};
use oag_physics::{Surface, TriangleSoup};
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
