use super::*;
use oag_physics::collide::{Raycaster, Surface};

fn quad(y: f32, surface: Surface, index: u32) -> TriangleSoup {
    let tilt = 0.1 * index as f32;
    TriangleSoup::new(
        vec![
            [-6.0, y - tilt, -6.0],
            [6.0, y, -6.0],
            [6.0, y + tilt, 6.0],
            [-6.0, y, 6.0],
        ],
        vec![[0, 1, 2], [0, 2, 3]],
        Vec::new(),
        surface,
        index,
    )
}

/// The world's own answer: every hit, then the nearest hoverable one.
fn asked_of_the_world(world: &CollisionWorld, ray: Ray) -> Option<Vec3> {
    let mut hits = [None; MAX_HITS];
    let found = world.raycast_all(ray, None, false, &mut hits);
    hits.into_iter()
        .flatten()
        .take(found)
        .filter(|hit| hit.surface.is_hoverable())
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .map(|hit| hit.point)
}

#[test]
fn the_patch_answers_as_the_world_does_to_the_bit() {
    let mut world = CollisionWorld::new();
    // A reset volume and a wall in front of the road, two decks at one height, one far away,
    // and more surfaces under one cast than it may report.
    let surfaces = [
        (0.9, Surface::Reset),
        (0.7, Surface::Wall),
        (0.0, Surface::Floor),
        (0.0, Surface::MagFloor),
        (-0.5, Surface::Floor),
        (-0.9, Surface::Wall),
        (0.4, Surface::MagFloor),
        (40.0, Surface::Floor),
    ];
    for (index, (y, surface)) in surfaces.into_iter().enumerate() {
        world.push(quad(y, surface, index as u32));
    }
    let bounds = Aabb::from_segment(Vec3::splat(-8.0), Vec3::splat(8.0));
    let mut patch = FloorPatch::default();
    patch.gather(&world, &bounds);
    let (mut met, mut missed) = (0, 0);
    for step in 0..400 {
        let f = step as f32;
        let at = Vec3::new(
            (f * 0.37) % 14.0 - 7.0,
            (f * 0.11) % 3.0 - 1.5,
            (f * 0.73) % 14.0 - 7.0,
        );
        let n = Vec3::new((f * 0.05).sin() * 0.4, 1.0, (f * 0.09).cos() * 0.4).normalize();
        let ray = Ray::new(at + n, -n, 3.0);
        let want = asked_of_the_world(&world, ray);
        let got = patch.nearest_floor(ray);
        assert_eq!(
            got.map(|p| p.to_array().map(f32::to_bits)),
            want.map(|p| p.to_array().map(f32::to_bits)),
            "{ray:?}"
        );
        if got.is_some() { met += 1 } else { missed += 1 }
    }
    assert!(met > 100 && missed > 20, "{met} met, {missed} missed");
}

#[test]
fn a_patch_forgets_the_last_circuit() {
    let circuit = |y| {
        let mut world = CollisionWorld::new();
        world.push(quad(y, Surface::Floor, 0));
        world
    };
    let bounds = Aabb::from_segment(Vec3::splat(-8.0), Vec3::splat(8.0));
    let ray = Ray::new(Vec3::Y, -Vec3::Y, 3.0);
    let mut patch = FloorPatch::default();
    let (first, second) = (circuit(0.0), circuit(-1.0));
    for (world, height) in [(&first, 0.0), (&second, -1.0), (&first, 0.0)] {
        patch.gather(world, &bounds);
        assert_eq!(patch.nearest_floor(ray).map(|at| at.y), Some(height));
    }
}

/// A lift under a craft is the same circuit on every tick, so the patch may keep nothing of it.
#[cfg(feature = "moving-parts")]
#[test]
fn a_patch_follows_a_floor_that_moves() {
    use oag_core::math::Quat;
    use oag_physics::collide::moving::{Keys, Part, Path, Start};

    let rising = Path::new(Keys {
        at: Vec3::ZERO,
        turn: Quat::IDENTITY,
        moves: vec![(0.0, Vec3::ZERO), (1.0, Vec3::Y * 6.0)],
        turns: Vec::new(),
        seconds: 1.0,
        repeats: false,
    });
    let mut world = CollisionWorld::new();
    world.push(quad(-3.0, Surface::Floor, 0));
    let lift = Part::new(quad(0.0, Surface::Floor, 0), rising, Start::Clock);
    let mut world = world.with_parts(vec![lift]);
    let mut patch = FloorPatch::default();
    let ray = Ray::new(Vec3::new(1.0, 7.0, 1.0), Vec3::NEG_Y, 12.0);
    let bounds = Aabb::from_segment(Vec3::splat(-12.0), Vec3::splat(12.0));
    for tick in [0, 30, 60, 10] {
        world.move_parts_to(tick, &[]);
        patch.gather(&world, &bounds);
        let got = patch.nearest_floor(ray).expect("over the lift");
        let want = asked_of_the_world(&world, ray).expect("over the lift");
        assert!((want.y - tick as f32 / 10.0).abs() < 0.001, "{want:?}");
        assert!(got.distance(want) < 0.001, "tick {tick}: {got:?} {want:?}");
    }
}
