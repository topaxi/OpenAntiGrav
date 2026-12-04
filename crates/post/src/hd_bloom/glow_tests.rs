//! What [`Glow`] draws on a real device. Skips when there is no adapter, so a green CI run is
//! not evidence that it ran.

use super::tests::params;
use super::*;

const SIZE: (u32, u32) = (64, 64);
const SEAM: u32 = 32;
/// Columns past the seam that the glow of the bright half bleeds onto, into black.
const PAST: [u32; 4] = [1, 4, 9, 28];

/// Fills the float scene, `level` with its glow mask set left of the seam, black right of it.
fn paint(queue: &wgpu::Queue, chain: &Chain, level: f32) {
    let half = |v: f32| {
        if v == 0.0 {
            return 0u16;
        }
        let bits = v.to_bits();
        let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
        ((exponent as u16) << 10) | ((bits >> 13) & 0x3ff) as u16
    };
    let mut bytes = Vec::new();
    for _ in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            let v = if x < SEAM { level } else { 0.0 };
            for channel in [v, v, v, 1.0] {
                bytes.extend_from_slice(&half(channel).to_le_bytes());
            }
        }
    }
    let texture = chain.scene_texture();
    queue.write_texture(
        texture.as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIZE.0 * 8),
            rows_per_image: None,
        },
        texture.size(),
    );
}

/// Runs one frame over the painted scene and reads the red of the middle row at [`PAST`].
fn bleed(device: &wgpu::Device, queue: &wgpu::Queue, chain: &Chain) -> [i32; 4] {
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd glow test output"),
        size: wgpu::Extent3d {
            width: SIZE.0,
            height: SIZE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = output.create_view(&Default::default());
    paint(queue, chain, 0.3);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hd glow test readback"),
        size: u64::from(SIZE.0 * SIZE.1 * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    chain.run(queue, &mut encoder, &view, (0.0, 0.0), SIZE, None);
    encoder.copy_texture_to_buffer(
        output.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE.0 * 4),
                rows_per_image: None,
            },
        },
        output.size(),
    );
    queue.submit([encoder.finish()]);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("the readback maps"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = readback.slice(..).get_mapped_range().expect("mapped");
    PAST.map(|past| {
        let at = (SIZE.1 / 2) * SIZE.0 + SEAM + past;
        i32::from(data[at as usize * 4])
    })
}

/// `Drawn` bleeds the bright half past the seam. `Suppressed` leaves black black, with nothing
/// left over from the frames before the change; `Reduced` bleeds about as far and as much; and
/// back to `Drawn` is the first picture again.
#[test]
fn each_glow_value_draws_its_own_bleed() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("a device with no extra features");
    let mut chain = Chain::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        SIZE,
        params(),
        Glow::Drawn,
    )
    .expect("the pipelines build");
    chain.pin_adapted(Some(0.2));
    let drawn = bleed(&device, &queue, &chain);
    assert!(drawn[0] > 20 && drawn[0] > drawn[2], "{drawn:?}");
    assert_eq!(
        drawn[3], 0,
        "the glow does not reach the far edge: {drawn:?}"
    );

    chain.set_glow(&device, Glow::Suppressed);
    assert_eq!(bleed(&device, &queue, &chain), [0; 4]);

    chain.set_glow(&device, Glow::Reduced);
    let reduced = bleed(&device, &queue, &chain);
    assert!(
        (reduced[0] - drawn[0]).abs() <= drawn[0] / 4
            && (reduced[1] - drawn[1]).abs() <= drawn[1] / 3,
        "{reduced:?} against {drawn:?}"
    );
    assert_eq!(reduced[3], 0, "{reduced:?}");

    chain.set_glow(&device, Glow::Drawn);
    assert_eq!(bleed(&device, &queue, &chain), drawn);
}

/// A change of glow rebuilds the targets and keeps the adapted luma: a chain adapted to a bright
/// scene still holds nearly that after one black frame under the new value, where a lost state
/// would jump to the black frame's own.
#[test]
fn a_change_of_glow_keeps_the_adaptation() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("a device with no extra features");
    for glow in [Glow::Reduced, Glow::Suppressed] {
        let mut chain = Chain::new(
            &device,
            wgpu::TextureFormat::Rgba8Unorm,
            SIZE,
            Params {
                adaption_rate: 0.05,
                ..params()
            },
            Glow::Drawn,
        )
        .expect("the pipelines build");
        let output = Target::with_format(
            &device,
            "hd glow adaptation output",
            SIZE,
            wgpu::TextureFormat::Rgba8Unorm,
            &[],
        );
        let frame = |chain: &Chain, level: f32| {
            paint(&queue, chain, level);
            let mut encoder = device.create_command_encoder(&Default::default());
            chain.run(&queue, &mut encoder, &output.view, (0.0, 0.0), SIZE, None);
            queue.submit([encoder.finish()]);
            chain.adapted(&device, &queue)
        };
        let bright = frame(&chain, 0.8);
        assert!(bright > 0.2, "{bright}");
        chain.set_glow(&device, glow);
        let after = frame(&chain, 0.0);
        assert!(
            after > bright * 0.9,
            "{glow:?}: {after} after a black frame, {bright} before"
        );
    }
}
