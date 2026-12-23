//! A packed eye's glow reaches as far in the picture as the whole picture's.

use super::*;
use crate::reach_fixture::{PACKINGS, drawn_size, half_widths, output, paint_spot};
use crate::split_fixture::device;

const PICTURE: (u32, u32) = (960, 544);

/// The half-widths of the glow round one spot, the picture drawn with `share` of its columns and
/// rows.
fn glow(device: &wgpu::Device, queue: &wgpu::Queue, share: (f32, f32)) -> [f32; 2] {
    let size = drawn_size(PICTURE, share);
    let params = Params {
        exposure_scale: 0.4,
        exposure_max: 12.0,
        exposure_speed: 0.1,
        bloom_factor: 1.0,
        bloom_gate: 0.2,
        exposure: Exposure::Held(1.0),
    };
    let chain =
        Chain::new(device, wgpu::TextureFormat::Rgba8Unorm, size, params).expect("pipelines build");
    paint_spot(queue, chain.scene_texture(), share, 0.75);
    let out = output(device, size);
    let view = out.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    chain.prepare_right_eye(device, queue);
    chain.run_eye(
        (device, queue),
        &mut encoder,
        &view,
        ((0.0, 0.0), size, share),
        0.0,
        false,
    );
    queue.submit(Some(encoder.finish()));
    half_widths(device, queue, &out, share)
}

/// Fails when the gate's and the blurs' taps are spaced by the eye's texels alone.
#[test]
fn a_packed_eyes_glow_reaches_as_far_as_the_pictures() {
    let Some((device, queue)) = device() else {
        return;
    };
    let whole = glow(&device, &queue, (1.0, 1.0));
    let mut off = Vec::new();
    for (name, share) in PACKINGS {
        let eye = glow(&device, &queue, share);
        println!("2048 {name}: {eye:?} against {whole:?}");
        // A texel of the quarter target is four pixels of this picture.
        for axis in 0..2 {
            if (eye[axis] - whole[axis]).abs() > 4.0 {
                off.push(format!(
                    "{name}, axis {axis}: {} against {}",
                    eye[axis], whole[axis]
                ));
            }
        }
    }
    assert!(off.is_empty(), "{off:?}");
}
