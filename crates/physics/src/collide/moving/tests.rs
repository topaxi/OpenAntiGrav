use super::*;
use crate::collide::CollisionWorld;
use oag_core::Rng;
use oag_core::math::{Quat, quat_from_axis_angle};

fn slab(surface: Surface, collider: u32, corner: impl Fn([f32; 3]) -> [f32; 3]) -> TriangleSoup {
    let corners = [
        [-4.0, 0.0, -4.0],
        [4.0, 0.0, -4.0],
        [4.0, 0.5, 4.0],
        [-4.0, 0.0, 4.0],
    ];
    TriangleSoup::new(
        corners.into_iter().map(corner).collect(),
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        surface,
        collider,
    )
}

fn own(surface: Surface) -> TriangleSoup {
    slab(surface, 0, |corner| corner)
}

/// Up `rise` in the first second, back in the second.
fn lift(rise: f32, repeats: bool) -> Path {
    Path::new(Keys {
        at: Vec3::ZERO,
        turn: Quat::IDENTITY,
        moves: vec![(0.0, Vec3::ZERO), (1.0, Vec3::Y * rise), (2.0, Vec3::ZERO)],
        turns: Vec::new(),
        seconds: 2.0,
        repeats,
    })
}

fn still(turn: Quat, at: Vec3) -> Path {
    Path::new(Keys {
        at,
        turn,
        moves: Vec::new(),
        turns: Vec::new(),
        seconds: 1.0,
        repeats: true,
    })
}

fn down(from: f32) -> Ray {
    Ray::new(Vec3::new(1.0, from, -1.0), Vec3::NEG_Y, 100.0)
}

fn speed(world: &CollisionWorld, part: u32, point: Vec3) -> Vec3 {
    world
        .motion(part, point)
        .map_or(Vec3::ZERO, |motion| motion.velocity)
}

fn height(world: &CollisionWorld) -> f32 {
    world
        .raycast(down(50.0), None, false)
        .expect("over the part")
        .point
        .y
}

/// A world with a part answers every query as one with the same triangles laid where the part
/// stands, whatever the part's place: the same triangle in the same order, a rounding apart.
#[test]
fn a_part_is_hit_where_it_stands() {
    let mut rng = Rng::new(7);
    let mut at = |span: f32| (rng.next_f32() - 0.5) * 2.0 * span;
    let mut hits = 0;
    for round in 0..200 {
        let axis = Vec3::new(at(1.0), at(1.0), at(1.0)).normalize_or_zero();
        let turn = quat_from_axis_angle(axis, at(3.0));
        let to = Vec3::new(at(300.0), at(20.0), at(300.0));
        let surfaces = [Surface::Wall, Surface::Reset];
        let place = Place::new(turn, to);
        let near = |corner| place.to_world(Vec3::from_array(corner)).to_array();
        let mut laid = CollisionWorld::new();
        let mut moved = CollisionWorld::new();
        let ground = |corner| (place.to_world(Vec3::from_array(corner)) + Vec3::Y).to_array();
        laid.push(slab(Surface::Floor, 0, ground));
        moved.push(slab(Surface::Floor, 0, ground));
        for (index, surface) in surfaces.into_iter().enumerate() {
            laid.push(slab(surface, 1 + index as u32, near));
        }
        let parts = surfaces.map(|s| Part::new(own(s), still(turn, to), Start::Clock));
        let mut moved = moved.with_parts(parts.into());
        moved.move_parts_to(round, &[]);

        for _ in 0..40 {
            let origin = to + Vec3::new(at(5.0), at(5.0), at(5.0));
            let end = to + Vec3::new(at(5.0), at(5.0), at(5.0));
            let ray = Ray::new(
                origin,
                (end - origin).normalize_or_zero(),
                (end - origin).length(),
            );
            let same = |a: Option<RaycastHit>, b: Option<RaycastHit>| {
                let (Some(a), Some(b)) = (a, b) else {
                    assert_eq!(a.is_some(), b.is_some(), "{ray:?}: {a:?} {b:?}");
                    return;
                };
                assert_eq!((a.surface, a.collider), (b.surface, b.collider));
                assert!(a.point.distance(b.point) < 0.01, "{a:?} {b:?}");
                assert!(a.normal.distance(b.normal) < 0.001, "{a:?} {b:?}");
                assert!((a.distance - b.distance).abs() < 0.01, "{a:?} {b:?}");
                let corners = |hit: RaycastHit| hit.triangle.expect("a soup names its triangle");
                for (a, b) in corners(a).into_iter().zip(corners(b)) {
                    assert!(a.distance(b) < 0.01, "{a:?} {b:?}");
                }
            };
            for reset in [false, true] {
                same(
                    moved.raycast(ray, None, reset),
                    laid.raycast(ray, None, reset),
                );
                let (mut a, mut b) = ([None; 6], [None; 6]);
                let found = moved.raycast_all(ray, None, reset, &mut a);
                assert_eq!(found, laid.raycast_all(ray, None, reset, &mut b));
                hits += found;
                let mut c = [None; 6];
                let region = moved.region(&segment(&ray));
                assert_eq!(
                    moved.raycast_all_in(&region, ray, None, reset, &mut c),
                    found
                );
                assert_eq!(a, c);
                for (a, b) in a.into_iter().zip(b) {
                    same(a, b);
                }
                let mut each = [None; 2];
                moved.raycast_each(&[ray, ray], None, reset, &mut each);
                assert_eq!(each, [moved.raycast(ray, None, reset); 2]);
            }
            same(
                moved.nearest_reset(ray, None),
                laid.nearest_reset(ray, None),
            );
            assert!(moved.nearest_reset(ray, None).is_none() || moved.reset_near(&segment(&ray)));
            assert!(moved.nearest_reset(ray, Some(2)).is_none());
        }
    }
    assert!(hits > 2000, "only {hits} hits compared");
}

/// What a replay, a rewind and another machine rest on: the way to a tick leaves nothing behind.
#[test]
fn a_place_comes_from_the_tick_alone() {
    let world = || {
        CollisionWorld::new().with_parts(vec![
            Part::new(own(Surface::Floor), lift(3.7, true), Start::Clock),
            Part::new(own(Surface::Wall), lift(-9.1, false), Start::Trigger(0)),
        ])
    };
    let starts = [Run::started(31)];
    let bits = |world: &CollisionWorld| {
        let mut out = [None; 4];
        let found = world.raycast_all(down(50.0), None, false, &mut out);
        let heights = out.map(|hit| hit.map(|hit| hit.point.to_array().map(f32::to_bits)));
        let speed = [0, 1].map(|part| speed(world, part, Vec3::ZERO).y.to_bits());
        (found, heights, speed)
    };
    let mut stepped = world();
    let mut kept = Vec::new();
    for tick in 0..400 {
        stepped.move_parts_to(tick, &starts);
        kept.push((tick, bits(&stepped), stepped.clone()));
    }
    for (tick, want, snapshot) in kept.iter().rev() {
        assert_eq!(&bits(snapshot), want, "a snapshot moved with the race");
        stepped.move_parts_to(*tick, &starts);
        assert_eq!(&bits(&stepped), want, "back at tick {tick}");
        let mut late = world();
        late.move_parts_to(*tick, &starts);
        assert_eq!(&bits(&late), want, "straight to tick {tick}");
    }
}

#[test]
fn a_repeat_is_the_first_round_to_the_bit() {
    let path = lift(3.7, true);
    for tick in 0..120 {
        assert_eq!(path.place(tick), path.place(tick + 120 * 10_000));
    }
    let once = lift(3.7, false);
    assert_eq!(once.place(120), once.place(9_999));
}

#[test]
fn a_triggered_part_stands_until_its_start() {
    let gate = Part::new(own(Surface::Floor), lift(6.0, false), Start::Trigger(1));
    let mut world = CollisionWorld::new().with_parts(vec![gate]);
    let rest = height(&world);
    world.move_parts_to(500, &[Run::started(3), Run::default()]);
    assert_eq!(height(&world), rest);
    world.move_parts_to(500, &[]);
    assert_eq!(height(&world), rest);
    world.move_parts_to(530, &[Run::default(), Run::started(500)]);
    assert!((height(&world) - rest - 3.0).abs() < 0.001);
}

/// In the tick after it turned round its speed has changed sign, and the change is all of that: a
/// craft on it is handed the whole change once.
#[test]
fn a_part_that_turns_round_says_how_much_its_speed_changed() {
    let gate = Part::new(own(Surface::Floor), lift(6.0, false), Start::Trigger(0));
    let mut world = CollisionWorld::new().with_parts(vec![gate]);
    let mut run = Run::started(10);
    run.turn(Way::Back, 40, 120);
    let mut changes = Vec::new();
    for tick in 41..75 {
        world.move_parts_to(tick, &[run]);
        let motion = world.motion(0, Vec3::ZERO).expect("it moves");
        changes.push((motion.velocity.y, motion.change.y));
    }
    let near = |(v, c): (f32, f32), want: (f32, f32)| {
        assert!(
            (v - want.0).abs() < 0.01 && (c - want.1).abs() < 0.01,
            "{v} {c}, not {want:?}"
        );
    };
    near(changes[0], (-6.0, -12.0));
    near(changes[1], (-6.0, 0.0));
    near(changes[29], (-6.0, 0.0));
    near(changes[30], (0.0, 6.0));
    near(changes[31], (0.0, 0.0));
}

#[test]
fn a_part_reports_its_speed_where_it_is_asked() {
    let half_turn = Quat::from_xyzw(0.0, 1.0, 0.0, 0.0);
    let door = Path::new(Keys {
        at: Vec3::new(10.0, 0.0, 0.0),
        turn: Quat::IDENTITY,
        moves: Vec::new(),
        turns: vec![(0.0, Quat::IDENTITY), (2.0, half_turn)],
        seconds: 2.0,
        repeats: false,
    });
    let mut world = CollisionWorld::new();
    world.push(own(Surface::Floor));
    let mut world = world.with_parts(vec![
        Part::new(own(Surface::Floor), lift(6.0, true), Start::Clock),
        Part::new(own(Surface::Wall), door, Start::Clock),
    ]);
    world.move_parts_to(30, &[]);
    let up = speed(&world, 1, Vec3::ZERO);
    assert!((up - Vec3::Y * 6.0).length() < 0.001, "{up:?}");
    let hinge = speed(&world, 2, Vec3::new(10.0, 0.0, 0.0));
    assert!(hinge.length() < 0.001, "{hinge:?}");
    let near = speed(&world, 2, Vec3::new(12.0, 0.0, 0.0)).length();
    let far = speed(&world, 2, Vec3::new(14.0, 0.0, 0.0)).length();
    assert!(
        near > 1.0 && (far - near * 2.0).abs() < 0.01,
        "{near} {far}"
    );
    assert_eq!(
        speed(&world, 0, Vec3::ZERO),
        Vec3::ZERO,
        "the ground stands"
    );
    world.move_parts_to(0, &[]);
    assert_eq!(speed(&world, 1, Vec3::ZERO), Vec3::ZERO);
}

#[test]
fn a_tie_between_ground_and_part_goes_where_the_titles_order_says() {
    for (tie, want) in [(Tie::FirstCollider, 0), (Tie::LastCollider, 1)] {
        let mut world = CollisionWorld::new();
        world.push(own(Surface::Floor));
        let part = Part::new(own(Surface::Floor), lift(6.0, true), Start::Clock);
        let world = world.with_tie(tie).with_parts(vec![part]);
        let hit = world.raycast(down(5.0), None, false).expect("both are hit");
        assert_eq!(hit.collider, want, "{tie:?}");
    }
}

#[test]
fn a_part_that_is_nowhere_near_hands_out_no_triangle() {
    let part = Part::new(own(Surface::Floor), lift(20.0, true), Start::Clock);
    let mut world = CollisionWorld::new().with_parts(vec![part]);
    let around = |y: f32| Aabb::from_segment(Vec3::splat(y - 1.0), Vec3::splat(y + 1.0));
    let count = |world: &CollisionWorld, bounds| {
        let mut count = 0;
        world.moving_triangles(&bounds, |_, _| count += 1);
        count
    };
    assert_eq!(count(&world, around(0.0)), 2);
    world.move_parts_to(60, &[]);
    assert_eq!(count(&world, around(0.0)), 0);
}
