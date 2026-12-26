use super::super::Bounds;
use super::*;

#[test]
fn the_frame_steps_thirty_times_a_second_through_sixteen() {
    assert_eq!(frame(0.0), 0);
    assert_eq!(frame(1.0 / 30.0 + 0.001), 1);
    assert_eq!(frame(0.5), 15);
    assert_eq!(frame(15.5 / 30.0 + 0.001), 15);
    assert_eq!(frame(16.0 / 30.0 + 0.001), 0);
    assert_eq!(frame(1.0), 14);
    assert_eq!(frame(100.0), (3000 & 15) as usize);
}

#[test]
fn the_pass_names_the_odd_files() {
    assert_eq!(frame_name(0), r"Data\Tex\caustics\save.01.mip");
    assert_eq!(frame_name(15), r"Data\Tex\caustics\save.31.mip");
}

#[test]
fn the_tint_is_the_authored_triple_times_the_mesh_byte() {
    assert_eq!(colour(255), [51.0 / 255.0, 1.0, 204.0 / 255.0, 1.0]);
    assert_eq!(
        colour(204),
        [40.0 / 255.0, 204.0 / 255.0, 163.0 / 255.0, 1.0]
    );
    assert_eq!(colour(0), [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_tile_is_seventy_one_and_a_bit_units_and_height_moves_nothing() {
    let tile = 1.0 / UV_SCALE;
    let at = uv([tile, 3.0, 0.0], [0.0; 3]);
    assert!((at[0] - 1.0).abs() < 1e-6 && at[1] == 0.0);
    assert_eq!(
        uv([5.0, 0.0, 7.0], [0.0; 3]),
        uv([5.0, 90.0, 7.0], [0.0; 3])
    );
    assert_eq!(
        uv([5.0, 0.0, 7.0], [1.0, 2.0, 3.0]),
        uv([4.0, 9.0, 4.0], [0.0; 3])
    );
    assert_eq!(UV_SCALE, 0.014);
}

/// The original lights the pass with no lights, so the GE's colour is the tint times the
/// vertex colour (`MATERIALUPDATE` 7): a dim vertex takes a dim web, and a vertex that
/// authors no colour takes the whole tint.
#[test]
fn the_pass_is_the_tint_times_the_vertex_colour() {
    let dim = [25.0 / 255.0, 32.0 / 255.0, 91.0 / 255.0, 0.5];
    let pass = build(&flagged_triangle(
        [dim, [1.0; 4], [0.75, 0.78, 0.82, 1.0]],
        [0.0, 0.0, 1.0],
    ))
    .expect("a drawable pass");
    let tint = colour(51);
    let expected = |own: [f32; 4]| std::array::from_fn::<f32, 4, _>(|i| own[i] * tint[i]);
    assert_eq!(pass.model.vertices[0].colour, expected(dim));
    assert_eq!(pass.model.vertices[1].colour, expected([1.0; 4]));
    assert_eq!(pass.model.vertices[2].colour, tint);
}

/// A circuit model with one flagged opaque triangle of mesh byte 51, vertex `i` coloured
/// `colours[i]` and authoring one where `lit[i]` is zero.
fn flagged_triangle(colours: [[f32; 4]; 3], lit: [f32; 3]) -> Model {
    let vertices: Vec<GpuVertex> = (0..3)
        .map(|i| {
            let mut vertex: GpuVertex = bytemuck::Zeroable::zeroed();
            vertex.colour = colours[i];
            vertex.lit = lit[i];
            vertex
        })
        .collect();
    let draw = DrawCall {
        range: 0..3,
        texture: None,
        bounds: Bounds {
            centre: [0.0; 3],
            radius: 1.0,
        },
        moving: false,
        culled: false,
        blend: None,
        blend_state: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        depth_point: None,
        alpha_test_ref: None,
        look: Default::default(),
        writes_depth: false,
        node: None,
        chunk: None,
    };
    let mut model = Model::from_draws(
        "flagged",
        vertices,
        vec![0, 1, 2],
        vec![draw.clone()],
        [0.0; 3],
        1.0,
        1,
    );
    model.caustic.draws = vec![CausticDraw {
        draw,
        origin: [0.0; 3],
        scale: 51,
    }];
    model.caustic.frames = (0..FRAMES)
        .map(|_| Arc::new(ModelTexture::rgba8("f".into(), 1, 1, vec![255; 4], None)))
        .collect();
    model
}

/// The original redraws a flagged glass batch too, after the glass: the pass carries it after
/// every opaque redraw, naming its place in the blended list.
#[test]
fn a_flagged_blended_batch_is_redrawn_after_the_opaque_ones() {
    let mut model = flagged_triangle([[1.0; 4]; 3], [0.0; 3]);
    let mut glass = model.draws[0].clone();
    glass.range = 3..6;
    model.indices.extend([0, 1, 2]);
    model.transparent_draws = vec![glass.clone()];
    model.caustic.draws.insert(
        0,
        CausticDraw {
            draw: glass,
            origin: [0.0; 3],
            scale: 255,
        },
    );
    let pass = build(&model).expect("a drawable pass");
    assert_eq!((pass.per_frame, pass.blended_from, pass.skipped), (2, 1, 0));
    assert_eq!(&pass.sources[..2], &[0, 0]);
}

#[test]
fn the_frames_level_input_replaces_the_base_textures() {
    let mut model = flagged_triangle([[1.0; 4]; 3], [0.0; 3]);
    model.vertices[0].texcoord2 = [0.5, 70.0];
    model.caustic.level_code = 67.25;
    let pass = build(&model).expect("a drawable pass");
    assert_eq!(pass.model.vertices[0].texcoord2, [0.5, 67.25]);
}
