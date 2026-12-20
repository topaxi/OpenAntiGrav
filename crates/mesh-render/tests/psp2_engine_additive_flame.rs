//! 2048's `2048_engine_additive` program on a fixture needing no game content: the colour is the
//! colour tap squared times `rgb_Scale`, the vertex ramp and the alpha, and the alpha is the
//! facing gradient's own (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The engine
//! additive draws"). Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use oag_display::scene_store::SceneStore;
use oag_gpu::formats::SCENE_FORMAT;
use oag_mesh::mesh::{Flame, Model, ModelTexture, Texels};
use oag_mesh_render::mesh_render::Scene;
use oag_rcs::rcsmodel::Factor;

use crate::hd_holo_billboard_lit_path::draw_into;

fn picture(label: &str, texel: [u8; 4]) -> Arc<ModelTexture> {
    Arc::new(ModelTexture {
        label: label.into(),
        width: 1,
        height: 1,
        texels: Texels::Rgba8(texel.to_vec()),
        mip_count: None,
        lod_code: 0.0,
    })
}

fn fixture(gradient_alpha: u8) -> Model {
    let mut model = crate::hd_flame_encoded_tap::model(128);
    model.flame = Some(Flame {
        rim_power: 0.0,
        rim_scale: 0.0,
        rim_min: 0.0,
        alpha_scale: 0.0,
        colour_scale: 10.0,
        scroll_speed: 3.0,
        facing_gradient: true,
    });
    model.pad_masks = vec![Some(picture("facing_gradient", [0, 0, 0, gradient_alpha]))];
    model.transparent_draws[0].blend_state = Some(oag_mesh::mesh::rcs::blend_state(
        Factor::SrcAlpha,
        Factor::One,
    ));
    for vertex in &mut model.vertices {
        vertex.colour = [1.0, 1.0, 1.0, 0.5];
    }
    model
}

/// Texel 128 is 0.502, squared 0.252; times `rgb_Scale` 10, the ramp 0.5 and the gradient's alpha
/// 0.5 is 0.63, and the additive blend multiplies by that alpha again: 0.315. Halving the
/// gradient's alpha quarters it: 0.079.
#[test]
fn the_flame_is_the_tap_squared_times_scale_ramp_and_gradient_alpha_twice() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let mut scene = Scene::off();
    scene.fog.camera = [0.0, 0.0, 100.5];
    let at = |alpha| {
        draw_into(
            &device,
            &queue,
            &fixture(alpha),
            scene,
            SCENE_FORMAT,
            SceneStore::Computed,
        )[0]
    };
    let half = at(128);
    let quarter = at(64);
    assert!((half - 0.315).abs() < 0.02, "gradient alpha 0.5: {half}");
    assert!(
        (quarter - 0.079).abs() < 0.01,
        "gradient alpha 0.25: {quarter}"
    );
}
