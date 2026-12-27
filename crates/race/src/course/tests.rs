//! What the closed course loop and its distances in [`super`] are asserted to do.
//!
//! Split out of `course.rs` under the 200-line cap on inline `#[cfg(test)]`
//! modules; see `scripts/check-file-size.py`.

use super::{Course, every_point, primary_ring};
use crate::testing::square_track;
use oag_core::math::Vec3;
use oag_vex::track::{AiTrack, Junction, Path};

#[test]
fn a_two_path_ring_walks_in_travel_order() {
    let ai = square_track(2);
    assert_eq!(primary_ring(&ai), Some(vec![0, 1]));
}

#[test]
fn a_four_path_ring_walks_all_four() {
    let ai = square_track(4);
    assert_eq!(primary_ring(&ai), Some(vec![0, 1, 2, 3]));
}

#[test]
fn a_single_path_with_no_junctions_is_its_own_ring() {
    let mut ai = square_track(1);
    ai.junctions.clear();
    ai.paths[0].entry = None;
    ai.paths[0].exit = None;
    assert_eq!(primary_ring(&ai), Some(vec![0]));
}

#[test]
fn a_chain_that_never_returns_is_not_a_ring() {
    let mut ai = square_track(2);
    // Path 1's exit leads nowhere, so no walk ever comes home.
    ai.junctions[1].next[0] = None;
    assert_eq!(primary_ring(&ai), None);
}

#[test]
fn a_degenerate_self_loop_does_not_beat_the_real_ring() {
    // Four paths: 0 -> 1 -> 2 -> 0 is the circuit, and path 3's exit points
    // back at itself. Both close. Taking the first hit in file order would
    // still find the circuit here, so the test also checks the case that
    // actually bites: a self-loop on a *lower* index than the circuit.
    let mut ai = square_track(4);
    ai.junctions[2].next[0] = Some(0);
    ai.junctions[3].next[0] = Some(3);
    assert_eq!(primary_ring(&ai), Some(vec![0, 1, 2]));

    let mut ai = square_track(4);
    ai.junctions[0].next[0] = Some(0);
    ai.junctions[3].next[0] = Some(1);
    assert_eq!(
        primary_ring(&ai),
        Some(vec![1, 2, 3]),
        "the one-path self-loop at index 0 was preferred over the circuit"
    );
}

#[test]
fn an_alternate_branch_is_left_off_the_ring() {
    // Three paths: 0 and 1 are the two sides of a split, 2 is the merge.
    // Junction 0 leaves path 2 and splits to 0 (primary) and 1 (alternate);
    // junction 1 merges 0 and 1 back into 2. That is `05_Track`'s shape.
    let base = square_track(3);
    let ai = AiTrack {
        version: 1,
        paths: vec![
            Path {
                entry: Some(0),
                exit: Some(1),
                ..base.paths[0].clone()
            },
            Path {
                entry: Some(0),
                exit: Some(1),
                ..base.paths[1].clone()
            },
            Path {
                entry: Some(1),
                exit: Some(0),
                ..base.paths[2].clone()
            },
        ],
        junctions: vec![
            Junction {
                prev: [Some(2), None],
                next: [Some(0), Some(1)],
            },
            Junction {
                prev: [Some(0), Some(1)],
                next: [Some(2), None],
            },
        ],
    };

    let ring = primary_ring(&ai).expect("the primary chain closes");
    assert!(ring.contains(&0), "the primary branch is on the ring");
    assert!(ring.contains(&2), "the merge path is on the ring");
    assert!(
        !ring.contains(&1),
        "the alternate branch is a shortcut, not the line"
    );

    // And the same answer through the accessor an AI line is built from:
    // the branch the lap does not drive is not in the order it drives.
    let course = Course::from_track(&ai, None).expect("a ring");
    let order = course.path_order();
    assert!(!order.contains(&1), "path order kept the alternate branch");
    assert_eq!(
        order.len(),
        2,
        "a lap drives two of the three paths, once each: {order:?}"
    );
}

#[test]
fn the_path_order_of_a_plain_ring_is_the_file_order() {
    // The nine circuits where nothing changes: file order already is travel
    // order, so anything mapping through this gets the identity.
    let course = Course::from_track(&square_track(4), None).expect("a ring");
    assert_eq!(course.path_order(), vec![0, 1, 2, 3]);
}

#[test]
fn distance_is_non_decreasing_and_starts_at_zero() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    assert_eq!(course.progress_at(0), Some(0.0));
    assert!(course.length() > 0.0);

    let mut previous = 0.0;
    for index in 0..course.len() {
        let progress = course.progress_at(index).expect("in range");
        assert!(
            progress >= previous,
            "distance went backwards at {index}: {progress} after {previous}"
        );
        assert!(progress < course.length(), "distance reached the full lap");
        previous = progress;
    }
}

#[test]
fn the_ring_is_about_as_long_as_the_shape_it_was_built_from() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    // A 30x30 square is 120 units round. The B-spline does not pass through
    // its control points, so it cuts every corner and comes out shorter;
    // what matters is that it is the right order of magnitude and closed.
    assert!(
        (60.0..=130.0).contains(&course.length()),
        "ring length {} is not a plausible 30x30 loop",
        course.length()
    );
}

#[test]
fn the_tangent_points_toward_the_next_ring_point() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    let tangent = course.tangent(0).expect("in range");
    assert!(
        (tangent.length() - 1.0).abs() < 1e-4,
        "tangent is not unit length"
    );
    let expected = (course.position(1).unwrap() - course.position(0).unwrap()).normalize();
    assert!((tangent - expected).length() < 1e-4);
}

#[test]
fn the_tangent_wraps_at_the_last_point() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    let last = course.len() - 1;
    let tangent = course.tangent(last).expect("in range");
    let expected = (course.position(0).unwrap() - course.position(last).unwrap()).normalize();
    assert!((tangent - expected).length() < 1e-4);
}

#[test]
fn the_tangent_is_none_out_of_range() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    assert_eq!(course.tangent(course.len()), None);
}

#[test]
fn the_start_line_moves_to_the_point_nearest_the_grid_slot() {
    let ai = square_track(2);
    let plain = Course::from_track(&ai, None).expect("a ring");
    assert_eq!(plain.start_index(), 0);

    // The far corner of the square, which is nowhere near point 0.
    let moved = Course::from_track(&ai, Some(Vec3::new(30.0, 0.0, 30.0))).expect("a ring");
    assert_ne!(moved.start_index(), 0);
    assert_eq!(moved.progress_at(moved.start_index()), Some(0.0));
}

#[test]
fn locating_a_point_on_the_ring_returns_its_own_distance() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    for index in [0, 3, 11, course.len() - 1] {
        let position = course.position(index).expect("in range");
        let located = course.locate(position, None).expect("on the ring");
        assert_eq!(located.index, index);
        assert_eq!(located.progress, course.progress_at(index).unwrap());
        assert!(
            located.offset < 1e-3,
            "offset {} is not zero",
            located.offset
        );
    }
}

#[test]
fn a_segment_undoes_a_progress() {
    let course = Course::from_track(&square_track(2), Some(Vec3::ZERO)).expect("a ring");
    for index in [0, 3, 11, course.len() - 1] {
        let at = course.progress_at(index).unwrap();
        let next = course.position((index + 1) % course.len()).unwrap();
        let span = (next - course.position(index).unwrap()).length();
        for part in [0.25, 0.75] {
            let (found, along) = course.segment_at(at + span * part).unwrap();
            assert_eq!(found, index);
            assert!((along - part).abs() < 1e-2, "{along} against {part}");
        }
    }
}

#[test]
fn progress_between_ring_points_runs_on_along_the_segment() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    for index in [0, 3, 11, course.len() - 1] {
        let at = course.position(index).unwrap();
        let step = course.position((index + 1) % course.len()).unwrap() - at;
        for part in [0.0, 0.25, 0.4, 0.75, 0.9] {
            let read = course.progress_between(at + step * part, None).unwrap();
            let want = course.progress_at(index).unwrap() + step.length() * part;
            // The ring's own last segment carries on past the line.
            let off = (read - want).abs() % course.length();
            assert!(off < 1e-2, "point {index} + {part}: {read} against {want}");
        }
    }
}

#[test]
fn a_hint_finds_the_same_point_a_full_scan_does() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    for index in 0..course.len() {
        let position = course.position(index).expect("in range");
        let global = course.locate(position, None).expect("on the ring");
        let hinted = course.locate(position, Some(index)).expect("on the ring");
        assert_eq!(global.index, hinted.index, "hint disagreed at {index}");
    }
}

#[test]
fn the_window_wraps_around_the_start_of_the_table() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    let last = course.len() - 1;
    // Standing on the last point with the hint still on the first one: the
    // window has to wrap backwards to find it.
    let position = course.position(last).expect("in range");
    let located = course.locate(position, Some(0)).expect("on the ring");
    assert_eq!(located.index, last);
}

#[test]
fn a_stale_hint_far_from_the_ship_reacquires_globally() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    let target = course.len() / 2;
    let position = course.position(target).expect("in range");
    // A hint on the opposite side of the loop, well outside the window.
    let located = course.locate(position, Some(0)).expect("on the ring");
    assert_eq!(located.index, target, "the stale hint was not dropped");
}

/// A three-path ring whose fork's alternate forks again: path 2's exit splits
/// to 0 (the ring) and 3, and path 3's exit splits to 4 and 5, both of which
/// rejoin at path 1 - so every route stands in for path 0. Paths 3-5 sit
/// `stray` units above the ring.
fn nested_fork(stray: f32) -> AiTrack {
    let base = square_track(6);
    let moved = |p: &Path| Path {
        points: p
            .points
            .iter()
            .map(|pt| oag_vex::track::SplinePoint {
                pos: [pt.pos[0], pt.pos[1] + stray, pt.pos[2]],
                ..*pt
            })
            .collect(),
        ..p.clone()
    };
    let path = |from: &Path, entry: usize, exit: usize| Path {
        entry: Some(entry),
        exit: Some(exit),
        ..from.clone()
    };
    let junction = |prev: usize, next: [Option<usize>; 2]| Junction {
        prev: [Some(prev), None],
        next,
    };
    AiTrack {
        version: 1,
        paths: vec![
            path(&base.paths[0], 0, 1),
            path(&base.paths[1], 1, 2),
            path(&base.paths[2], 2, 0),
            path(&moved(&base.paths[0]), 0, 3),
            path(&moved(&base.paths[1]), 3, 4),
            path(&moved(&base.paths[1]), 3, 5),
        ],
        junctions: vec![
            junction(2, [Some(0), Some(3)]),
            junction(0, [Some(1), None]),
            junction(1, [Some(2), None]),
            junction(3, [Some(4), Some(5)]),
            junction(4, [Some(1), None]),
            junction(5, [Some(1), None]),
        ],
    }
}

#[test]
fn a_fork_inside_an_alternate_is_two_routes_with_their_own_coins() {
    let course = Course::from_track(&nested_fork(0.0), None).expect("a ring");
    assert_eq!(course.path_order(), vec![0, 1, 2]);
    let routes: Vec<(Vec<u16>, Vec<bool>)> = course
        .routes()
        .iter()
        .map(|r| (r.paths.clone(), r.choices.clone()))
        .collect();
    assert_eq!(
        routes,
        vec![
            (vec![3, 4], vec![true, false]),
            (vec![3, 5], vec![true, true])
        ],
        "one leaf per way back, primary first, each with the coins that pick it"
    );
    for route in course.routes() {
        assert_eq!(route.pre_fork, 2, "the fork is at path 2's exit");
        assert_eq!(course.path_of(route.split), Some(0));
        assert_eq!(course.path_of(route.merge), Some(1));
    }
    // Branch, the Repulser's narrower view, sees none of it: path 3 does not
    // rejoin the ring itself.
    assert!(course.branches().is_empty());
}

#[test]
fn a_craft_far_out_on_a_route_reads_progress_inside_the_span_it_replaces() {
    // Two hundred units out, far past the ring's reacquire distance.
    let course = Course::from_track(&nested_fork(200.0), None).expect("a ring");
    let route = &course.routes()[0];
    let split = course.progress_at(route.split).expect("in range");
    let merge = course.progress_at(route.merge).expect("in range");
    let before = (route.split + course.len() - 1) % course.len();
    let mut hint = Some(before);
    let mut last = split;
    for point in &route.positions {
        let located = course.locate(*point, hint).expect("located");
        assert!(
            located.offset < 1.0,
            "located on the route, not the ring: {located:?}"
        );
        assert!(
            located.progress >= last && located.progress <= merge,
            "progress {:.2} outside {last:.2}..={merge:.2}",
            located.progress
        );
        last = located.progress;
        hint = Some(located.index);
    }
}

#[test]
fn a_ring_point_carries_the_light_scale_the_spline_blends_there() {
    let mut ai = square_track(2);
    for path in &mut ai.paths {
        for point in &mut path.points {
            point.light_scale = [127, 127, 255, 255];
        }
    }
    let course = Course::from_track(&ai, None).expect("a ring");
    let scale = course.light_scale(course.len() / 2).expect("a ring point");
    assert!(scale[0] >= 120 && scale[0] <= 127, "{scale:?}");
    assert_eq!(scale[0], scale[1]);
    assert_eq!(course.light_scale(course.len()), None);

    let open = Course::from_track(&square_track(2), None).expect("a ring");
    // The original's double truncation: a blend of 255s reads 251.
    assert_eq!(open.light_scale(0).map(|s| s[0]), Some(251));
}

#[test]
fn a_craft_between_two_ring_points_reads_a_blend_of_their_light_scales() {
    let mut ai = square_track(2);
    let mut value = 255u8;
    for path in &mut ai.paths {
        for point in &mut path.points {
            point.light_scale = [value; 4];
            value = if value == 255 { 127 } else { 255 };
        }
    }
    let course = Course::from_track(&ai, None).expect("a ring");
    let index = course.len() / 2;
    let here = course.position(index).expect("a ring point");
    let next = course.position(index + 1).expect("the next ring point");
    let a = course.light_scale(index).expect("a scale")[0];
    let b = course.light_scale(index + 1).expect("a scale")[0];
    assert_ne!(a, b, "the fixture must change scale between neighbours");
    let at_point = course.light_scale_at(index, here).expect("a blend");
    assert_eq!(
        at_point[0], a,
        "on a ring point the blend is that point's own"
    );
    let halfway = course
        .light_scale_at(index, here + (next - here) * 0.5)
        .expect("a blend")[0];
    let mid = (f32::from(a) + f32::from(b)) * 0.5;
    assert!(
        (f32::from(halfway) - mid).abs() <= 1.0,
        "halfway between {a} and {b} reads {halfway}"
    );
}

#[test]
fn a_run_of_full_light_points_reads_249_to_251_by_where_the_craft_stands() {
    let course = Course::from_track(&square_track(2), None).expect("a ring");
    // The ring's own samples sit at t = 0, 1/4, 1/2, 3/4 of a segment: `Spline_AccumulateLightScale`'s
    // double truncation of three 255 points is 251 at a segment's start and 250 in the other three.
    let reads: Vec<u8> = (0..4)
        .map(|k| course.light_scale(8 + k).expect("a ring point")[0])
        .collect();
    assert_eq!(reads, [251, 250, 250, 250]);
    // A craft on the spline at t = 0.4 of an interior segment is on the stretch that reads 249, and a 255
    // light byte under 249 is `(255 * 249) >> 8`.
    let ai = square_track(2);
    let path = &ai.paths[0];
    let segment = path.points.len() / 2;
    let at = Vec3::from_array(path.sample(segment, 0.4).expect("a sample").pos);
    let index = course.locate(at, None).expect("a ring point").index;
    let scale = course.light_scale_at(index, at).expect("a blend");
    assert_eq!(scale, [249; 4]);
    assert_eq!((255 * u32::from(scale[0])) >> 8, 248);
}

/// The roots left out change no answer, down to which of two equal distances wins.
#[test]
fn the_nearest_point_is_the_one_a_scan_of_the_distances_finds() {
    let scan = |points: &[Vec3], position: Vec3| {
        let mut best: Option<(usize, f32)> = None;
        for (index, point) in points.iter().enumerate() {
            let distance = (*point - position).length();
            if best.is_none_or(|(_, previous)| distance < previous) {
                best = Some((index, distance));
            }
        }
        best.map(|(index, distance)| (index, distance.to_bits()))
    };
    let mut rng = oag_core::rng::Rng::new(11);
    let mut equal_roots = 0;
    for round in 0..20_000 {
        // On a sphere round the craft and a hair off it, so that squares differ and roots tie.
        let scale = [1e-21, 1e-3, 1.0, 300.0, 1e18][round % 5];
        let spread = [1.0, 1e-3, 1e-6, 1e-7][round % 4];
        let position = Vec3::new(rng.next_f32(), rng.next_f32(), rng.next_f32()) * scale;
        let points: Vec<Vec3> = (0..12)
            .map(|_| {
                let to =
                    Vec3::new(rng.next_f32(), rng.next_f32(), rng.next_f32()) - Vec3::splat(0.5);
                position + to.normalize() * scale * (1.0 + spread * rng.next_f32())
            })
            .collect();
        let found = super::nearest(position, points.iter().enumerate());
        assert_eq!(
            found.map(|(i, d)| (i, d.to_bits())),
            scan(&points, position)
        );
        let squares = points.iter().map(|p| (*p - position).length_squared());
        let least = squares.clone().fold(f32::INFINITY, f32::min);
        equal_roots += squares
            .filter(|s| *s != least && s.sqrt() == least.sqrt())
            .count();
    }
    assert!(equal_roots > 100, "only {equal_roots} ties of a root alone");
    let nowhere = Vec3::splat(f32::NAN);
    let found = super::nearest(nowhere, [Vec3::ONE, Vec3::ZERO].iter().enumerate());
    assert_eq!(found.map(|(i, _)| i), Some(0));
}

/// The blocks a full scan leaves out change no answer: near the road, far off it, and halfway
/// between two points, where the earlier one wins.
#[test]
fn a_full_scan_finds_what_looking_at_every_point_does() {
    let course = Course::from_track(&there_and_back(), None).expect("closes");
    assert!(course.positions.len() > 4 * Course::BLOCK);
    let mut rng = oag_core::rng::Rng::new(5);
    let mut positions: Vec<Vec3> = course
        .positions
        .windows(2)
        .map(|pair| (pair[0] + pair[1]) * 0.5)
        .collect();
    for round in 0..5_000 {
        let from = course.positions[rng.below(course.positions.len() as u32) as usize];
        let away = Vec3::new(rng.next_f32(), rng.next_f32(), rng.next_f32()) - Vec3::splat(0.5);
        positions.push(from + away * [2.0, 40.0, 900.0, 1e6][round % 4]);
    }
    positions.push(Vec3::splat(f32::NAN));
    for position in positions {
        let every = super::nearest(position, course.positions.iter().enumerate());
        let bits = |found: Option<(usize, f32)>| found.map(|(at, far)| (at, far.to_bits()));
        assert_eq!(
            bits(course.nearest_global(position)),
            bits(every),
            "{position}"
        );
    }
}

/// The points and samples left out change no answer: on the road and on a route, off them by
/// little and by much, halfway between two points where the earlier one wins, and with the hint
/// where the craft is, off to either side of it, across the start line and elsewhere on the lap.
#[test]
fn a_craft_is_found_where_looking_at_every_point_finds_it() {
    let mut rng = oag_core::rng::Rng::new(3);
    for ai in [
        there_and_back(),
        nested_fork(1.0),
        nested_fork(40.0),
        square_track(1),
    ] {
        let course = Course::from_track(&ai, None).expect("closes");
        let count = course.len();
        let routes = course.routes.iter().map(|route| &route.positions);
        let roads = std::iter::once(&course.positions).chain(routes);
        let points: Vec<Vec3> = roads
            .flat_map(|road| {
                road.iter()
                    .copied()
                    .chain(road.windows(2).map(|pair| (pair[0] + pair[1]) * 0.5))
            })
            .collect();
        let mut on_routes = 0;
        for point in points.into_iter().step_by(5) {
            let beside = every_point::locate(&course, point, 0).index;
            for away in [0.0, 3.0, 60.0, 1e4] {
                let to = Vec3::new(rng.next_f32(), rng.next_f32(), rng.next_f32());
                let position = point + (to - Vec3::splat(0.5)) * away;
                let far = rng.below(count as u32) as usize;
                let near = (beside + 150 * (count - 1) + rng.below(300) as usize) % count;
                for hint in [beside, near, far, 0, count - 1] {
                    let found = course.locate(position, Some(hint)).expect("located");
                    let every = every_point::locate(&course, position, hint);
                    let bits =
                        |at: super::Located| (at.index, at.progress.to_bits(), at.offset.to_bits());
                    assert_eq!(bits(found), bits(every), "{position} from {hint}");
                    let ring = course.nearest_within(position, hint).1;
                    on_routes += usize::from(found.offset < ring);
                }
            }
        }
        assert!(
            course.routes.is_empty() || on_routes > 100,
            "only {on_routes} fixes on a route"
        );
    }
}

/// A road out along x and back again fifteen units beside it, two thousand units each way; and
/// off the far end a second way home, out of the lap's order: down the far side, and up again a
/// unit past the road back before it joins the start.
fn there_and_back() -> AiTrack {
    let base = square_track(1);
    let road = |points: Vec<[f32; 3]>, entry: usize, exit: usize| Path {
        points: points
            .into_iter()
            .map(|pos| oag_vex::track::SplinePoint {
                pos,
                half_width_left: 10.0,
                half_width_right: 10.0,
                ..base.paths[0].points[0]
            })
            .collect(),
        entry: Some(entry),
        exit: Some(exit),
        ..base.paths[0].clone()
    };
    let run = |from: i32, to: i32, z: f32| {
        let step = (to - from).signum() * 20;
        (0..=(to - from).abs() / 20).map(move |i| [(from + i * step) as f32, 0.0, z])
    };
    let junction = |prev: usize, next: [Option<usize>; 2]| Junction {
        prev: [Some(prev), None],
        next,
    };
    AiTrack {
        version: 1,
        paths: vec![
            road(run(0, 2000, 0.0).collect(), 1, 0),
            road(run(2000, 0, 15.0).collect(), 0, 1),
            road(
                run(2000, 0, 60.0).chain(run(20, 2000, 16.0)).collect(),
                0,
                2,
            ),
        ],
        junctions: vec![
            junction(0, [Some(1), Some(2)]),
            junction(1, [Some(0), None]),
            junction(2, [Some(0), None]),
        ],
    }
}

/// The ring point of `course` nearest `position`, by its own search.
fn hint_at(course: &Course, position: Vec3) -> Option<usize> {
    course.locate(position, None).map(|located| located.index)
}

#[test]
fn a_craft_over_the_next_road_still_travels_its_own() {
    let course = Course::from_track(&there_and_back(), None).expect("a ring");
    let hint = hint_at(&course, Vec3::new(1000.0, 0.0, 0.0));
    // Nine units across: nearer the road back than the one it is flying.
    let position = Vec3::new(1000.0, 0.0, 9.0);
    let along = |hint| course.travel_direction(position, hint).expect("a road");
    assert!(along(hint).x > 0.99, "its own road: {:?}", along(hint));
    assert!(along(None).x < -0.99, "the nearest road: {:?}", along(None));
}

#[test]
fn a_route_that_passes_the_ring_out_of_turn_does_not_take_its_craft() {
    let course = Course::from_track(&there_and_back(), None).expect("a ring");
    assert_eq!(course.routes().len(), 1);
    let hint = hint_at(&course, Vec3::new(1800.0, 0.0, 14.0));
    // Nearer the second way home, which passes here at the far end of its own run.
    let position = Vec3::new(1800.0, 0.0, 15.8);
    let along = course.travel_direction(position, hint).expect("a road");
    assert!(along.x < -0.99, "{along:?}");
    let located = course.locate(position, hint).expect("located");
    let (_, route) = course
        .nearest_route_sample(position, None)
        .expect("the second way home");
    assert!(
        (route.progress - located.progress).abs() > 1000.0,
        "{located:?} {route:?}"
    );
}

#[test]
fn a_craft_on_a_route_travels_the_routes_way() {
    let course = Course::from_track(&there_and_back(), None).expect("a ring");
    let route = &course.routes()[0];
    let mut hint = Some(route.split);
    let mut against_the_ring = 0;
    for pair in route.positions.windows(2) {
        let along = course.travel_direction(pair[0], hint).expect("a road");
        let step = (pair[1] - pair[0]).normalize_or_zero();
        assert!(along.dot(step) > 0.99, "{along:?} against {step:?}");
        // The road back, which the route stands in for, runs down x all the way.
        against_the_ring += usize::from(step.x > 0.99);
        hint = course.locate(pair[0], hint).map(|located| located.index);
    }
    assert!(against_the_ring > 100, "{against_the_ring}");
}

#[test]
fn a_craft_put_back_far_from_a_route_is_found_at_once() {
    let course = Course::from_track(&there_and_back(), None).expect("a ring");
    let put_back = Vec3::new(400.0, 0.0, 0.0);
    // Last seen where the second way home leaves, which is nearer than the ring beside it.
    let hint = Some(course.routes()[0].split);
    let located = course.locate(put_back, hint).expect("located");
    assert!(located.offset < 5.0, "{located:?}");
    assert_eq!(Some(located.index), hint_at(&course, put_back));
}

#[test]
fn the_shortest_way_round_takes_the_shorter_arm_of_a_fork() {
    // The square's four sides, the second one forking into a straight chord past it.
    let base = square_track(4);
    let path = |from: &Path, entry: usize, exit: usize| Path {
        entry: Some(entry),
        exit: Some(exit),
        ..from.clone()
    };
    let chord = {
        let start = base.paths[1].points[0];
        let end = base.paths[3].points[0];
        let points: Vec<_> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                oag_vex::track::SplinePoint {
                    pos: [0, 1, 2].map(|k| start.pos[k] + (end.pos[k] - start.pos[k]) * t),
                    ..start
                }
            })
            .collect();
        Path {
            points,
            ..base.paths[1].clone()
        }
    };
    let ai = AiTrack {
        version: 1,
        paths: vec![
            path(&base.paths[0], 2, 0),
            path(&base.paths[1], 0, 1),
            path(&base.paths[2], 1, 3),
            path(&chord, 0, 3),
            path(&base.paths[3], 3, 2),
        ],
        junctions: vec![
            Junction {
                prev: [Some(0), None],
                next: [Some(1), Some(3)],
            },
            Junction {
                prev: [Some(1), None],
                next: [Some(2), None],
            },
            Junction {
                prev: [Some(4), None],
                next: [Some(0), None],
            },
            Junction {
                prev: [Some(2), Some(3)],
                next: [Some(4), None],
            },
        ],
    };
    let course = Course::from_track(&ai, None).expect("a ring");
    assert_eq!(course.routes().len(), 1, "one way past the fork");
    // Two 30-unit sides of the square for the diagonal between their far ends.
    let arm = &course.routes()[0];
    let replaced = course.distance[arm.merge] - course.distance[arm.split];
    assert!(replaced - arm.length > 10.0, "the arm cuts the corner");
    let want = course.length() - replaced + arm.length;
    let got = course.shortest_length();
    assert!((got - want).abs() < 0.01, "{got}, want {want}");
    let plain = Course::from_track(&square_track(4), None).expect("a ring");
    assert!((plain.shortest_length() - plain.length()).abs() < f32::EPSILON);
}
