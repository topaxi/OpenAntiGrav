//! What the collision query surface in [`super`] is asserted to do. Split out of `collide.rs` under the
//! 200-line cap on inline `#[cfg(test)]` modules (`scripts/check-file-size.py`).

use super::*;

/// A single triangle in the `y = height` plane, wound so its normal is `+Y` under this crate's
/// assumption, large enough that a probe near the origin is well inside it.
fn floor(height: f32, surface: Surface, collider: u32) -> TriangleSoup {
    TriangleSoup::new(
        vec![
            [-100.0, height, -100.0],
            [-100.0, height, 100.0],
            [100.0, height, 0.0],
        ],
        vec![[0, 1, 2]],
        Vec::new(),
        surface,
        collider,
    )
}

#[test]
fn a_downward_ray_hits_a_floor_below_it() {
    let soup = floor(0.0, Surface::Floor, 0);
    let hit = soup
        .raycast(
            Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 20.0),
            None,
            false,
        )
        .expect("a ray straight down from above a floor hits it");

    assert_eq!(hit.point.y, 0.0);
    assert_eq!(hit.distance, 10.0);
    assert_eq!(hit.surface, Surface::Floor);
    assert_eq!(hit.collider, 0);
}

/// A circuit's fingerprint is taken from this text, before or after anybody asked the collider.
#[test]
fn a_colliders_text_is_the_same_before_and_after_a_query() {
    let soup = floor(0.0, Surface::Floor, 0);
    let before = format!("{soup:?}");
    let ray = Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 20.0);
    assert!(soup.raycast(ray, None, false).is_some());
    assert_eq!(format!("{soup:?}"), before);
}

/// The winding convention this crate assumes, as a test because the parser that will feed it is
/// written separately and the track data's handedness is not established.
#[test]
fn a_counter_clockwise_floor_seen_from_above_reports_an_upward_normal() {
    let soup = floor(0.0, Surface::Floor, 0);
    let hit = soup
        .raycast(
            Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_Y, 10.0),
            None,
            false,
        )
        .expect("hit");

    assert!(hit.normal.y > 0.0, "normal was {:?}", hit.normal);
    assert!((hit.normal.length() - 1.0).abs() < 1e-6);
}

#[test]
fn a_ray_that_stops_short_of_the_floor_misses() {
    let soup = floor(0.0, Surface::Floor, 0);
    assert_eq!(
        soup.raycast(
            Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 5.0),
            None,
            false
        ),
        None
    );
}

/// The one degenerate case the force law will actually meet, because a probe
/// can settle arbitrarily close to the surface it is pushing off.
#[test]
fn a_segment_lying_in_the_triangles_plane_misses_rather_than_returning_nan() {
    let soup = floor(0.0, Surface::Floor, 0);
    let hit = soup.raycast(
        Ray::new(Vec3::new(-10.0, 0.0, 0.0), Vec3::X, 20.0),
        None,
        false,
    );
    assert_eq!(hit, None);
}

#[test]
fn a_segment_with_an_endpoint_exactly_on_the_plane_misses() {
    // Starting on the plane and heading away, and starting above and ending
    // exactly on it, are both a strict-sign-change miss.
    assert_eq!(
        segment_triangle(
            Vec3::ZERO,
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(-1.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 0.0),
        ),
        None
    );
    assert_eq!(
        segment_triangle(
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::ZERO,
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(-1.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 0.0),
        ),
        None
    );
}

#[test]
fn a_zero_length_segment_misses_everything() {
    let soup = floor(0.0, Surface::Floor, 0);
    assert_eq!(
        soup.raycast(Ray::new(Vec3::ZERO, Vec3::NEG_Y, 0.0), None, false),
        None
    );
}

#[test]
fn a_zero_area_triangle_misses_rather_than_dividing_by_zero() {
    let hit = segment_triangle(
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, -1.0, 0.0),
        Vec3::ZERO,
        Vec3::ZERO,
        Vec3::ZERO,
    );
    assert_eq!(hit, None);
}

#[test]
fn a_ray_outside_the_triangles_edges_misses() {
    let soup = floor(0.0, Surface::Floor, 0);
    assert_eq!(
        soup.raycast(
            Ray::new(Vec3::new(1000.0, 10.0, 0.0), Vec3::NEG_Y, 20.0),
            None,
            false
        ),
        None
    );
}

#[test]
fn triangles_with_out_of_range_indices_are_dropped_at_construction() {
    let soup = TriangleSoup::new(
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        vec![[0, 1, 2], [0, 1, 7]],
        Vec::new(),
        Surface::Floor,
        0,
    );
    assert_eq!(soup.triangle_count(), 1);
}

#[test]
fn a_mesh_without_chunk_three_reports_a_vertex_scalar_of_one() {
    let soup = floor(0.0, Surface::Floor, 0);
    let hit = soup
        .raycast(
            Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_Y, 10.0),
            None,
            false,
        )
        .expect("hit");
    assert_eq!(hit.vertex_scalar, 1.0);
}

#[test]
fn a_mesh_with_chunk_three_reports_the_mean_of_three_vertices() {
    let soup = TriangleSoup::new(
        vec![[-1.0, 0.0, -1.0], [-1.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
        vec![[0, 1, 2]],
        vec![0.0, 3.0, 6.0],
        Surface::Floor,
        0,
    );
    let hit = soup
        .raycast(
            Ray::new(Vec3::new(-0.5, 5.0, 0.0), Vec3::NEG_Y, 10.0),
            None,
            false,
        )
        .expect("hit");
    assert_eq!(hit.vertex_scalar, 3.0);
}

#[test]
fn a_query_skips_the_collider_it_is_told_to_skip() {
    let soup = floor(0.0, Surface::Floor, 7);
    let ray = Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 20.0);
    assert!(soup.raycast(ray, None, false).is_some());
    assert_eq!(soup.raycast(ray, Some(7), false), None);
    assert!(soup.raycast(ray, Some(6), false).is_some());
}

#[test]
fn a_query_skips_reset_colliders_unless_asked_for_them() {
    let soup = floor(0.0, Surface::Reset, 0);
    let ray = Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 20.0);
    assert_eq!(soup.raycast(ray, None, false), None);
    assert!(soup.raycast(ray, None, true).is_some());
}

#[test]
fn a_world_returns_the_nearest_of_several_colliders() {
    let mut world = CollisionWorld::new();
    world.push(floor(0.0, Surface::Floor, 0));
    world.push(floor(4.0, Surface::Floor, 1));
    world.push(floor(-4.0, Surface::Floor, 2));

    let hit = world
        .raycast(
            Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 30.0),
            None,
            false,
        )
        .expect("hit");
    assert_eq!(hit.collider, 1);
    assert_eq!(hit.point.y, 4.0);
}

#[test]
fn a_world_query_can_skip_the_nearest_collider() {
    let mut world = CollisionWorld::new();
    world.push(floor(0.0, Surface::Floor, 0));
    world.push(floor(4.0, Surface::Floor, 1));

    let hit = world
        .raycast(
            Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 30.0),
            Some(1),
            false,
        )
        .expect("hit");
    assert_eq!(hit.collider, 0);
}

#[test]
fn an_empty_world_misses() {
    let world = CollisionWorld::new();
    assert_eq!(
        world.raycast(Ray::new(Vec3::ZERO, Vec3::NEG_Y, 10.0), None, false),
        None
    );
}

#[test]
fn a_mesh_with_no_vertices_has_a_box_that_overlaps_nothing() {
    let soup = TriangleSoup::new(Vec::new(), Vec::new(), Vec::new(), Surface::Floor, 0);
    assert!(
        !soup
            .bounds()
            .overlaps(&Aabb::from_segment(Vec3::ZERO, Vec3::ONE))
    );
    assert_eq!(
        soup.raycast(Ray::new(Vec3::ZERO, Vec3::NEG_Y, 10.0), None, false),
        None
    );
}

#[test]
fn mag_floor_is_hoverable_and_wall_is_not() {
    assert!(Surface::Floor.is_hoverable());
    assert!(Surface::MagFloor.is_hoverable());
    assert!(!Surface::Wall.is_hoverable());
    assert!(!Surface::Reset.is_hoverable());
}

/// The linear scan the broadphase replaced, kept as the definition of the answer: every
/// triangle in index order, the per-triangle box reject, then the narrowphase.
fn scan(soup: &TriangleSoup, ray: Ray) -> Vec<(usize, RaycastHit)> {
    let (p0, p1) = (ray.origin, ray.end());
    let segment = Aabb::from_segment(p0, p1);
    let mut hits = Vec::new();
    for index in 0..soup.triangle_count() {
        let [a, b, c] = soup.triangle(index).expect("in range");
        let mut tri_box = Aabb::EMPTY;
        for corner in [a, b, c] {
            tri_box.expand(corner);
        }
        if !segment.overlaps(&tri_box) {
            continue;
        }
        if let Some(hit) = segment_triangle(p0, p1, a, b, c) {
            hits.push((
                index,
                RaycastHit {
                    point: p0 + (p1 - p0) * hit.t,
                    normal: hit.normal.normalize_or_zero(),
                    distance: hit.t * ray.length,
                    surface: soup.surface(),
                    vertex_scalar: soup.triangle_scalar(soup.triangles[index]),
                    collider: soup.collider(),
                    triangle: Some([a, b, c]),
                },
            ));
        }
    }
    hits
}

/// The broadphase changes which triangles are visited and nothing about what is reported:
/// nearest hit, the ascending-index list, and the cut-off when the output is short, all
/// bit-equal to the linear scan on a soup with coplanar overlaps and shared edges.
#[test]
fn the_broadphase_answers_exactly_as_the_linear_scan_does() {
    let mut rng = oag_core::rng::Rng::new(7);
    let mut at = |scale: f32| (rng.next_f32() - 0.5) * scale;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for cell in 0..300u32 {
        let base = [at(60.0), at(8.0), at(60.0)];
        for _ in 0..3 {
            vertices.push([base[0] + at(6.0), base[1] + at(1.0), base[2] + at(6.0)]);
        }
        triangles.push([cell * 3, cell * 3 + 1, cell * 3 + 2]);
        // The same triangle again: two coplanar hits report twice.
        if cell % 17 == 0 {
            triangles.push([cell * 3, cell * 3 + 1, cell * 3 + 2]);
        }
    }
    let soup = TriangleSoup::new(vertices, triangles, vec![0.5; 900], Surface::Wall, 3);

    let mut compared = 0;
    for _ in 0..2000 {
        let origin = Vec3::new(at(60.0), at(10.0) + 4.0, at(60.0));
        let direction = Vec3::new(at(2.0), at(2.0) - 1.0, at(2.0)).normalize_or_zero();
        let ray = Ray::new(origin, direction, 3.0 + at(2.0).abs() * 10.0);
        let expected = scan(&soup, ray);

        let nearest = soup.raycast(ray, None, false);
        let first = expected
            .iter()
            .fold(None, |best: Option<&RaycastHit>, (_, hit)| match best {
                Some(b) if hit.distance >= b.distance => best,
                _ => Some(hit),
            });
        assert_eq!(nearest.as_ref(), first);

        for room in [1, 2, 8] {
            let mut out = vec![None; room];
            let found = soup.raycast_all(ray, None, false, &mut out);
            assert_eq!(found, expected.len().min(room));
            for (got, (_, want)) in out.iter().zip(&expected).take(found) {
                assert_eq!(got.as_ref(), Some(want));
            }
        }
        compared += usize::from(!expected.is_empty());
    }
    assert!(compared > 100, "only {compared} rays hit anything");
}

/// A batch's one walk answers each ray as its own walk would, on the same world, whether the
/// output has room or runs out, and on a skipped collider.
#[test]
fn a_region_answers_each_ray_as_its_own_walk_does() {
    let mut rng = oag_core::rng::Rng::new(11);
    let mut at = |scale: f32| (rng.next_f32() - 0.5) * scale;
    let mut world = CollisionWorld::new();
    for collider in 0..3u32 {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for cell in 0..200u32 {
            let base = [at(40.0), at(6.0), at(40.0)];
            for _ in 0..3 {
                vertices.push([base[0] + at(6.0), base[1] + at(2.0), base[2] + at(6.0)]);
            }
            triangles.push([cell * 3, cell * 3 + 1, cell * 3 + 2]);
        }
        world.push(TriangleSoup::new(
            vertices,
            triangles,
            Vec::new(),
            Surface::Wall,
            collider,
        ));
    }

    let mut compared = 0;
    for batch in 0..500 {
        let centre = Vec3::new(at(40.0), at(6.0), at(40.0));
        let rays: Vec<Ray> = (0..10)
            .map(|_| {
                let direction = Vec3::new(at(2.0), at(2.0), at(2.0)).normalize_or_zero();
                Ray::new(centre, direction, at(2.0).abs() * 4.0)
            })
            .collect();
        let mut bounds = Aabb::EMPTY;
        for ray in &rays {
            bounds.expand(ray.origin);
            bounds.expand(ray.end());
        }
        let region = world.region(&bounds);
        let skip = (batch % 4 == 0).then_some(1);
        for ray in rays {
            for room in [1, 2, 64] {
                let (mut own, mut batched) = (vec![None; room], vec![None; room]);
                let want = world.raycast_all(ray, skip, false, &mut own);
                let got = world.raycast_all_in(&region, ray, skip, false, &mut batched);
                assert_eq!((got, &batched), (want, &own));
                compared += want;
            }
        }
    }
    assert!(compared > 500, "only {compared} hits compared");
}

/// The world's nearest hit, folded over the walk in whatever order it visits, is the scan's
/// to the bit, under either [`Tie`]: on colliders that repeat each other's triangles (equal
/// distances across colliders), coplanar repeats inside one collider (equal `t`, the lower triangle),
/// shared edges, a skipped collider, the reset class asked for and not, and a zero-length ray.
#[test]
fn the_folded_nearest_hit_is_the_ascending_scans() {
    let mut rng = oag_core::rng::Rng::new(23);
    let mut at = |scale: f32| (rng.next_f32() - 0.5) * scale;
    let mut cells = Vec::new();
    for _ in 0..150 {
        let base = [at(40.0), at(6.0), at(40.0)];
        let corners: Vec<[f32; 3]> = (0..3)
            .map(|_| [base[0] + at(6.0), base[1] + at(2.0), base[2] + at(6.0)])
            .collect();
        cells.push(corners);
    }
    let mut world = CollisionWorld::new();
    for collider in 0..5u32 {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for (cell, corners) in cells.iter().enumerate() {
            // Colliders 0 and 3 hold the same cells, 1 and 4 every other one: ties across
            // colliders. Each cell's fan shares its edges.
            if collider % 3 != (cell % 3) as u32 && collider % 3 != 0 {
                continue;
            }
            let first = vertices.len() as u32;
            vertices.extend_from_slice(corners);
            vertices.push([corners[0][0] + 1.0, corners[0][1], corners[0][2] - 2.0]);
            triangles.push([first, first + 1, first + 2]);
            triangles.push([first, first + 2, first + 3]);
            if cell % 7 == 0 {
                triangles.push([first, first + 1, first + 2]);
            }
        }
        let surface = if collider == 2 {
            Surface::Reset
        } else {
            Surface::Wall
        };
        world.push(TriangleSoup::new(
            vertices,
            triangles,
            Vec::new(),
            surface,
            collider,
        ));
    }

    let mut hits = 0;
    let mut ties = 0;
    for case in 0..10_000 {
        world = world.with_tie([Tie::FirstCollider, Tie::LastCollider][case % 2]);
        let origin = Vec3::new(at(40.0), at(8.0), at(40.0));
        let direction = Vec3::new(at(2.0), at(2.0), at(2.0)).normalize_or_zero();
        let length = if case % 50 == 0 {
            0.0
        } else {
            at(2.0).abs() * 16.0
        };
        let ray = Ray::new(origin, direction, length);
        let skip = (case % 5 == 0).then_some(0);
        let include_reset = case % 3 == 0;
        let want = world.fixed.raycast_ascending(ray, skip, include_reset);
        let got = world.raycast(ray, skip, include_reset);
        assert_eq!(got, want, "case {case}");
        if let Some(hit) = want {
            hits += 1;
            let mut all = [None; 16];
            let found = world.raycast_all(ray, skip, include_reset, &mut all);
            ties += usize::from(
                all[..found]
                    .iter()
                    .flatten()
                    .filter(|other| other.distance == hit.distance)
                    .count()
                    > 1,
            );
        }
    }
    assert!(hits > 1000, "only {hits} hits compared");
    assert!(ties > 500, "only {ties} tied hits compared");
}

/// The reset colliders' one tree answers as asking each reset collider in turn did: the same
/// nearest hit, ties across colliders to the lower one, on a world whose ordinary colliders
/// sit in front of the reset ones and with a reset collider skipped, one ray or twelve at once.
#[test]
fn the_reset_tree_answers_as_each_reset_collider_in_turn() {
    let mut batched = 0;
    let mut rng = oag_core::rng::Rng::new(29);
    let mut at = |scale: f32| (rng.next_f32() - 0.5) * scale;
    let mut cells = Vec::new();
    for _ in 0..150 {
        let base = [at(40.0), at(6.0), at(40.0)];
        let corners: Vec<[f32; 3]> = (0..3)
            .map(|_| [base[0] + at(6.0), base[1] + at(2.0), base[2] + at(6.0)])
            .collect();
        cells.push(corners);
    }
    let mut world = CollisionWorld::new();
    for collider in 0..6u32 {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for (cell, corners) in cells.iter().enumerate() {
            if collider >= 2 && cell % 2 != (collider % 2) as usize {
                continue;
            }
            let first = vertices.len() as u32;
            vertices.extend_from_slice(corners);
            vertices.push([corners[0][0] + 1.0, corners[0][1], corners[0][2] - 2.0]);
            triangles.push([first, first + 1, first + 2]);
            triangles.push([first, first + 2, first + 3]);
        }
        // Colliders 1, 2, 4 and 5 are reset; 1 holds every cell and 2 and 4 the same half.
        let surface = if collider == 0 || collider == 3 {
            Surface::Wall
        } else {
            Surface::Reset
        };
        world.push(TriangleSoup::new(
            vertices,
            triangles,
            Vec::new(),
            surface,
            collider,
        ));
    }

    let mut hits = 0;
    for case in 0..10_000 {
        world = world.with_tie([Tie::FirstCollider, Tie::LastCollider][case % 2]);
        let origin = Vec3::new(at(40.0), at(8.0), at(40.0));
        let direction = Vec3::new(at(2.0), at(2.0), at(2.0)).normalize_or_zero();
        let length = if case % 50 == 0 {
            0.0
        } else {
            at(2.0).abs() * 16.0
        };
        let ray = Ray::new(origin, direction, length);
        let skip = (case % 5 == 0).then_some(1);
        let want = world.fixed.nearest_reset_ascending(ray, skip);
        assert_eq!(world.nearest_reset(ray, skip), want, "case {case}");
        hits += usize::from(want.is_some());

        // The same ray in a batch with eleven more from near its origin, as a hull's are.
        let mut rays = vec![ray];
        for _ in 0..11 {
            let direction = Vec3::new(at(2.0), at(2.0), at(2.0)).normalize_or_zero();
            rays.push(Ray::new(origin, direction, at(2.0).abs() * 4.0));
        }
        let mut together = vec![None; rays.len()];
        world.nearest_reset_each(&rays, skip, &mut together);
        for (ray, got) in rays.iter().zip(&together) {
            assert_eq!(
                got,
                &world.fixed.nearest_reset_ascending(*ray, skip),
                "case {case}"
            );
            batched += usize::from(got.is_some());
        }
    }
    assert!(hits > 1000, "only {hits} hits compared");
    assert!(batched > 5000, "only {batched} batched hits compared");
}

/// Rays cast together answer as the ascending scan answers each alone: probes from one point a
/// few units apart, as a hull's are, on colliders that repeat each other's triangles (equal
/// distances, so the lower collider must win), with a skip, the reset class asked for and not,
/// and batches of one to nine rays (past eight each is cast alone).
#[test]
fn rays_cast_together_answer_as_each_cast_alone() {
    let mut rng = oag_core::rng::Rng::new(31);
    let mut at = |scale: f32| (rng.next_f32() - 0.5) * scale;
    let cells: Vec<Vec<[f32; 3]>> = (0..200)
        .map(|_| {
            let base = [at(30.0), at(4.0), at(30.0)];
            (0..3)
                .map(|_| [base[0] + at(6.0), base[1] + at(2.0), base[2] + at(6.0)])
                .collect()
        })
        .collect();
    let mut world = CollisionWorld::new();
    for collider in 0..4u32 {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for (cell, corners) in cells.iter().enumerate() {
            // Colliders 0 and 2 hold every cell, 1 and 3 every other one: the same triangles
            // in several colliders, so a nearest hit ties across them.
            if collider % 2 == 1 && cell % 2 == 1 {
                continue;
            }
            let first = vertices.len() as u32;
            vertices.extend_from_slice(corners);
            triangles.push([first, first + 1, first + 2]);
        }
        let surface = if collider == 3 {
            Surface::Reset
        } else {
            Surface::Wall
        };
        world.push(TriangleSoup::new(
            vertices,
            triangles,
            Vec::new(),
            surface,
            collider,
        ));
    }

    let mut hits = 0;
    let mut ties = 0;
    for batch in 0..3000 {
        world = world.with_tie([Tie::FirstCollider, Tie::LastCollider][batch % 2]);
        let centre = Vec3::new(at(30.0), at(4.0) + 2.0, at(30.0));
        let down = Vec3::new(at(0.5), -1.0, at(0.5)).normalize_or_zero();
        let count = 1 + batch % 9;
        let rays: Vec<Ray> = (0..count)
            .map(|_| {
                let origin = centre + Vec3::new(at(4.0), at(0.5), at(4.0));
                Ray::new(origin, down, at(2.0).abs() * 6.0)
            })
            .collect();
        let skip = (batch % 4 == 0).then_some(0);
        let include_reset = batch % 3 == 0;
        let mut together = vec![None; count];
        world.raycast_each(&rays, skip, include_reset, &mut together);
        for (ray, got) in rays.iter().zip(&together) {
            let want = world.fixed.raycast_ascending(*ray, skip, include_reset);
            assert_eq!(got, &want, "batch {batch}");
            let Some(hit) = want else { continue };
            hits += 1;
            let mut all = [None; 16];
            let found = world.raycast_all(*ray, skip, include_reset, &mut all);
            ties += usize::from(
                all[..found]
                    .iter()
                    .flatten()
                    .filter(|other| other.distance == hit.distance)
                    .count()
                    > 1,
            );
        }
    }
    assert!(hits > 2000, "only {hits} hits compared");
    assert!(ties > 1000, "only {ties} tied hits compared");
}

/// A floor laid under a magstrip on the same corners: Wipeout HD's query reports the strip, the
/// later of the two, and Pulse's the floor, one ray at a time and in a batch. A nearer floor
/// still beats either.
#[test]
fn a_tie_goes_to_the_collider_the_titles_order_names() {
    let world = |tie| {
        let mut world = CollisionWorld::new();
        world.push(floor(0.0, Surface::Floor, 0));
        world.push(floor(0.0, Surface::MagFloor, 1));
        world.with_tie(tie)
    };
    let ray = Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_Y, 10.0);
    for (tie, want) in [
        (Tie::FirstCollider, Surface::Floor),
        (Tie::LastCollider, Surface::MagFloor),
    ] {
        let mut world = world(tie);
        let hit = |world: &CollisionWorld| world.raycast(ray, None, false).map(|h| h.surface);
        assert_eq!(hit(&world), Some(want), "{tie:?}");
        let mut out = [None; 2];
        world.raycast_each(&[ray, ray], None, false, &mut out);
        assert_eq!(out.map(|h| h.map(|h| h.surface)), [Some(want); 2]);
        world.push(floor(1.0, Surface::Wall, 2));
        world.push(floor(0.5, Surface::Floor, 3));
        assert_eq!(hit(&world), Some(Surface::Wall), "{tie:?}");
    }
    assert_eq!(CollisionWorld::new().fixed.tie, Tie::FirstCollider);
}

/// Every query a race asks goes through the world's own trees, so no collider builds one of its
/// own while a tick runs.
#[test]
fn a_worlds_queries_leave_every_colliders_own_tree_unbuilt() {
    let mut world = CollisionWorld::new();
    world.push(floor(0.0, Surface::Floor, 0));
    world.push(floor(-5.0, Surface::Reset, 1));
    let down = Ray::new(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 40.0);
    let mut found = [None; 4];
    assert!(world.raycast(down, None, false).is_some());
    assert!(world.raycast(down, None, true).is_some());
    assert!(world.raycast_all(down, None, true, &mut found) > 0);
    world.raycast_each(&[down, down], None, false, &mut [None, None]);
    assert!(world.nearest_reset(down, None).is_some());
    let _ = world.reset_near(&Aabb::from_segment(down.origin, down.end()));
    world.nearest_reset_each(&[down, down], None, &mut [None, None]);
    assert!(
        world
            .colliders()
            .iter()
            .all(|soup| soup.broadphase.get().is_none()),
        "a world query built a collider's own tree"
    );
}
