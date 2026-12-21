//! Draws one Zone Battle HUD effect surface of each kind through the mesh pipeline and holds the
//! pixel to the material's own law (`oag_mesh::mesh::rcs::hud_glow`), on a fixture needing no
//! game content. The expected values are that law worked out by hand for the texels here.
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh::mesh::{Model, ModelTexture, Texels};
use oag_mesh_render::mesh_render::{self, Scene};

use crate::hd_twin_blend_lit_path::{draw, model, texture};

fn surface(surface: Surface, first: Option<Arc<ModelTexture>>) -> Model {
    let mut quad = model(0, 0, true);
    quad.materials = vec![Material::of(surface)];
    quad.textures = vec![first];
    quad.lightmaps = vec![texture("mask", [255, 0, 0, 255])];
    for vertex in &mut quad.vertices {
        vertex.texcoord = [0.25, 0.5];
        vertex.lightmap_texcoord = [0.25, 0.5];
    }
    quad
}

fn near(got: [u8; 4], want: [f32; 3]) {
    for (got, want) in got.iter().zip(want) {
        let want = want.clamp(0.0, 1.0) * 255.0;
        assert!((f32::from(*got) - want).abs() < 2.5, "{got} against {want}");
    }
}

#[test]
fn each_effect_draws_its_own_colour_law() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("hud glow", &adapter)),
    )
    .expect("requesting the device");
    let at = |model: &Model, seconds: f32| {
        let mut scene = Scene::off();
        scene.fog.camera = [0.0, 0.0, 100.5];
        scene.time[0] = seconds;
        draw(&device, &queue, model, scene)
    };

    // The body: the texel's green under `Colour`, a different side of one half per channel.
    let colour = [0.4, 0.753, 0.92];
    let gauge = |colour| {
        surface(
            Surface::HudGauge {
                colour,
                flow: 2.0,
                mask_shift: 1.0,
                opacity: 1.0,
            },
            texture("glow", [255, 64, 0, 0]),
        )
    };
    let n = 64.0 / 255.0;
    near(
        at(&gauge(colour), 0.0),
        [1.0 - (1.0 - n) / 0.8, n / (2.0 * 0.247), n / (2.0 * 0.08)],
    );
    let absorb = at(&gauge([0.92, 0.98, 0.94]), 0.0);
    assert_eq!(absorb[1], 255, "ABSORB's green saturates first: {absorb:?}");

    // The rays: `Colour` under the texel, scaled by `Brightness`, the tap scrolled by `Speed`.
    let rays = surface(
        Surface::HudRays {
            colour: [0.9, 0.5, 0.3],
            brightness: 0.5,
            speed: 0.25,
        },
        Some(Arc::new(ModelTexture {
            label: "rays".into(),
            width: 2,
            height: 1,
            texels: Texels::Rgba8(vec![102, 102, 102, 255, 204, 204, 204, 255]),
            mip_count: None,
            lod_code: 0.0,
        })),
    );
    let law = |c: f32| {
        [0.9, 0.5, 0.3].map(|top: f32| {
            0.5 * if c < 0.5 {
                1.0 - (1.0 - top) / (2.0 * c)
            } else {
                top / (2.0 * (1.0 - c))
            }
        })
    };
    near(at(&rays, 0.0), law(0.4));
    near(at(&rays, 2.0), law(0.8));
}
