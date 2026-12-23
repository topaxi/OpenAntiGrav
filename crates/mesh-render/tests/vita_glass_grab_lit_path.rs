//! What Vineta K's tunnel glass makes of the texel it reads from the behind-the-glass target,
//! drawn through the mesh pipeline on a fixture needing no game content.
//!
//! 2048's target is a plain 8-bit surface its programs write linear light to, and
//! `mt_tunnelrefraction` squares the texel it reads there
//! (`docs/ghidra/functions/vita-2048-eu-v104/refraction-pass.md`, "The target holds linear light
//! and the glass squares it"): `W * scale * D.a * G^2`. HD's and Omega's programs take `G` itself.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_display::scene_store::SceneStore;
use oag_gpu::formats::SCENE_FORMAT;
use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::Scene;

use crate::hd_flame_encoded_tap::model;
use crate::hd_holo_billboard_lit_path::draw_over;
use crate::zone_recolour::gpu;

/// A black pane whose grab is weighted by `weight` alone, so what is drawn is the grab.
fn pane(weight: [f32; 3]) -> Model {
    let mut pane = model(0);
    pane.flame = None;
    pane.draws = std::mem::take(&mut pane.transparent_draws);
    for vertex in &mut pane.vertices {
        vertex.slots = slots::DEFAULT | slots::REFRACTION | (1 << slots::MATERIAL_SHIFT);
    }
    pane.materials = vec![Material::of(Surface::Refraction {
        weight,
        picture: false,
        diffuse_colour: Some(1.0),
        picture_scale: 1.0,
        bent: false,
    })];
    pane
}

/// `0.5`, `1.0` and `2.0` as binary16.
const HALF: u16 = 0x3800;
const ONE: u16 = 0x3c00;
const TWO: u16 = 0x4000;

/// A 1x1 float target holding the binary16 `value`.
fn target(device: &wgpu::Device, queue: &wgpu::Queue, value: u16) -> wgpu::TextureView {
    let extent = wgpu::Extent3d {
        width: 1,
        height: 1,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("behind the glass"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let texel = [value, value, value, ONE].map(u16::to_le_bytes);
    queue.write_texture(
        texture.as_image_copy(),
        texel.as_flattened(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: None,
        },
        extent,
    );
    texture.create_view(&Default::default())
}

/// A picture-less pane adds `2 * weight * grab`. With a target of `0.5` and a weight of `0.5`
/// that is `0.5` where the program takes the texel and `0.25` where it squares it, and a target
/// past white reads as white on 2048's 8-bit surface. Drop the square in `refraction.wesl` and
/// the first 2048 reading is `0.5`; drop the clamp and the second is `4`.
#[test]
fn only_2048s_glass_squares_the_texel_it_grabs() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut scene = Scene::off();
    scene.fog.camera = [0.0, 0.0, 100.5];
    let pane = pane([0.5; 3]);
    let at = |value, store| {
        let glass = target(&device, &queue, value);
        draw_over(
            &device,
            &queue,
            &pane,
            scene,
            (SCENE_FORMAT, store),
            Some(&glass),
        )[0]
    };
    for (value, store, wanted) in [
        (HALF, SceneStore::Squared, 0.25),
        (TWO, SceneStore::Squared, 1.0),
        (HALF, SceneStore::SrgbTexels, 0.5),
        (HALF, SceneStore::Computed, 0.5),
    ] {
        let got = at(value, store);
        assert!(
            (got - wanted).abs() < 0.01,
            "a target of {value:#x} under {store:?}: {got}, wanted {wanted}"
        );
    }
}

/// A 2x1 float target, black on the left and white on the right.
fn split_target(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let extent = wgpu::Extent3d {
        width: 2,
        height: 1,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("behind the glass"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let texels = [[0, 0, 0, ONE], [ONE, ONE, ONE, ONE]].map(|t: [u16; 4]| t.map(u16::to_le_bytes));
    queue.write_texture(
        texture.as_image_copy(),
        texels.as_flattened().as_flattened(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(16),
            rows_per_image: None,
        },
        extent,
    );
    texture.create_view(&Default::default())
}

/// `mt_tunnelrefraction` pushes its sample point one unit along the normal its A/G map bends
/// (`x` in alpha, `y` in green). The pane's frame is tangent `+x` and normal `+z`, and the
/// matrix puts a flat normal's sample on the target's black half and a `+x` one's on the white.
/// Dropping the bent normal in `refraction.wesl` or the A/G decode in `shade.wesl` leaves both
/// readings black.
#[test]
fn a_tilted_normal_map_texel_moves_the_texel_the_glass_grabs() {
    let Some((device, queue)) = gpu() else {
        return;
    };
    let mut scene = Scene::off();
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene.refraction = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [-0.5, 0.0, 0.0, 1.0],
    ];
    scene.sea_reflection = [0.0, 0.0, 1.0, 1.0];
    let at = |alpha| {
        let mut pane = pane([0.5; 3]);
        let Surface::Refraction { bent, .. } = &mut pane.materials[0].surface else {
            unreachable!("the fixture's one look is glass");
        };
        *bent = true;
        // Tangent `+x`, bitangent scale `+1`.
        for vertex in &mut pane.vertices {
            vertex.tangent = u32::from_le_bytes([255, 128, 128, 255]);
        }
        pane.pad_masks = vec![Some(Arc::new(ModelTexture {
            label: "NormalAndSpecular".into(),
            width: 1,
            height: 1,
            texels: Texels::Rgba8(vec![0, 128, 0, alpha]),
            mip_count: None,
            lod_code: 0.0,
        }))];
        let glass = split_target(&device, &queue);
        draw_over(
            &device,
            &queue,
            &pane,
            scene,
            (SCENE_FORMAT, SceneStore::Computed),
            Some(&glass),
        )[0]
    };
    let flat = at(128);
    let tilted = at(255);
    assert!(
        flat < 0.1,
        "a flat texel samples along the vertex normal: {flat}"
    );
    assert!(
        tilted > 0.9,
        "a tilted texel samples along the bent normal: {tilted}"
    );
}
