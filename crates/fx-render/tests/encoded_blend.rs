//! An additive draw into the scene target, stored encoded and stored as computed.
//!
//! Wipeout HD's console packs a scene draw to sRGB before the blend unit adds it
//! (`docs/rendering/hd-track-tone.md`, "HD's blends combine encoded values"), so a
//! grey add lifts every channel of what is stored by the same encoded amount,
//! whatever it lands on. The screen flash is the plainest additive draw there is:
//! one full-screen quad, `SRC_ALPHA`/`ONE`, colour authored in display values.
//!
//! **Skips when there is no adapter.**

use crate::target::{self, Target};
use oag_display::scene_store::SceneStore;
use oag_fx_render::flash::Pipeline;
use oag_gpu::formats::SCENE_FORMAT;
use oag_mesh_render::mesh_render::Velocity;

/// 32 half-float texels are one 256-byte row, the copy's alignment.
const WIDTH: u32 = 32;

/// What is stored before the flash: three different channels, so a lift that
/// depends on what it lands on shows as three different lifts.
const BEHIND: [f64; 3] = [0.2, 0.5, 0.8];

/// The flash's authored grey, in display values.
const GREY: f32 = 0.3;

fn half_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * mantissa * 2f32.powi(-24),
        31 => sign * f32::INFINITY,
        _ => sign * (1.0 + mantissa / 1024.0) * 2f32.powi(exponent - 15),
    }
}

/// Clears a scene-format target to [`BEHIND`], draws a [`GREY`] flash built for
/// `store` and returns the first texel's RGB.
fn flash_over(store: SceneStore) -> Option<[f32; 3]> {
    let (device, queue) = target::device()?;
    let mut flash = Pipeline::new(&device, SCENE_FORMAT, store, 1, Velocity::None);
    flash.upload(&queue, Some([GREY, GREY, GREY, 1.0]));
    let target = Target::new(&device, SCENE_FORMAT, (WIDTH, 1));
    let mut encoder = device.create_command_encoder(&Default::default());
    target.draw(&mut encoder, BEHIND, 1.0, |pass| {
        flash.draw(pass, flash.drawn())
    });
    let bytes = target.read(&device, &queue, encoder);
    let channel = |i: usize| half_to_f32(u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]));
    Some([channel(0), channel(1), channel(2)])
}

fn lifts(texel: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|c| texel[c] - BEHIND[c] as f32)
}

/// Stored encoded, the grey adds its display value to every channel alike.
#[test]
fn an_encoded_scene_adds_the_display_value_whatever_it_lands_on() {
    let Some(texel) = flash_over(SceneStore::Encoded) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    for lift in lifts(texel) {
        assert!((lift - GREY).abs() < 4e-3, "{texel:?}: lift {lift}");
    }
}

/// Stored as computed, the same flash adds its linear value, `0.3^2.2`: the
/// law the encoded store replaces on HD, and still Omega's.
#[test]
fn a_computed_scene_adds_the_linear_value() {
    let Some(texel) = flash_over(SceneStore::Computed) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    for lift in lifts(texel) {
        assert!(
            (lift - GREY.powf(2.2)).abs() < 4e-3,
            "{texel:?}: lift {lift}"
        );
    }
}
