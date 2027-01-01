use super::*;
use oag_core::math::Vec3;
use oag_mesh::mesh::shine_pass::build;
use oag_mesh::mesh::{Bounds, DrawCall, slots};
use oag_mesh_render::mesh_render::encode::Program;

fn vertex(normal: [f32; 3]) -> GpuVertex {
    GpuVertex {
        quake: 0.0,
        position: [0.0; 3],
        normal,
        colour: [0.3, 0.4, 0.5, 0.6],
        texcoord: [0.25, 0.75],
        lightmap_texcoord: [0.0, 0.0],
        lit: 1.0,
        anim: 2,
        xform: 0,
        sun_mask: 1.0,
        slots: slots::DEFAULT,
        specular_exponent: oag_mesh::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 1.0,
        texcoord2: [0.0, 0.0],
        tangent: 0,
        depth_bias: 0.0,
    }
}

fn draw(range: std::ops::Range<u32>, texture: usize) -> DrawCall {
    DrawCall {
        look: Default::default(),
        writes_depth: false,
        range,
        texture: Some(texture),
        bounds: Bounds {
            centre: [0.0; 3],
            radius: 1.0,
        },
        moving: false,
        culled: true,
        blend: None,
        blend_state: None,
        depth_point: None,
        alpha_test_ref: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        node: Some(3),
        chunk: None,
    }
}

fn hull() -> Model {
    let mut hull = Model::none("hull");
    hull.vertices = vec![vertex([0.0, 0.0, 1.0]); 6];
    hull.indices = vec![0, 1, 2, 3, 4, 5];
    hull.draws = vec![draw(0..3, 0), draw(3..6, 1)];
    hull.transparent_draws = vec![draw(3..6, 5)];
    hull.shine_draws = vec![draw(3..6, 2)];
    hull
}

/// The equation over the fixed basis: a normal along light 0 is the far
/// end of `u` and a normal along light 1 is the far end of `v`.
#[test]
fn a_normal_along_each_basis_vector_reaches_the_far_end_of_its_axis() {
    let mut model = build(&hull()).unwrap();
    model.vertices[0].normal = oag_mesh::mesh::shine_pass::ENV_BASIS_0.to_array();
    model.vertices[1].normal = oag_mesh::mesh::shine_pass::ENV_BASIS_1.to_array();
    let mut out = Vec::new();
    write(&model, &mut out, Mat4::IDENTITY, [0.0; 2], [1.0; 3]);
    assert!((out[0].texcoord[0] - 1.0).abs() < 1.0e-5, "{:?}", out[0]);
    assert!((out[1].texcoord[1] - 1.0).abs() < 1.0e-5, "{:?}", out[1]);
    assert_eq!(out.len(), model.vertices.len());
}

/// The coordinates follow the ship: a turned ship moves the same vertex's
/// coordinate, and nothing the camera does can reach `write`.
#[test]
fn turning_the_ship_moves_the_coordinates() {
    let model = build(&hull()).unwrap();
    let (mut still, mut turned) = (Vec::new(), Vec::new());
    write(&model, &mut still, Mat4::IDENTITY, [0.0; 2], [1.0; 3]);
    write(
        &model,
        &mut turned,
        Mat4::from_rotation_x(1.2),
        [0.0; 2],
        [1.0; 3],
    );
    assert_ne!(still[0].texcoord, turned[0].texcoord);
    // The translation half of the matrix is not a rotation of the normal.
    let mut moved = Vec::new();
    write(
        &model,
        &mut moved,
        Mat4::from_translation(Vec3::new(5.0, 6.0, 7.0)),
        [0.0; 2],
        [1.0; 3],
    );
    assert_eq!(still[0].texcoord, moved[0].texcoord);
}

fn circuit() -> Model {
    let mut track = Model::none("circuit");
    track.vertices = (0..9).map(|i| vertex([i as f32, 0.0, 1.0])).collect();
    track.indices = (0..9).collect();
    track.textures = vec![None, None, None];
    track.draws = vec![draw(0..3, 0), draw(3..6, 1), draw(6..9, 0)];
    // The second names a range neither list has: a cutout one.
    track.shine_draws = vec![draw(3..6, 2), draw(9..12, 2)];
    track
}

#[test]
fn a_circuit_pass_keeps_every_opaque_shine_batch_and_says_which_it_left() {
    let pass = build_track(&circuit()).expect("a circuit with a shine batch");
    assert_eq!(pass.model.draws.len(), 1);
    assert_eq!(pass.sources, vec![1], "the circuit draw it redraws");
    assert_eq!(pass.skipped, 1, "the one outside both lists");
    assert_eq!(pass.model.draws[0].texture, Some(2), "the second texture");
    assert_eq!(
        pass.model.draws[0].range,
        0..3,
        "re-indexed to its own buffer"
    );
    assert_eq!(pass.model.vertices.len(), 3, "only the batch's vertices");
    assert!(
        pass.model
            .vertices
            .iter()
            .all(|v| v.colour == [1.0; 4] && v.lit == 0.0)
    );
}

/// A blended batch's environment pass is drawn too, looked up past the opaque list's end.
#[test]
fn a_blended_batch_keeps_its_extra_pass() {
    let mut track = circuit();
    track
        .vertices
        .extend((0..3).map(|_| vertex([0.0, 1.0, 0.0])));
    track.indices.extend(9..12);
    track.transparent_draws = vec![draw(0..3, 0), draw(9..12, 1)];
    let pass = build_track(&track).expect("a circuit with a shine batch");
    assert_eq!(pass.skipped, 0);
    assert_eq!(pass.sources, vec![1, 3 + 1], "opaque 1, then blended 1");
}

#[test]
fn a_circuit_with_only_cutout_shine_batches_builds_no_pass() {
    let mut track = circuit();
    track.shine_draws.remove(0);
    assert!(build_track(&track).is_none());
}

/// Rows, not columns: a view that turns the camera away from the world
/// axes has different rows and columns, and the coordinate follows the row.
#[test]
fn the_circuit_coordinate_follows_the_cameras_right_and_up_in_world_space() {
    let pass = build_track(&circuit()).unwrap();
    // The camera yawed 90 degrees about y: its right axis is world +z (forward x up).
    // World to view for a camera whose right is +z, up +y and back -x: the
    // rows are those three axes, so the columns are their components.
    let view = Mat4::from_cols_array(&[
        0.0, 0.0, -1.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        1.0, 0.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);
    let mut out = Vec::new();
    let mut model = pass.model;
    model.vertices[0].normal = [0.0, 0.0, 1.0];
    model.vertices[1].normal = [0.0, 1.0, 0.0];
    model.vertices[2].normal = [1.0, 0.0, 0.0];
    write_view(&model, &mut out, view, 0.0);
    assert!(
        (out[0][0] - 1.0).abs() < 1.0e-5,
        "toward the camera's right: {:?}",
        out[0]
    );
    assert!(
        (out[1][1] - 1.0).abs() < 1.0e-5,
        "toward the camera's up: {:?}",
        out[1]
    );
    assert!(
        (out[2][0] - 0.5).abs() < 1.0e-5,
        "along its line of sight: {:?}",
        out[2]
    );
}

/// A circuit's shine vertices carry authored colours (`vtype 0x139`), and
/// the pass modulates the chrome map by them; only a vertex that authors
/// none is white.
#[test]
fn a_circuit_vertex_keeps_the_colour_it_authors() {
    let mut track = circuit();
    track.vertices[3].lit = 0.0;
    track.vertices[3].colour = [0.2, 0.3, 0.4, 1.0];
    let pass = build_track(&track).unwrap();
    assert_eq!(pass.model.vertices[0].colour, [0.2, 0.3, 0.4, 1.0]);
    assert_eq!(pass.model.vertices[1].colour, [1.0; 4]);
}

/// An animated node's normal is turned by the node's matrix before the
/// coordinate is generated, so the highlight rides the moving mesh.
#[test]
fn an_animated_nodes_normal_is_turned_by_its_matrix() {
    use oag_mesh::mesh::{AnimNode, Motion};
    let mut track = circuit();
    track.vertices[3].xform = 1;
    track.vertices[3].normal = [1.0, 0.0, 0.0];
    // A quarter turn about z: x becomes y.
    let mut quarter = oag_vex::vex::IDENTITY;
    quarter[0..2].copy_from_slice(&[0.0, 1.0]);
    quarter[4..6].copy_from_slice(&[-1.0, 0.0]);
    track.anim_nodes = vec![AnimNode {
        transform: Motion::Vex(Box::default()),
        static_above: quarter,
        parent: None,
    }];
    let pass = build_track(&track).unwrap();
    let (mut still, mut turned) = (Vec::new(), Vec::new());
    // Camera right is +x, up is +y.
    let view = Mat4::IDENTITY;
    let mut flat = pass.model.clone();
    flat.anim_nodes.clear();
    write_view(&flat, &mut still, view, 0.0);
    write_view(&pass.model, &mut turned, view, 0.0);
    assert!(
        (still[0][0] - 1.0).abs() < 1.0e-5,
        "faces right: {:?}",
        still[0]
    );
    assert!(
        (turned[0][1] - 1.0).abs() < 1.0e-5,
        "turned to face up: {:?}",
        turned[0]
    );
}

/// What `write_view` computed before the normals were kept between cameras: every
/// vertex's normal turned by its node, renormalised for the coordinate. The reference the
/// cache must equal bit for bit.
fn per_call_view_map(model: &Model, view: Mat4, seconds: f32) -> Vec<[f32; 2]> {
    let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x).normalize_or_zero();
    let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y).normalize_or_zero();
    let nodes = model.sample_anim_nodes(seconds);
    let identity = oag_core::math::Mat3::IDENTITY;
    model
        .vertices
        .iter()
        .map(|v| {
            let normal = match (v.xform as usize).checked_sub(1).and_then(|i| nodes.get(i)) {
                Some(m) => Vec3::new(
                    m[0] * v.normal[0] + m[4] * v.normal[1] + m[8] * v.normal[2],
                    m[1] * v.normal[0] + m[5] * v.normal[1] + m[9] * v.normal[2],
                    m[2] * v.normal[0] + m[6] * v.normal[1] + m[10] * v.normal[2],
                )
                .normalize_or_zero(),
                None => Vec3::from_array(v.normal),
            };
            let n = (identity * normal).normalize_or_zero();
            [(1.0 + n.dot(right)) * 0.5, (1.0 + n.dot(up)) * 0.5]
        })
        .collect()
}

fn skewed(model: &mut Model) {
    for (i, v) in model.vertices.iter_mut().enumerate() {
        let t = i as f32 + 1.0;
        v.normal = [0.3 * t, 0.7 - 0.2 * t, 1.9 + 0.11 * t];
    }
}

/// A split screen draws the circuit's shine pass from each view's camera in one frame; the
/// normals are computed once and every camera's coordinates are the per-call bits.
#[test]
fn kept_normals_give_every_camera_the_bits_a_fresh_call_does() {
    let mut track = circuit();
    track.vertices[3].xform = 1;
    track.anim_nodes = vec![oag_mesh::mesh::AnimNode {
        transform: oag_mesh::mesh::Motion::Vex(Box::default()),
        static_above: oag_vex::vex::IDENTITY,
        parent: None,
    }];
    let animated = build_track(&track).unwrap().model;
    let mut still = animated.clone();
    still.anim_nodes.clear();
    for mut model in [animated, still] {
        skewed(&mut model);
        let mut kept = TrackNormals::default();
        let mut out = Vec::new();
        for (yaw, seconds) in [(0.3_f32, 1.0_f32), (2.1, 1.0), (-1.2, 1.0), (0.3, 1.5)] {
            let view = Mat4::from_rotation_y(yaw);
            kept.write_view(&model, &mut out, view, seconds);
            let fresh = per_call_view_map(&model, view, seconds);
            assert_eq!(
                out.iter().map(|c| c.map(f32::to_bits)).collect::<Vec<_>>(),
                fresh
                    .iter()
                    .map(|c| c.map(f32::to_bits))
                    .collect::<Vec<_>>(),
                "yaw {yaw}, seconds {seconds}"
            );
        }
    }
}

/// The saving itself: a second camera at the same `seconds` reuses the normals, and a
/// circuit with no animated node never computes them again, whatever the clock says.
#[test]
fn the_normals_are_computed_once_per_clock_value_and_never_again_when_nothing_moves() {
    let mut track = circuit();
    track.vertices[3].xform = 1;
    track.anim_nodes = vec![oag_mesh::mesh::AnimNode {
        transform: oag_mesh::mesh::Motion::Vex(Box::default()),
        static_above: oag_vex::vex::IDENTITY,
        parent: None,
    }];
    let animated = build_track(&track).unwrap().model;
    let mut still = animated.clone();
    still.anim_nodes.clear();
    let mut out = Vec::new();

    let mut kept = TrackNormals::default();
    for seconds in [1.0, 1.0, 2.0, 2.0] {
        kept.write_view(&animated, &mut out, Mat4::IDENTITY, seconds);
    }
    assert_eq!(kept.refreshed(), 2, "one per clock value, two views each");

    let mut kept = TrackNormals::default();
    for seconds in [1.0, 2.0, 3.0] {
        kept.write_view(&still, &mut out, Mat4::IDENTITY, seconds);
    }
    assert_eq!(kept.refreshed(), 1, "no animated node: once for the race");
}

/// A view writes only the vertices it draws: those are the bits the whole model's call gives,
/// and the rest of the list stays as it was.
#[test]
fn a_span_of_the_vertices_gets_the_whole_calls_bits_and_nothing_else_moves() {
    let mut model = build_track(&circuit()).unwrap().model;
    skewed(&mut model);
    let view = Mat4::from_rotation_y(0.7);
    let mut whole = Vec::new();
    TrackNormals::default().write_view(&model, &mut whole, view, 1.0);
    assert!(whole.len() >= 3);

    let spans = [0..1, 2..whole.len()];
    let mut out = vec![[-1.0_f32; 2]; whole.len()];
    TrackNormals::default().write_view_spans(&model, &mut out, view, 1.0, &spans);
    for (index, (got, want)) in out.iter().zip(&whole).enumerate() {
        if spans.iter().any(|span| span.contains(&index)) {
            assert_eq!(
                got.map(f32::to_bits),
                want.map(f32::to_bits),
                "vertex {index}"
            );
        } else {
            assert_eq!(*got, [-1.0; 2], "vertex {index}");
        }
    }
}

/// Views that draw different spans of an animated circuit each get the bits of a fresh call,
/// at each clock value and whichever of them drew a vertex first.
#[test]
fn an_animated_vertex_is_current_for_each_view_that_draws_it() {
    let mut track = circuit();
    track.vertices[1].xform = 1;
    track.vertices[3].xform = 1;
    track.anim_nodes = vec![oag_mesh::mesh::AnimNode {
        transform: oag_mesh::mesh::Motion::Vex(Box::default()),
        static_above: oag_vex::vex::IDENTITY,
        parent: None,
    }];
    let mut model = build_track(&track).unwrap().model;
    skewed(&mut model);
    let last = model.vertices.len();
    let mut kept = TrackNormals::default();
    let mut out = Vec::new();
    for (yaw, seconds, span) in [
        (0.3_f32, 1.0_f32, 0..1),
        (2.1, 1.0, 0..last),
        (-1.2, 2.0, 1..last),
        (0.9, 2.0, 0..2),
        (0.4, 3.0, 2..last),
    ] {
        let view = Mat4::from_rotation_y(yaw);
        let spans = [span.clone()];
        kept.write_view_spans(&model, &mut out, view, seconds, &spans);
        let fresh = per_call_view_map(&model, view, seconds);
        for index in span {
            assert_eq!(
                out[index].map(f32::to_bits),
                fresh[index].map(f32::to_bits),
                "vertex {index} at yaw {yaw}, seconds {seconds}"
            );
        }
    }
}

/// Every index a draw reads is inside its span, so the coordinates it reads are written.
#[test]
fn a_draws_span_holds_every_vertex_it_indexes() {
    let model = build_track(&circuit()).unwrap().model;
    let spans = draw_vertices(&model);
    assert_eq!(spans.len(), model.draws.len());
    for (draw, span) in model.draws.iter().zip(&spans) {
        for &index in &model.indices[draw.range.start as usize..draw.range.end as usize] {
            assert!(span.contains(&(index as usize)));
        }
    }
}

/// Overlapping and touching spans join, in any order; a gap stays a gap.
#[test]
fn spans_merge_sorted_with_no_vertex_twice() {
    let mut spans = vec![9..12, 0..3, 2..5, 5..6, 20..21];
    merge_spans(&mut spans);
    assert_eq!(spans, [0..6, 9..12, 20..21]);
    let mut none = Vec::new();
    merge_spans(&mut none);
    assert!(none.is_empty());
}

/// A shine model whose last three vertices are the left airbrake flap: off the
/// hinge, with a normal that turns when the flap does.
fn flapped() -> Model {
    let mut model = build(&hull()).unwrap();
    for (i, v) in model.vertices.iter_mut().enumerate() {
        v.position = [i as f32, 1.0, -2.0];
        v.normal = [0.0, 1.0, 0.0];
    }
    model.airbrakes[0] = Some(oag_mesh::mesh::Flap {
        vertices: 3..6,
        hinge: Mat4::from_translation(Vec3::new(1.5, -0.5, -6.0)),
    });
    model
}

/// The pass rides its flap: its vertices are exactly the ones the hull's base
/// draw writes for the same angle (`Flap::swung`, one call for both), and the
/// glint's coordinates are generated from the *swung* normal. Drop the swing
/// from `write` and the positions stay where the file put them.
#[test]
fn the_extra_pass_follows_the_airbrake_flap_the_hull_deflects() {
    let model = flapped();
    let flap = model.airbrakes[0].clone().unwrap();
    let angle = 0.6;

    let (mut stowed, mut braked) = (Vec::new(), Vec::new());
    write(&model, &mut stowed, Mat4::IDENTITY, [0.0; 2], [1.0; 3]);
    write(&model, &mut braked, Mat4::IDENTITY, [angle, 0.0], [1.0; 3]);

    let mut hull_side = Vec::new();
    let span = flap.swung(&model.vertices, angle, &mut hull_side).unwrap();
    assert_eq!(span, 3..6);
    for (shine, hull) in braked[span.clone()].iter().zip(&hull_side) {
        assert_eq!(shine.position, hull.position, "the same swing, bit for bit");
        assert_eq!(shine.normal, hull.normal);
    }
    assert_ne!(braked[3].position, stowed[3].position, "the flap moved");
    assert_ne!(
        braked[3].texcoord, stowed[3].texcoord,
        "the glint reads the swung normal"
    );
    // The rest of the hull, and a flap held at zero, are untouched.
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&braked[..3]),
        bytemuck::cast_slice::<_, u8>(&stowed[..3])
    );
    assert_eq!(stowed[3].position, model.vertices[3].position);
}

/// The right flap's angle moves only the right flap: a model with one flap
/// ignores the other's angle.
#[test]
fn an_angle_for_a_flap_the_model_lacks_changes_nothing() {
    let model = flapped();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    write(&model, &mut a, Mat4::IDENTITY, [0.0; 2], [1.0; 3]);
    write(&model, &mut b, Mat4::IDENTITY, [0.0, 0.9], [1.0; 3]);
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&a),
        bytemuck::cast_slice::<_, u8>(&b)
    );
}

fn weighted_circuit() -> Model {
    let tex = |label: &str| {
        Some(std::sync::Arc::new(oag_mesh::mesh::ModelTexture::rgba8(
            label.to_string(),
            1,
            1,
            vec![255, 255, 255, 128],
            None,
        )))
    };
    let mut track = circuit();
    track.textures = vec![tex("base"), tex("other"), tex("env")];
    let mut lightmaps = Vec::new();
    let slot = oag_mesh::mesh::shine_pass::masked_slot(&mut track.textures, &mut lightmaps, 2, 1);
    track.lightmaps = lightmaps;
    track.shine_draws = vec![draw(3..6, slot)];
    track
}

/// A circuit batch carrying the alpha-weight bit draws its pass through a slot
/// pairing the chrome map with the batch's own texture, weighted by its alpha.
#[test]
fn a_weighted_circuit_batch_draws_weighted_by_its_own_textures_alpha() {
    let pass = build_track(&weighted_circuit()).unwrap();
    assert!(oag_mesh::mesh::shine_pass::is_masked(
        &pass.model,
        &pass.model.draws[0]
    ));
    assert_eq!(
        oag_mesh_render::mesh_render::encode::rows(&pass.model.materials).len(),
        1
    );
    assert_eq!(
        oag_mesh_render::mesh_render::encode::row(&pass.model.materials[0]).program[0],
        Program::ShineMask.lane()
    );
}

/// A title whose circuit pass is unweighted (Pulse's) has the loader drop the
/// pairs; the same draw is then the plain chrome map.
#[test]
fn an_unweighted_circuit_pass_draws_the_plain_chrome_map() {
    let mut track = weighted_circuit();
    oag_mesh::mesh::shine_pass::unweight(&mut track);
    let pass = build_track(&track).unwrap();
    assert!(!oag_mesh::mesh::shine_pass::is_masked(
        &pass.model,
        &pass.model.draws[0]
    ));
    assert!(oag_mesh_render::mesh_render::encode::rows(&pass.model.materials).is_empty());
}
