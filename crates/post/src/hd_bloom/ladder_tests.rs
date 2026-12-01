//! The luminance ladder on the GPU: which texels its taps read, and the curve it encodes
//! a scene of linear light with. Both claims hold whatever a GPU's filter rounds to: the
//! skipped texels are never read, and the two curves are six bytes apart.

use super::*;
use crate::split_fixture::{device, frame};

/// Forced-rate adaptation and a gate that does nothing: only the ladder is under test.
fn tuned(store: SceneStore, adapt_srgb: bool) -> Params {
    Params {
        alpha_contribution: 0.0,
        frame_contribution: 0.0,
        adaption_rate: 1.0,
        store,
        eight_bit: store == SceneStore::Encoded,
        adapt_srgb,
        ..super::tests::params()
    }
}

/// Writes `texel(x, y)` into the scene, `N` bytes a texel.
fn write_scene<const N: usize>(
    queue: &wgpu::Queue,
    chain: &Chain,
    (width, height): (u32, u32),
    texel: impl Fn(u32, u32) -> [u8; N],
) {
    let bytes: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| texel(x, y))
        .collect();
    queue.write_texture(
        chain.scene_texture().as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * N as u32),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

/// The adapted luma of one run over the scene as written.
fn adapted(device: &wgpu::Device, queue: &wgpu::Queue, chain: &Chain, size: (u32, u32)) -> f32 {
    let output = frame(device);
    let view = output.create_view(&Default::default());
    chain.settle_again();
    let mut encoder = device.create_command_encoder(&Default::default());
    chain.run(queue, &mut encoder, &view, (0.0, 0.0), size, None);
    queue.submit(Some(encoder.finish()));
    chain.adapted(device, queue)
}

/// **One tap a texel, not a mean.** A 72x72 scene runs 36, 18, 9, 4, 2 and 1. The tap
/// from 9 to 4 texels reads rows and columns 0 to 3 and 5 to 8, never the fifth: a bright
/// cross over exactly that row and column (scene texels 32 to 39) is not in the readback,
/// which is the flat byte 102 around it. An exact mean reads the cross, 134.
#[test]
fn a_tap_drops_what_the_originals_ladder_drops() {
    let Some((device, queue)) = device() else {
        return;
    };
    let size = (72, 72);
    let chain = Chain::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        size,
        tuned(SceneStore::Encoded, false),
        Glow::Suppressed,
    )
    .expect("pipelines build");
    let cross = |at: u32| (32..40).contains(&at);
    write_scene(&queue, &chain, size, |x, y| {
        let byte = if cross(x) || cross(y) { 255 } else { 102 };
        [byte, byte, byte, 0]
    });
    let got = adapted(&device, &queue, &chain, size) * 255.0;
    assert!(
        (got - 102.0).abs() < 1.5,
        "the ladder read byte {got:.1}; a mean of the whole scene reads 134"
    );
}

/// A scene of linear light is encoded to bytes before the ladder averages it: with the
/// sRGB curve where the chain was built for it, otherwise the 2.2 power, and a later
/// block of settings does not change which. Linear 0.01 is byte 25 and byte 31.
#[test]
fn a_linear_scene_takes_the_curve_the_chain_was_built_with() {
    let Some((device, queue)) = device() else {
        return;
    };
    let size = (64, 32);
    // 0.0099945 as a half float.
    let [low, high] = 0x211f_u16.to_le_bytes();
    for (adapt_srgb, byte) in [(true, 25.0), (false, 31.0)] {
        let mut chain = Chain::new(
            &device,
            wgpu::TextureFormat::Rgba8Unorm,
            size,
            tuned(SceneStore::Computed, adapt_srgb),
            Glow::Suppressed,
        )
        .expect("pipelines build");
        write_scene(&queue, &chain, size, |_, _| {
            [low, high, low, high, low, high, 0, 0]
        });
        let built = adapted(&device, &queue, &chain, size) * 255.0;
        chain.set_settings(tuned(SceneStore::Computed, !adapt_srgb));
        let handed = adapted(&device, &queue, &chain, size) * 255.0;
        for got in [built, handed] {
            assert!(
                (got - byte).abs() < 1.5,
                "sRGB {adapt_srgb}: the ladder read byte {got:.1}, want {byte}"
            );
        }
    }
}

/// A render extent short of the scene target: every level is the same fraction of its
/// own size, odd halves included (6 rows at three quarters are 5), and no tap reaches
/// the black texels outside what was drawn.
#[test]
fn a_short_extent_reads_only_what_was_drawn() {
    let Some((device, queue)) = device() else {
        return;
    };
    let size = (128, 96);
    let drawn = (96, 72);
    let chain = Chain::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        size,
        tuned(SceneStore::Encoded, false),
        Glow::Suppressed,
    )
    .expect("pipelines build");
    write_scene(&queue, &chain, size, |x, y| {
        let byte = if x < drawn.0 && y < drawn.1 { 102 } else { 0 };
        [byte, byte, byte, 0]
    });
    let output = frame(&device);
    let view = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    chain.run(&queue, &mut encoder, &view, (0.0, 0.0), drawn, None);
    queue.submit(Some(encoder.finish()));
    let got = chain.adapted(&device, &queue) * 255.0;
    assert!(
        (got - 102.0).abs() < 1.5,
        "the ladder read byte {got:.1} of a drawn rectangle that is 102 throughout"
    );
}
