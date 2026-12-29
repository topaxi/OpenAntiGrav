//! The search over the camera's path answers as a walk over every point does.

use n3ds_drive::sight::Sight;
use oag_console_pack::PathPoint;
use oag_core::math::Vec3;

fn point(position: [f32; 3], visible: u64) -> PathPoint {
    PathPoint {
        position,
        up: [0.0, 1.0, 0.0],
        visible,
    }
}

fn walked(path: &[PathPoint], place: Vec3) -> u64 {
    let far = |point: &PathPoint| Vec3::from_array(point.position).distance_squared(place);
    path.iter()
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .map_or(u64::MAX, |point| point.visible)
}

/// Red if the search and the walk part: the nearest point, the earlier of two as near.
#[test]
fn the_nearest_point_answers_and_the_earlier_of_two_as_near() {
    // A ring crossed on the x axis both ways, its first eight points doubled.
    let ring = |n: u64| {
        let turn = n as f32 * std::f32::consts::TAU / 48.0;
        [turn.cos() * 40.0, (n % 3) as f32, turn.sin() * 25.0]
    };
    let path: Vec<PathPoint> = (0..56).map(|n| point(ring(n % 48), 1 << n)).collect();
    let sight = Sight::new(&path);
    for x in -12..=12 {
        for z in -8..=8 {
            let place = Vec3::new(x as f32 * 4.0, 1.0, z as f32 * 4.0);
            assert_eq!(sight.from(place), walked(&path, place), "{place:?}");
        }
    }
    for n in 0..8 {
        assert_eq!(sight.from(Vec3::from_array(ring(n))), 1 << n);
    }
}

#[test]
fn everything_is_in_sight_without_a_path() {
    assert_eq!(Sight::new(&[]).from(Vec3::new(1.0, 2.0, 3.0)), u64::MAX);
}
