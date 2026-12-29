//! What the blob tier's placement arithmetic is asserted to do.
//!
//! Its own file rather than a `#[cfg(test)]` block in `shadow.rs`, per the
//! 200-line inline rule in `scripts/check-file-size.py`. Nothing here needs a
//! GPU: the pipeline is one call into `wgpu`, and everything that can be
//! wrong in a way a screenshot does not show is in [`super::quad`] and
//! [`super::fade`].

use super::*;
use oag_core::math::{Mat4, Vec3};
use oag_mesh::craft_shadow::*;
use oag_vex::shadow_occluder::Occluder;

/// A craft two units above flat ground, pointing along `+z`.
fn placement() -> Placement {
    Placement {
        contact: Vec3::new(10.0, 0.0, -5.0),
        normal: Vec3::Y,
        forward: Vec3::Z,
        half_length: 3.0,
        half_width: 1.5,
        strength: 1.0,
        silhouette: 0,
    }
}

#[test]
fn the_quad_lies_in_the_surface_plane_one_lift_above_it() {
    let quad = quad(&placement());
    for vertex in quad {
        assert!(
            (vertex.position[1] - LIFT).abs() < 1e-6,
            "every corner sits exactly one lift above the plane: {vertex:?}"
        );
    }
}

#[test]
fn the_quad_is_the_hulls_own_footprint() {
    let quad = quad(&placement());
    let x: Vec<f32> = quad.iter().map(|v| v.position[0]).collect();
    let z: Vec<f32> = quad.iter().map(|v| v.position[2]).collect();
    let span = |values: &[f32]| {
        values.iter().fold(f32::MIN, |a, b| a.max(*b))
            - values.iter().fold(f32::MAX, |a, b| a.min(*b))
    };
    // Width across, length along - not the texture's aspect. See `quad`.
    assert!((span(&x) - 3.0).abs() < 1e-5, "width is 2 * half_width");
    assert!((span(&z) - 6.0).abs() < 1e-5, "length is 2 * half_length");
}

#[test]
fn a_banked_surface_tilts_the_quad_with_it() {
    // A 45-degree bank: every corner has to stay in that plane, or the shadow
    // stands up out of the road on a corner.
    let normal = Vec3::new(1.0, 1.0, 0.0).normalize();
    let quad = quad(&Placement {
        normal,
        ..placement()
    });
    let contact = placement().contact;
    for vertex in quad {
        let offset = Vec3::from_array(vertex.position) - contact;
        assert!(
            (offset.dot(normal) - LIFT).abs() < 1e-5,
            "corner is off the banked plane: {vertex:?}"
        );
    }
}

#[test]
fn the_long_axis_follows_the_craft_and_not_the_camera() {
    // Yawed 90 degrees: the six-unit span moves from z to x, which is the
    // whole point of projecting `forward` rather than using a camera basis.
    let quad = quad(&Placement {
        forward: Vec3::X,
        ..placement()
    });
    let span = |axis: usize| {
        let values: Vec<f32> = quad.iter().map(|v| v.position[axis]).collect();
        values.iter().fold(f32::MIN, |a, b| a.max(*b))
            - values.iter().fold(f32::MAX, |a, b| a.min(*b))
    };
    assert!((span(0) - 6.0).abs() < 1e-5, "length now runs along x");
    assert!((span(2) - 3.0).abs() < 1e-5, "width now runs along z");
}

#[test]
fn a_craft_pointing_straight_down_still_gets_a_finite_quad() {
    // `forward` parallel to `normal` leaves nothing to project. The fallback
    // basis is arbitrary - what is asserted is that it is a basis at all.
    let quad = quad(&Placement {
        forward: Vec3::Y,
        ..placement()
    });
    for vertex in quad {
        assert!(
            vertex.position.iter().all(|c| c.is_finite()),
            "degenerate basis produced {vertex:?}"
        );
    }
    let corners: Vec<Vec3> = quad.iter().map(|v| Vec3::from_array(v.position)).collect();
    assert!(
        corners.iter().any(|c| *c != corners[0]),
        "the quad collapsed to a point"
    );
}

#[test]
fn a_hovering_craft_casts_a_full_strength_shadow() {
    // The case a player sees almost always, and the one the first cut of this
    // got wrong: a craft resting at its own ride height read 0.030.
    assert_eq!(fade(0.0, 4.125), 1.0, "on the floor");
    assert_eq!(fade(4.0, 4.125), 1.0, "resting, just under the target");
    assert_eq!(fade(4.125, 4.125), 1.0, "exactly at the target");
}

#[test]
fn the_shadow_fades_out_once_the_craft_is_airborne() {
    let ride = 4.0;
    assert!((fade(ride * 2.0, ride) - 0.5).abs() < 1e-6, "half way up");
    assert_eq!(fade(ride * FADE_REACH, ride), 0.0, "at the end of the fade");
    assert_eq!(fade(99.0, ride), 0.0, "and past it, still gone");
    // A degenerate ride height must not divide by zero into a NaN that
    // reaches the vertex buffer.
    assert_eq!(fade(1.0, 0.0), 0.0);
}

#[test]
fn the_quads_alpha_is_the_fade_and_its_colour_is_black() {
    let quad = quad(&Placement {
        strength: 0.25,
        ..placement()
    });
    for vertex in quad {
        assert_eq!(vertex.colour, [0.0, 0.0, 0.0, 0.25]);
        assert_eq!(vertex.lit, 0.0, "a shadow is not lit geometry");
    }
}

#[test]
fn the_generated_falloff_is_coverage_in_red_with_opaque_alpha() {
    // The convention HD's own `ambient_shadow.gtf` decodes to, so
    // `shadow.wesl` reads one channel whichever path supplied the pixels.
    let image = Silhouette::falloff(16);
    assert_eq!(image.rgba.len(), 16 * 16 * 4);
    for texel in image.rgba.as_chunks::<4>().0 {
        assert_eq!(texel[0], texel[1]);
        assert_eq!(texel[1], texel[2]);
        assert_eq!(texel[3], 0xff);
    }
    let at = |x: usize, y: usize| image.rgba[(y * 16 + x) * 4];
    assert!(at(8, 8) > at(2, 2), "the middle is darker than the edge");
    assert_eq!(at(0, 0), 0, "and the corner is nothing at all");
}

#[test]
fn a_one_texel_falloff_does_not_divide_by_zero() {
    // `size = 1` puts the centre at 0 and would divide by it.
    let image = Silhouette::falloff(1);
    assert_eq!(image.rgba.len(), 4);
    assert_eq!(image.rgba[3], 0xff);
}

/// A tetrahedron built as a decoded hull rather than as bytes: this crate
/// draws an `Occluder`, and how one is parsed is `oag_formats`' own business.
fn hull() -> Occluder {
    use oag_vex::shadow_occluder::{Face, NO_NEIGHBOUR};
    let faces = [
        ([0.0, -1.0, 0.0], [0, 1, 2], [2, 3, 1]),
        ([-1.0, 0.0, 0.0], [0, 2, 3], [0, 3, 2]),
        ([0.0, 0.0, -1.0], [0, 3, 1], [1, 3, 0]),
        ([0.577_35, 0.577_35, 0.577_35], [1, 3, 2], [2, 1, 0]),
    ];
    Occluder {
        bounds: ([0.0; 3], [1.0; 3]),
        faces: faces
            .iter()
            .map(|(normal, index, neighbour)| Face {
                normal: *normal,
                count: 3,
                vertices: [index[0], index[1], index[2], index[0]],
                neighbours: [neighbour[0], neighbour[1], neighbour[2], NO_NEIGHBOUR],
            })
            .collect(),
        vertices: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
        ],
        darkness: oag_vex::shadow_occluder::DEFAULT_DARKNESS,
    }
}

/// A cast of that hull straight down onto `y = 0`, from `height` above it.
fn cast_from(hull: &Occluder, height: f32, strength: f32) -> Cast<'_> {
    Cast {
        hull,
        model: Mat4::from_translation(Vec3::new(0.0, height, 0.0)),
        axis: Vec3::new(0.0, -1.0, 0.0),
        contact: Vec3::ZERO,
        normal: Vec3::Y,
        strength,
    }
}

#[test]
fn the_projected_hull_lies_flat_on_the_surface() {
    let hull = hull();
    let mut out = Vec::new();
    let rings = hull_triangles(&cast_from(&hull, 5.0, 1.0), &mut out);
    assert_eq!(rings, 1);
    // A ring of n vertices fills as n - 2 triangles, which for a triangle is
    // one: ear clipping fills the ring's interior once, where the fan this
    // replaced drew one triangle per edge and overlapped them.
    assert_eq!(out.len(), 3);
    for vertex in &out {
        assert!(
            (vertex.position[1] - LIFT).abs() < 1e-5,
            "{vertex:?} is not on the plane"
        );
    }
}

#[test]
fn the_projection_is_parallel_so_height_does_not_change_the_shape() {
    // The direction is a *direction*, not a point light: a craft twice as far
    // above the road casts the same outline, only fainter through `fade`.
    let hull = hull();
    let mut near = Vec::new();
    let mut far = Vec::new();
    hull_triangles(&cast_from(&hull, 2.0, 1.0), &mut near);
    hull_triangles(&cast_from(&hull, 40.0, 1.0), &mut far);
    assert_eq!(near.len(), far.len());
    for (a, b) in near.iter().zip(&far) {
        for axis in 0..3 {
            assert!(
                (a.position[axis] - b.position[axis]).abs() < 1e-4,
                "{:?} against {:?}",
                a.position,
                b.position
            );
        }
    }
}

#[test]
fn a_direction_pointing_away_from_the_surface_draws_nothing() {
    // Up, at a floor: the volume never reaches the plane, and forcing an
    // intersection would put the shadow behind the craft.
    let hull = hull();
    let mut out = Vec::new();
    let rings = hull_triangles(
        &Cast {
            axis: Vec3::Y,
            ..cast_from(&hull, 5.0, 1.0)
        },
        &mut out,
    );
    assert_eq!(rings, 0);
    assert!(out.is_empty());
}

#[test]
fn a_hull_carries_the_fade_and_the_tiers_own_darkness() {
    let hull = hull();
    let mut out = Vec::new();
    hull_triangles(&cast_from(&hull, 5.0, 0.5), &mut out);
    for vertex in &out {
        assert_eq!(vertex.colour[3], 0.5 * HULL_DARKNESS);
        assert_eq!(&vertex.colour[..3], &[0.0, 0.0, 0.0]);
    }
}

#[test]
fn a_banked_surface_takes_the_projection_with_it() {
    let hull = hull();
    let normal = Vec3::new(1.0, 1.0, 0.0).normalize();
    let mut out = Vec::new();
    let rings = hull_triangles(
        &Cast {
            normal,
            ..cast_from(&hull, 5.0, 1.0)
        },
        &mut out,
    );
    assert_eq!(rings, 1);
    for vertex in &out {
        let offset = Vec3::from_array(vertex.position) - Vec3::ZERO;
        assert!(
            (offset.dot(normal) - LIFT).abs() < 1e-4,
            "{vertex:?} is off the banked plane"
        );
    }
}

/// A road that is not the plane the cast found: it rises one unit for every
/// ten along x, and the hull was projected onto `y = 0`.
fn ramp(at: Vec3, normal: Vec3) -> Option<f32> {
    let road = Vec3::new(at.x, at.x * 0.1, at.z);
    Some((road - at).dot(normal))
}

/// A flat quad as two triangles sharing the diagonal, wound the way `hull_triangles` emits.
fn quad_of_two_triangles() -> Vec<GpuVertex> {
    let at = |x: f32, z: f32| GpuVertex {
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        colour: [0.0, 0.0, 0.0, 0.5],
        ..bytemuck::Zeroable::zeroed()
    };
    let (a, b, c, d) = (at(0.0, 0.0), at(4.0, 0.0), at(4.0, 4.0), at(0.0, 4.0));
    vec![a, b, c, a, c, d]
}

/// `cast` laid on `floor`, as a list of vertices.
fn laid(cast: &Cast, floor: impl FnMut(Vec3, Vec3) -> Option<f32>) -> Vec<GpuVertex> {
    let (mut shape, mut out) = (HullShape::default(), Vec::new());
    shape.cast(cast);
    shape.lay_on(floor);
    shape.append_to(cast.darkness(), &mut out);
    out
}

#[test]
fn a_laid_hull_sits_the_lift_above_the_road_under_every_vertex() {
    let hull = hull();
    let mut planar = Vec::new();
    hull_triangles(&cast_from(&hull, 5.0, 1.0), &mut planar);
    let out = laid(&cast_from(&hull, 5.0, 1.0), ramp);
    assert_eq!(
        out.len(),
        planar.len() * 4,
        "each triangle is split once, into four"
    );
    for vertex in &out {
        let at = Vec3::from_array(vertex.position);
        let gap = at.y - at.x * 0.1;
        assert!((gap - LIFT).abs() < 1e-5, "{at:?} is {gap} above the road");
    }
}

#[test]
fn a_shape_is_appended_behind_what_the_list_holds() {
    let hull = hull();
    let cast = cast_from(&hull, 5.0, 1.0);
    let mut out = Vec::new();
    hull_triangles(&cast, &mut out);
    let kept = out.clone();
    hull_triangles(&cast, &mut out);
    let bits = |v: &[GpuVertex]| -> Vec<u8> { bytemuck::cast_slice(v).to_vec() };
    assert_eq!(bits(&out[..kept.len()]), bits(&kept));
    assert_eq!(bits(&out[kept.len()..]), bits(&kept));
}

#[test]
fn a_point_with_no_road_under_it_stays_where_the_plane_put_it() {
    let hull = hull();
    let out = laid(&cast_from(&hull, 5.0, 1.0), |_, _| None);
    assert!(out.iter().all(|v| (v.position[1] - LIFT).abs() < 1e-6));
}

/// The plain form of [`HullShape::lay_on`]: one `floor` call per output vertex.
fn lay_every_vertex(
    vertices: &mut Vec<GpuVertex>,
    mut floor: impl FnMut(Vec3, Vec3) -> Option<f32>,
) {
    let coarse = std::mem::take(vertices);
    let mut place = |vertex: GpuVertex| {
        let (at, normal) = (
            Vec3::from_array(vertex.position),
            Vec3::from_array(vertex.normal),
        );
        match floor(at, normal) {
            Some(above) => GpuVertex {
                position: (at + normal * (above + LIFT)).to_array(),
                ..vertex
            },
            None => vertex,
        }
    };
    let middle = |a: &GpuVertex, b: &GpuVertex| GpuVertex {
        position: (Vec3::from_array(a.position).midpoint(Vec3::from_array(b.position))).to_array(),
        ..*a
    };
    for t in coarse.as_chunks::<3>().0 {
        let (ab, bc, ca) = (
            middle(&t[0], &t[1]),
            middle(&t[1], &t[2]),
            middle(&t[2], &t[0]),
        );
        for corners in [[t[0], ab, ca], [ab, t[1], bc], [ca, bc, t[2]], [ab, bc, ca]] {
            vertices.extend(corners.map(&mut place));
        }
    }
}

/// A square hull seen from above: four corners, and a diagonal its two triangles share.
fn square() -> Occluder {
    let corners = [
        [0.0, 0.0, 0.0],
        [4.0, 0.0, 0.0],
        [4.0, 0.0, 4.0],
        [0.0, 0.0, 4.0],
    ];
    Occluder::from_triangles(&corners, &[[0, 1, 2], [0, 2, 3]]).expect("a square has two faces")
}

#[test]
fn a_point_shared_by_triangles_is_asked_of_the_road_once() {
    let bits = |v: &[GpuVertex]| -> Vec<u8> { bytemuck::cast_slice(v).to_vec() };
    let square = square();
    let cast = cast_from(&square, 5.0, 1.0);
    for road in [ramp as fn(Vec3, Vec3) -> Option<f32>, |at, normal| {
        (at.x < 2.0).then(|| ramp(at, normal)).flatten()
    }] {
        let mut asked = 0;
        let laid = laid(&cast, |at, normal| {
            asked += 1;
            road(at, normal)
        });
        let (mut every, mut asked_every) = (Vec::new(), 0);
        hull_triangles(&cast, &mut every);
        lay_every_vertex(&mut every, |at, normal| {
            asked_every += 1;
            road(at, normal)
        });
        // 24 output vertices, but the square has only four corners and five edge
        // midpoints (the shared diagonal's is one point, not two).
        assert_eq!(asked_every, 24);
        assert_eq!(asked, 9, "four corners and five edge midpoints");
        assert_eq!(bits(&laid), bits(&every), "the same vertices, bit for bit");
    }
}

/// The darkness is the original's own wipe quad: `dst * 0x9f/255` on a black source, read off a GE dump of
/// the Moa Therma Zone frame. A different constant is a different picture of the same shadow.
#[test]
fn the_hull_darkness_is_the_originals_wipe_blend() {
    assert_eq!(HULL_DARKNESS, 1.0 - 159.0 / 255.0);
}

#[test]
fn the_cast_axis_is_a_world_vector_the_crafts_rotation_does_not_turn() {
    // Pulse's shadow falls the same way whichever way the craft points
    // (measured on the original, `oag_pulse::shadow::WORLD_AXIS`), so a craft
    // turned a quarter round must land its hull's corners where the world axis
    // puts them, not where an axis turned by the craft would.
    let hull = hull();
    let axis = Vec3::new(0.3, -1.0, 0.6).normalize();
    for turn in [0.0_f32, std::f32::consts::FRAC_PI_2, 2.5] {
        let model = Mat4::from_translation(Vec3::new(0.0, 4.0, 0.0)) * Mat4::from_rotation_y(turn);
        let mut out = Vec::new();
        let rings = hull_triangles(
            &Cast {
                axis,
                model,
                ..cast_from(&hull, 4.0, 1.0)
            },
            &mut out,
        );
        assert!(rings > 0, "turn {turn}: something is drawn");
        let corners: Vec<Vec3> = hull
            .vertices
            .iter()
            .map(|v| {
                let world = model.transform_point3(Vec3::from_array(*v));
                world + axis * (-world.y / axis.y)
            })
            .collect();
        for vertex in &out {
            let p = Vec3::from_array(vertex.position) - Vec3::Y * LIFT;
            assert!(
                corners.iter().any(|c| (*c - p).length() < 1e-3),
                "turn {turn}: {p:?} is not a corner cast along the world axis"
            );
        }
    }
}

#[test]
fn a_banked_road_does_not_turn_the_axis() {
    // On a 50 degree bank the shadow still falls along the world's axis, down the slope
    // (`docs/rendering/shadows.md`, "The direction is the world's on a bank too").
    let hull = hull();
    let axis = Vec3::new(0.0976, -0.9759, 0.1952);
    let normal = Vec3::new(
        -50.0_f32.to_radians().sin(),
        50.0_f32.to_radians().cos(),
        0.0,
    );
    let model = Mat4::from_translation(normal * 3.0);
    let mut out = Vec::new();
    hull_triangles(
        &Cast {
            axis,
            model,
            normal,
            ..cast_from(&hull, 3.0, 1.0)
        },
        &mut out,
    );
    assert!(!out.is_empty());
    for vertex in &out {
        assert_eq!(
            vertex.lit, DEPTH_PULL,
            "a road drawn above the floor would bury it"
        );
        let p = Vec3::from_array(vertex.position) - normal * LIFT;
        assert!(p.dot(normal).abs() < 1e-3, "{p:?} is on the road plane");
        let on_ray = hull.vertices.iter().any(|v| {
            let w = model.transform_point3(Vec3::from_array(*v));
            let q = w + axis * (-w.dot(normal) / axis.dot(normal));
            (q - p).length() < 1e-3
        });
        assert!(on_ray, "{p:?} is not a corner cast along the world axis");
    }
}

#[test]
fn a_refilled_batch_holds_only_the_new_upload_and_allocates_nothing() {
    let mut batch = Batch::new();
    let hulls = quad_of_two_triangles();
    let two = [
        placement(),
        Placement {
            silhouette: 1,
            ..placement()
        },
    ];
    batch.refill(2, &two, &hulls);
    assert_eq!(batch.vertices.len(), 12 + 6);
    assert_eq!(batch.runs, vec![(0, 0, 6), (1, 6, 6), (2, 12, 6)]);

    // A smaller frame after a larger one: what a fresh batch would hold, not a tail of the
    // last frame's quads behind it.
    batch.refill(2, &[placement()], &[]);
    let mut fresh = Batch::new();
    fresh.refill(2, &[placement()], &[]);
    assert_eq!(batch.runs, fresh.runs);
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&batch.vertices),
        bytemuck::cast_slice::<_, u8>(&fresh.vertices)
    );

    // A full batch fits the reservation, and once the run list has grown no upload allocates.
    let full = vec![quad_of_two_triangles()[0]; MAX_HULL_VERTICES];
    let many = [placement(); MAX_QUADS];
    let ((), allocations) = crate::alloc_count::allocations(|| {
        batch.refill(1, &many, &full);
        batch.refill(2, &two, &hulls);
        batch.refill(1, &many, &full);
    });
    assert_eq!(batch.vertices.len(), MAX_VERTICES);
    assert_eq!(allocations, 0);
}

#[test]
fn hulls_past_the_room_are_cut_at_a_whole_triangle_and_said() {
    let triangle = &quad_of_two_triangles()[..3];
    let mut batch = Batch::new();
    batch.refill(1, &[], &triangle.repeat(MAX_VERTICES / 3));
    assert!(!batch.overflow_said, "what fits is not an overflow");

    batch.refill(1, &[], &triangle.repeat(MAX_VERTICES / 3 + 1));
    assert!(batch.overflow_said);
    assert_eq!(batch.vertices.len(), MAX_VERTICES / 3 * 3);
    assert_eq!(batch.runs, [(1, 0, (MAX_VERTICES / 3 * 3) as u32)]);
}

/// One craft's shadow as the tick gathers it: cast, then laid on the ramp.
fn cast_and_lay(cast: &Cast, out: &mut Vec<GpuVertex>, shape: &mut HullShape) {
    out.clear();
    shape.cast(cast);
    shape.lay_on(ramp);
    shape.append_to(cast.darkness(), out);
}

#[test]
fn a_warm_hull_shape_casts_what_a_fresh_one_does_without_allocating() {
    let hull = hull();
    let straight = cast_from(&hull, 5.0, 1.0);
    let tilted = Cast {
        axis: Vec3::new(-0.6, -1.0, 0.0),
        ..straight
    };
    let (want_straight, want_tilted) = (laid(&straight, ramp), laid(&tilted, ramp));
    // Two silhouettes of different sizes, so a shape that kept the last ring would show.
    assert_ne!(want_straight.len(), want_tilted.len());

    let mut shape = HullShape::default();
    let mut out = Vec::new();
    cast_and_lay(&tilted, &mut out, &mut shape);
    cast_and_lay(&straight, &mut out, &mut shape);
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&out),
        bytemuck::cast_slice::<_, u8>(&want_straight)
    );
    let ((), allocations) = crate::alloc_count::allocations(|| {
        cast_and_lay(&tilted, &mut out, &mut shape);
    });
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&out),
        bytemuck::cast_slice::<_, u8>(&want_tilted)
    );
    assert_eq!(allocations, 0);
}
