use super::*;
use oag_core::rng::Rng;

fn point() -> SplinePoint {
    SplinePoint {
        pos: [0.0; 3],
        tangent: [0.0, 0.0, 1.0],
        down: [0.0, -1.0, 0.0],
        lateral: [1.0, 0.0, 0.0],
        progress: 0.0,
        half_width_left: 1.0,
        half_width_right: 1.0,
        ai_bound_left: 1.0,
        ai_bound_right: 1.0,
        racing_line: 0.0,
        section_id: 0,
        flags: 0,
        light_scale: [0xff; 4],
        unk_0x5c: None,
        unk_0x5d: None,
        unk_0x66: None,
        cage: [0; 8],
    }
}

/// `past` only ever refuses what `over` refuses, on level, banked and skewed points
/// alike, out to the very edges; and it does refuse most of a circuit.
#[test]
fn no_place_on_the_road_is_past_it() {
    let mut rng = Rng::new(7);
    let mut within = |reach: f32| (rng.next_f32() * 2.0 - 1.0) * reach;
    let (mut on, mut far_off) = (0, 0);
    for _ in 0..200_000 {
        let mut point = SplinePoint {
            half_width_left: 12.0 + within(12.0),
            half_width_right: 12.0 + within(12.0),
            ..point()
        };
        point.lateral = [within(1.0), within(1.0), within(1.0)];
        point.tangent = [within(1.0), within(1.0), within(1.0)];
        let lateral = Vec3::from_array(point.lateral).normalize_or_zero();
        let tangent = Vec3::from_array(point.tangent).normalize_or_zero();
        let up = lateral.cross(tangent).normalize_or_zero();
        // Out to a little past every limit, where the two could disagree, and far off.
        let far = if within(1.0) > 0.5 { 10.0 } else { 1.05 };
        let away = lateral * within((24.0 + EDGE) * far)
            + tangent * within(ALONG * far)
            + up * within(HEIGHT * far);
        let taken = over(&point, away);
        on += u32::from(taken);
        far_off += u32::from(past(away, longest(&point)));
        assert!(
            !(taken && past(away, longest(&point))),
            "{away} from {point:?}"
        );
    }
    assert!(!past(Vec3::X * f32::NAN, 1.0));
    assert!(on > 10_000, "{on} places on the road");
    assert!(far_off > 10_000, "{far_off} places past it");
}

/// Asked in blocks, a path answers as it does with every one of its points asked: on a road that
/// winds and climbs, for places near it and far from it, and for no path at all.
#[test]
fn a_road_in_blocks_answers_as_all_its_points() {
    let mut rng = Rng::new(11);
    let points: Vec<SplinePoint> = (0..203_u8)
        .map(|at| {
            let turn = f32::from(at) * 0.11;
            let mut made = point();
            made.pos = [turn.cos() * 160.0, f32::from(at) * 0.4, turn.sin() * 90.0];
            made.tangent = [-turn.sin(), 0.1, turn.cos()];
            made.lateral = [turn.cos(), 0.0, turn.sin()];
            made.half_width_left = 6.0 + f32::from(at % 9);
            made.half_width_right = 6.0 + f32::from(at % 7);
            made
        })
        .collect();
    let path = Path {
        points,
        max_spacing: 20.0,
        entry: None,
        exit: None,
    };
    let roads = Roads::of(std::slice::from_ref(&path));
    let (mut on, mut off) = (0, 0);
    for _ in 0..20_000 {
        let mut within = |reach: f32| (rng.next_f32() * 2.0 - 1.0) * reach;
        let position = Vec3::new(within(220.0), 40.0 + within(90.0), within(140.0));
        let all = path.points.iter().any(|p| over(p, position - lifted(p)));
        assert_eq!(roads.hold(0, &path.points, position), all, "{position}");
        on += u32::from(all);
        off += u32::from(!all);
    }
    assert!(on > 1_000 && off > 1_000, "{on} on the road, {off} off it");
}
