use super::*;
use std::sync::Arc;

fn texture(label: &str, texels: Texels) -> ModelTexture {
    ModelTexture {
        label: label.to_string(),
        width: 2,
        height: 1,
        texels,
        mip_count: None,
        lod_code: 0.0,
    }
}

/// A listed name matches the embedded file name without its extension, in any case, and not a
/// longer name that merely starts with it (`Seagull` is not `sea`).
#[test]
fn a_label_matches_by_stem() {
    assert!(names_match("NewSeaTest.tga", "NewSeaTest"));
    assert!(names_match("data\\x\\newseatest.TGA", "NewSeaTest.tga"));
    assert!(names_match("sea.tga", "sea"));
    assert!(!names_match("rich_Seagull.tga", "sea"));
    assert!(!names_match("SeaRock.tga", "sea"));
    assert!(!names_match("AAdc_waterFoam.tga", "AAdc_Water"));
}

/// The colour is the base level's mean, from either texel form; a compressed form is unread.
#[test]
fn the_colour_is_the_texture_s_mean() {
    let rgba = texture("a", Texels::Rgba8(vec![255, 0, 0, 255, 0, 255, 0, 255]));
    assert_eq!(mean_colour(&rgba), Some([0.5, 0.5, 0.0]));
    let chain = texture(
        "b",
        Texels::Chain(vec![vec![0, 0, 255, 255, 0, 0, 255, 255], vec![9, 9, 9, 9]]),
    );
    assert_eq!(mean_colour(&chain), Some([0.0, 0.0, 1.0]));
    assert_eq!(mean_colour(&texture("c", Texels::Rgba8(Vec::new()))), None);
}

/// The taps are HD's sea law in the world's units: the first scrolls `u` only, the second runs
/// the opposite way, 1.15 times the scale, and both scales are per world unit.
#[test]
fn the_taps_are_the_sea_s_two_in_world_units() {
    let [first, second] = taps([0.0, 0.0], WAVE_SIZE);
    let k = 1.0 / WAVE_SIZE;
    assert_eq!(first.scale, [k, k]);
    assert_eq!(first.scroll, [0.05, 0.0]);
    assert!((second.scale[0] + 1.15 * k).abs() < 1e-9 && (second.scale[1] - 1.15 * k).abs() < 1e-9);
    // One tile of world apart is one tile of the map: the world's `x` is the coordinate.
    let at = |t: &Tap, x: f32| t.at([x, 0.0], 0.0)[0];
    assert!((at(&first, WAVE_SIZE) - at(&first, 0.0) - 1.0).abs() < 1e-5);
}

/// An upward normal gets `+x` as its tangent with the bitangent unflipped; a normal along `x`
/// falls back to `+z`. A dropped `w` or an unnormalised tangent would change these bytes.
#[test]
fn the_tangent_is_world_x_made_perpendicular() {
    let bytes = |n| packed_tangent(n).to_le_bytes();
    assert_eq!(bytes([0.0, 1.0, 0.0]), [255, 128, 128, 255]);
    assert_eq!(bytes([1.0, 0.0, 0.0]), [128, 128, 255, 255]);
    let leaning = bytes([0.6, 0.8, 0.0]);
    assert_eq!(leaning[3], 255);
    assert!(leaning[0] < 255 && leaning[1] < 128, "{leaning:?}");
}

use super::super::{AnimTrack, Bounds, GpuVertex};

/// A level sheet of two triangles over `[0, 200]` on `x` and `z`, one texture `"sea"`, whose
/// texture coordinate is `uv(x, z)` and whose batch carries `track` (or none).
fn sheet(uv: impl Fn(f32, f32) -> [f32; 2], track: Option<oag_vex::vex::TexTransform>) -> Model {
    let corner = |x: f32, z: f32| GpuVertex {
        quake: 0.0,
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        colour: [1.0; 4],
        texcoord: uv(x, z),
        lightmap_texcoord: [0.0; 2],
        lit: 1.0,
        anim: u32::from(track.is_some()),
        xform: 0,
        sun_mask: 1.0,
        slots: slots::DEFAULT,
        specular_exponent: crate::mesh::DEFAULT_SPECULAR_EXPONENT,
        glow: 0.0,
        texcoord2: [0.0; 2],
        tangent: 0,
        depth_bias: 0.0,
    };
    let mut model = Model::none("water flow sheet");
    model.vertices = vec![
        corner(0.0, 0.0),
        corner(200.0, 0.0),
        corner(200.0, 200.0),
        corner(0.0, 200.0),
    ];
    model.indices = vec![0, 1, 2, 0, 2, 3];
    model.draws = vec![DrawCall {
        look: Default::default(),
        writes_depth: true,
        moving: false,
        blend: None,
        blend_state: None,
        depth_point: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        culled: false,
        range: 0..6,
        texture: Some(0),
        bounds: Bounds {
            centre: [100.0, 0.0, 100.0],
            radius: 150.0,
        },
        node: None,
        chunk: None,
        alpha_test_ref: None,
    }];
    model.textures = vec![Some(Arc::new(texture(
        "sea.tga",
        Texels::Rgba8(vec![64; 4]),
    )))];
    model.anim_tracks = track.into_iter().map(AnimTrack::Psp).collect();
    model
}

/// An offset track running from nothing to `end` (1/256 units) over `frames` 60 Hz frames, its
/// scale held at one.
fn ramp(end: (i16, i16), frames: u16) -> oag_vex::vex::TexTransform {
    let track = |times: Vec<u16>, values: Vec<(i16, i16)>| oag_vex::vex::TexTransformTrack {
        times,
        values,
    };
    oag_vex::vex::TexTransform {
        offset: track(vec![0, frames], vec![(0, 0), end]),
        scale: track(vec![frames], vec![(256, 256)]),
        seconds_per_key: 1.0 / 60.0,
        loop_seconds: f32::from(frames) / 60.0 * 1.1,
        step: false,
    }
}

/// The two taps `enhanced` laid on the sheet's batch, read back from the glow table the way
/// the shader reads them.
fn laid_taps(model: &Model) -> [Tap; 2] {
    let entry = (model.vertices[0].slots >> slots::MATERIAL_SHIFT) as usize;
    assert_ne!(entry, 0, "the sheet is tagged");
    let tap = |e: &crate::mesh::material::Material| match e.surface {
        crate::mesh::material::Surface::WaterTap {
            scale,
            scroll,
            weight,
            ..
        } => Tap {
            scale,
            scroll,
            weight,
        },
        other => panic!("not a tap: {other:?}"),
    };
    [
        tap(&model.materials[entry]),
        tap(&model.materials[entry + 1]),
    ]
}

/// The wave pattern moves by what the original's own texture does. The expectation is worked
/// from the texture mapping alone: the original samples `uv + offset(t)`, so a texel that sat at
/// `uv = c` at time zero sits where `uv = c - offset(t)` at `t`, and the world point of a
/// texture coordinate is read off the sheet's own `uv(x, z)`. Both taps then fetch, at that
/// moved point, what the still-water taps fetched at the point of origin.
fn pattern_moves_like_the_texture(
    uv: impl Fn(f32, f32) -> [f32; 2],
    world_of_uv: impl Fn([f32; 2]) -> [f32; 2],
    end: (i16, i16),
    frames: u16,
) {
    let mut moving = sheet(&uv, Some(ramp(end, frames)));
    enhanced(&mut moving, &["sea"]);
    let mut still = sheet(&uv, None);
    enhanced(&mut still, &["sea"]);
    let seconds = 0.5 * f32::from(frames) / 60.0;
    let offset = [
        seconds * f32::from(end.0) / 256.0 / (f32::from(frames) / 60.0),
        seconds * f32::from(end.1) / 256.0 / (f32::from(frames) / 60.0),
    ];
    let origin = [60.0, 90.0];
    let at = uv(origin[0], origin[1]);
    let moved = world_of_uv([at[0] - offset[0], at[1] - offset[1]]);
    for (flowing, held) in laid_taps(&moving).iter().zip(laid_taps(&still)) {
        let a = flowing.at(moved, seconds);
        let b = held.at(origin, seconds);
        assert!(
            (a[0] - b[0]).abs() < 1.0e-4 && (a[1] - b[1]).abs() < 1.0e-4,
            "{a:?} against {b:?}"
        );
    }
}

#[test]
fn the_waves_travel_the_way_the_authored_offset_carries_the_texture() {
    // One tile every 100 units, the offset running along `v`: the texture, and so the waves,
    // go towards smaller `z`.
    pattern_moves_like_the_texture(
        |x, z| [x / 100.0, z / 100.0],
        |uv| [uv[0] * 100.0, uv[1] * 100.0],
        (0, 128),
        60,
    );
}

#[test]
fn a_mirrored_texture_coordinate_turns_the_flow_with_it() {
    // `u` runs against `x`: a texture offset along `u` is a flow along `x` the other way round.
    pattern_moves_like_the_texture(
        |x, z| [-x / 100.0, z / 100.0],
        |uv| [-uv[0] * 100.0, uv[1] * 100.0],
        (64, 0),
        90,
    );
}

/// The velocity is the one the pattern has at its first key time to its last, steady: the
/// track's wrap, which steps the picture back by what the ramp left out, is not played.
#[test]
fn the_flow_is_the_ramp_s_rate_in_world_units_a_second() {
    let mut model = sheet(|x, z| [x / 100.0, z / 100.0], Some(ramp((0, 128), 60)));
    let range = 0..6;
    let (flow, spread) = flow_of(&model, std::slice::from_ref(&range));
    assert!(
        flow[0].abs() < 1.0e-3 && (flow[1] + 50.0).abs() < 1.0e-3,
        "{flow:?}"
    );
    assert!(spread < 1.0e-3);
    enhanced(&mut model, &["sea"]);
    let [first, _] = laid_taps(&model);
    let k = 1.0 / WAVE_SIZE;
    assert!(
        (first.scroll[1] - 50.0 * k).abs() < 1.0e-6,
        "{:?}",
        first.scroll
    );
}

/// A surface with no authored track, or a track that does not run steadily, keeps the taps the
/// sea law gives: the drift and nothing else.
#[test]
fn a_surface_with_no_steady_track_keeps_the_still_taps() {
    let expected = Tap::sea();
    let k = 1.0 / WAVE_SIZE;
    let mut stepped = ramp((0, 128), 60);
    stepped.step = true;
    let mut scaled = ramp((0, 128), 60);
    scaled.scale.values = vec![(512, 256)];
    let mut bent = ramp((0, 128), 60);
    bent.offset.times = vec![0, 30, 60];
    bent.offset.values = vec![(0, 0), (0, 100), (0, 128)];
    for track in [None, Some(stepped), Some(scaled), Some(bent)] {
        let mut model = sheet(|x, z| [x / 100.0, z / 100.0], track);
        enhanced(&mut model, &["sea"]);
        for (laid, original) in laid_taps(&model).iter().zip(expected) {
            assert_eq!(laid.scroll, original.scroll);
            assert_eq!(laid.scale, [original.scale[0] * k, original.scale[1] * k]);
        }
    }
}

/// A blended and a cutout batch of a listed texture become opaque water, as a solid one does, and
/// a blended batch of another texture stays where it was.
#[test]
fn a_blended_batch_of_a_listed_texture_is_water_too() {
    let blended = |model: &mut Model| {
        let mut draw = model.draws.pop().expect("the sheet's one draw");
        draw.blend = Some(oag_vex::vex::BlendClass::AlphaOver);
        draw.depth_point = Some(crate::mesh::DepthPoint::ViewDepth([100.0, 0.0, 100.0]));
        model.transparent_draws.push(draw);
    };
    let mut model = sheet(|x, z| [x, z], None);
    blended(&mut model);
    let report = enhanced(&mut model, &["sea"]);
    assert_eq!((report.draws, report.vertices), (1, 4));
    assert!(model.transparent_draws.is_empty());
    assert_eq!(model.draws.len(), 1);
    assert!(model.draws[0].blend.is_none() && model.draws[0].depth_point.is_none());

    let mut cutout = sheet(|x, z| [x, z], None);
    let mut draw = cutout.draws.pop().expect("the sheet's one draw");
    draw.alpha_test_ref = Some(0.5);
    cutout.alpha_tested_draws.push(draw);
    assert_eq!(enhanced(&mut cutout, &["sea"]).draws, 1);
    assert!(cutout.alpha_tested_draws.is_empty() && cutout.draws[0].alpha_test_ref.is_none());

    let mut other = sheet(|x, z| [x, z], None);
    blended(&mut other);
    assert_eq!(enhanced(&mut other, &["foam"]).draws, 0);
    assert_eq!((other.draws.len(), other.transparent_draws.len()), (0, 1));
}

/// The mirror takes what stands above the water, and with a reach only what stands near it.
#[test]
fn a_mirror_with_a_reach_leaves_out_what_stands_farther_away() {
    let mut model = sheet(|x, z| [x, z], None);
    enhanced(&mut model, &["sea"]);
    for (x, y) in [(300.0, 10.0), (900.0, 10.0), (300.0, -10.0)] {
        let first = model.vertices.len() as u32;
        let start = model.indices.len() as u32;
        for (dx, dz) in [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)] {
            let mut v = model.vertices[0];
            v.slots = slots::DEFAULT;
            v.position = [x + dx, y, dz];
            model.vertices.push(v);
        }
        model.indices.extend(first..first + 3);
        let mut draw = model.draws[0].clone();
        draw.range = start..start + 3;
        draw.texture = None;
        model.draws.push(draw);
    }
    assert_eq!(reflected(&model, 0.0, None).draws.len(), 2);
    let near = reflected(&model, 0.0, Some(400.0));
    assert_eq!(near.draws.len(), 1);
    assert_eq!(near.draws[0].range, model.draws[1].range);
}
