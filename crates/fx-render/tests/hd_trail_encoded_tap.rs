//! Wipeout HD's engine-trail tube on HD's race target: its two colour taps are
//! sRGB-decoded on fetch before the scene stores the encoded product.
//!
//! Units 0 and 1 of the tube's live draws carry gamma nibble 7 (RGB decoded,
//! alpha raw; `docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md`, "The
//! trail's colour taps are decoded on fetch"), and the packer encodes the
//! program's output before the blend, so a uniform texel `t` stores in
//! proportion to `enc(dec(t)) = t`: half the texel, half the stored colour,
//! whatever the fades and the blend do to both alike. Raw taps would store in
//! proportion to `t^(1/2.2)`. The ratio of two draws is what is pinned, so the
//! facing and depth fades need no exact value.
//!
//! **Skips when there is no adapter.**

use crate::target::{self, Target};
use oag_core::math::Vec3;
use oag_display::scene_store::SceneStore;
use oag_fx::exhaust::{self, FlareTexture};
use oag_gpu::formats::SCENE_FORMAT;
use oag_mesh_render::mesh_render::Velocity;

/// 32 half-float texels are one 256-byte row, the copy's alignment.
const WIDTH: u32 = 32;

fn half_to_f32(bits: u16) -> f32 {
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x3ff);
    match exponent {
        0 => mantissa * 2f32.powi(-24),
        _ => (1.0 + mantissa / 1024.0) * 2f32.powi(exponent - 15),
    }
}

fn uniform(grey: u8, alpha: u8) -> FlareTexture {
    FlareTexture {
        width: 4,
        height: 4,
        rgba: [grey, grey, grey, alpha].repeat(16),
        mips: Vec::new(),
        lod_bias: 0.0,
    }
}

fn vertex(position: [f32; 3]) -> exhaust::TrailVertex {
    exhaust::TrailVertex {
        position,
        // Facing the camera, so the fin's edge-on fade is 1.
        normal: [0.0, 0.0, 1.0],
        colour: [1.0, 1.0, 1.0, 1.0],
        texcoord: [0.0, 0.0],
        // The blue-to-red mix: none, so the colour is the blue texture's.
        lit: 0.0,
    }
}

/// Draws one full-width triangle of the tube with both textures a uniform
/// `grey` (the noise's alpha 0, the coverage's 255) into a scene target of `store`
/// cleared to black, and returns the stored red channel.
fn stored(device: &wgpu::Device, queue: &wgpu::Queue, store: SceneStore, grey: u8) -> f32 {
    let mut pipeline = oag_fx_render::exhaust::Pipeline::new(
        device,
        queue,
        SCENE_FORMAT,
        store,
        &uniform(255, 255),
        &uniform(grey, 0),
        Some(&uniform(grey, 255)),
        exhaust::TRAIL_BLEND,
        1,
        Velocity::None,
        false,
    );
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let trail = [
        vertex([-3.0, -1.0, 0.5]),
        vertex([3.0, -1.0, 0.5]),
        vertex([0.0, 3.0, 0.5]),
    ];
    pipeline.upload(
        queue,
        &identity,
        Vec3::new(0.0, 0.0, 10.0),
        &[],
        &[],
        &trail,
    );
    let target = Target::new(device, SCENE_FORMAT, (WIDTH, 1));
    let mut encoder = device.create_command_encoder(&Default::default());
    target.draw(&mut encoder, [0.0; 3], 1.0, |pass| {
        pipeline.draw(pass, pipeline.drawn())
    });
    let bytes = target.read(device, queue, encoder);
    // The middle texel of the row, which the triangle covers.
    let at = (WIDTH / 2 * 8) as usize;
    half_to_f32(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

#[test]
fn hds_trail_taps_are_decoded_before_the_encoded_store() {
    let Some((device, queue)) = target::device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let full = stored(&device, &queue, SceneStore::Encoded, 255);
    let half = stored(&device, &queue, SceneStore::Encoded, 128);
    assert!(full > 0.05, "the tube drew nothing: {full}");
    let ratio = half / full;
    // Decoded on fetch: 128/255 = 0.502. Raw: 0.502^(1/2.2) = 0.731.
    assert!((ratio - 0.502).abs() < 0.02, "{half} / {full} = {ratio}");
}

/// 2048's program squares its taps and Omega's textures are sRGB-typed, and neither program fades
/// the tube by window depth: a white texel stores at its full value where HD's, half way into
/// the depth range, stores at `0.375` of it
/// (`docs/ghidra/functions/vita-2048-eu-v104/exhaust.md`, "The ribbon of an HD-era craft").
#[test]
fn the_2048_era_taps_are_decoded_and_no_depth_fade_is_taken() {
    let Some((device, queue)) = target::device() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    // 128/255 squared, and through the sRGB curve.
    for (store, expected) in [
        (SceneStore::Squared, 0.252),
        (SceneStore::SrgbTexels, 0.216),
    ] {
        let full = stored(&device, &queue, store, 255);
        let half = stored(&device, &queue, store, 128);
        assert!((full - 1.0).abs() < 0.01, "{store:?}: {full}");
        assert!((half - expected).abs() < 0.01, "{store:?}: {half}");
    }
}
