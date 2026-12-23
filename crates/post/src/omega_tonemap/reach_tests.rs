//! A packed eye's glow reaches as far in the picture as the whole picture's.

use super::tests::params;
use super::*;
use crate::reach_fixture::{PACKINGS, drawn_size, half_widths, output, paint_spot};
use crate::split_fixture::device;

const PICTURE: (u32, u32) = (960, 540);

/// The half-widths of the glow round one spot, the picture drawn with `share` of its columns and
/// rows.
fn glow(device: &wgpu::Device, queue: &wgpu::Queue, share: (f32, f32)) -> [f32; 2] {
    let size = drawn_size(PICTURE, share);
    let params = Params {
        composite: Composite {
            bloom: Some(Bloom {
                threshold: 0.02,
                offset: 0.1,
                scale: 1.0,
                power: 1.0,
                alpha_scale: 0.0,
                blend_factors: [1.23, 0.95, 0.9, 0.85],
            }),
            ..Composite::NONE
        },
        ..params()
    };
    let chain = Chain::new(device, wgpu::TextureFormat::Rgba8Unorm, size, params)
        .expect("the chain builds");
    paint_spot(queue, chain.scene_texture(), share, 1.0);
    let out = output(device, size);
    let view = out.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    chain.run_eye(
        (device, queue),
        &mut encoder,
        &view,
        ((0.0, 0.0), size, share),
        None,
        false,
    );
    queue.submit(Some(encoder.finish()));
    half_widths(device, queue, &out, share)
}

/// Fails when the levels take their shape from the eye rather than the picture.
#[test]
fn a_packed_eyes_glow_reaches_as_far_as_the_pictures() {
    let Some((device, queue)) = device() else {
        return;
    };
    let whole = glow(&device, &queue, (1.0, 1.0));
    let mut off = Vec::new();
    for (name, share) in PACKINGS {
        let eye = glow(&device, &queue, share);
        println!("omega {name}: {eye:?} against {whole:?}");
        // A texel of level 0 is a pixel of this picture; the eye's own pixel is two on the
        // axis it halves.
        for axis in 0..2 {
            if (eye[axis] - whole[axis]).abs() > 2.0 {
                off.push(format!(
                    "{name}, axis {axis}: {} against {}",
                    eye[axis], whole[axis]
                ));
            }
        }
    }
    assert!(off.is_empty(), "{off:?}");
}
