//! [`Chain::run`]'s timestamp pair, end to end.
//!
//! Needs a real device and a real readback, on the same terms
//! `crates/gpu/src/timing/timer/tests.rs`'s own GPU test does: every
//! adapter that claims the feature, skipping those that do not. What this
//! pins is the wiring alone - that the opening write lands on the chain's
//! first pass and the closing one on its last, and that a claimed slot
//! resolves to a positive duration naming the right frame - not the chain's
//! visual output, which is a different kind of test.

use super::*;

/// One circuit's worth of parameters, none of it load-bearing for this test -
/// only that the numbers are finite, so the constants buffer round-trips
/// without producing NaN uniforms a validation layer would reject.
pub(super) fn params() -> Params {
    Params {
        alpha_contribution: 1.0,
        frame_contribution: 1.0,
        frame_exponent: 1.0,
        horizontal_size: 1.0,
        vertical_size: 1.0,
        adaption_rate: 0.1,
        adaption_boost: 1.0,
        tone_adaption_boost: 1.0,
        tone_darkening_clamp: 1.0,
        tone_maximum_brightness: 1.0,
        feedback: 0.0,
        final_half_texel: false,
        eight_bit: false,
        adapt_srgb: false,
        zoom: None,
        store: oag_display::scene_store::SceneStore::Computed,
    }
}

/// The chain's own timestamp pair reads back a positive duration naming the
/// frame it was claimed for, on both the first frame and a second one - the
/// second is what proves a slot is reusable rather than only that claiming
/// one once works, the same reason `timing::timer::tests` runs its own probe
/// twice.
#[test]
fn the_chain_reads_back_naming_its_own_frame() {
    let instance = wgpu::Instance::default();
    let adapters = oag_gpu::test_adapter::ordered(&instance);
    if adapters.is_empty() {
        eprintln!("no GPU adapter: skipping");
        return;
    }
    for adapter in &adapters {
        let info = adapter.get_info();
        let timing = oag_gpu::timing::Timing::of(adapter);
        if !timing.can_time_a_pass() {
            eprintln!("{}: {}, skipping", info.name, timing.describe());
            continue;
        }
        time_the_chain(adapter, &info.name);
    }
}

fn time_the_chain(adapter: &wgpu::Adapter, name: &str) {
    let features = oag_gpu::timing::Timing::of(adapter).features();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("hd bloom timing test"),
        required_features: features,
        ..Default::default()
    }))
    .expect("a device with what was probed");

    let output_format = wgpu::TextureFormat::Rgba8Unorm;
    let size = (16u32, 16u32);
    let chain = Chain::new(&device, output_format, size, params(), Glow::Drawn)
        .expect("the pipelines build");
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd bloom timing test output"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: output_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = output.create_view(&Default::default());

    let mut timer = oag_gpu::timing::PassTimer::new(&device, &queue)
        .expect("a timer on a device that has the bit");

    for frame in [21u64, 22] {
        timer.begin(frame);
        let mut encoder = device.create_command_encoder(&Default::default());
        // The chain reads whatever `scene_view()` last had drawn into it -
        // its own cleared-on-creation contents here, since this test is
        // about the timing wiring and not the picture.
        let timestamps = Some(ChainTimestamps {
            begin: timer
                .half_writes(oag_gpu::timing::Half::Begin)
                .expect("claimed above"),
            end: timer
                .half_writes(oag_gpu::timing::Half::End)
                .expect("claimed above"),
        });
        chain.run(&queue, &mut encoder, &view, (0.0, 0.0), size, timestamps);
        timer.resolve(&mut encoder);
        queue.submit(Some(encoder.finish()));

        let mut reading = None;
        for _ in 0..1_000 {
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("the GPU");
            if let Some(got) = timer.read(&device) {
                reading = Some(got);
                break;
            }
        }
        let reading = reading.unwrap_or_else(|| panic!("{name}: frame {frame} never came back"));
        assert_eq!(
            reading.frame, frame,
            "{name}: the reading named the wrong frame"
        );
        // The ceiling only rejects a garbage reading (a wrapped or unscaled
        // counter), not a slow one: llvmpipe on a loaded machine measured this
        // 16x16 chain at 1.07 s during a gate.
        assert!(
            reading.seconds > 0.0 && reading.seconds < 60.0,
            "{name}: the chain measured {} s",
            reading.seconds
        );
        eprintln!(
            "{name}: hd bloom chain, frame {frame}: {:.3} ms",
            reading.seconds * 1000.0
        );
    }
}

/// The player's `[graphics] bloom` switch reaches this chain.
///
/// It did not until 2026-09-09: `race::Scene` gated only `post::bloom`, the
/// PSP chain, so Wipeout HD - the only title whose bloom *this* module draws -
/// bloomed whatever the player had set. Measured on the Talon's Junction grid
/// at the time: flipping the setting moved a Pulse frame's clipped-white share
/// from 2.07 % to 0.41 % and left an HD frame byte-identical. See
/// [`Glow`].
///
/// A white scene is what makes the two runs separable at all: the resolve is
/// `saturate(scene * exposure + bloom)`, so a black scene resolves to the same
/// black either way and would pass this test with the switch unwired.
#[test]
fn suppressing_the_glow_dims_the_resolve() {
    let instance = wgpu::Instance::default();
    let adapters = oag_gpu::test_adapter::ordered(&instance);
    if adapters.is_empty() {
        eprintln!("no GPU adapter: skipping");
        return;
    }
    let adapter = &adapters[0];
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("a device with no extra features");
    let drawn = resolve_a_white_scene(&device, &queue, Glow::Drawn);
    let suppressed = resolve_a_white_scene(&device, &queue, Glow::Suppressed);
    assert!(
        suppressed < drawn,
        "the suppressed glow resolved no dimmer than the drawn one \
         ({suppressed} against {drawn}) - the switch is not reaching the chain",
    );
}

/// Clears the chain's scene target to white, runs the chain, and returns the
/// mean of the resolved frame's red channel.
///
/// 64x64 because a readback's rows are 256-byte aligned and that is exactly
/// one `Rgba8Unorm` row, so the copy needs no padding arithmetic.
fn resolve_a_white_scene(device: &wgpu::Device, queue: &wgpu::Queue, glow: Glow) -> f64 {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let size = (64u32, 64u32);
    let chain = Chain::new(device, format, size, params(), glow).expect("the pipelines build");
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd bloom glow test output"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = output.create_view(&Default::default());
    let bytes = u64::from(size.0) * u64::from(size.1) * 4;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hd bloom glow test readback"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("hd bloom glow test scene"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: chain.scene_view(),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    chain.run(queue, &mut encoder, &view, (0.0, 0.0), size, None);
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.0 * 4),
                rows_per_image: Some(size.1),
            },
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    readback.slice(..).map_async(wgpu::MapMode::Read, |r| {
        r.expect("the readback maps");
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = readback
        .slice(..)
        .get_mapped_range()
        .expect("the buffer is mapped");
    let sum: f64 = data.iter().step_by(4).map(|&byte| f64::from(byte)).sum();
    let mean = sum / f64::from(size.0 * size.1);
    drop(data);
    readback.unmap();
    mean
}

/// The "hd encode" pass writes at the scene's own letterbox offset, not
/// always at the canvas's `(0, 0)`.
///
/// The scene target is uniformly white, so a correct and a buggy placement
/// would resolve to the same *value* wherever each draws - only *where* they
/// draw differs, which is what this pins. `viewport` (32x32) is drawn at
/// `origin` (16, 8) inside a 64x64 canvas, so the pre-fix placement (always
/// `(0, 0)`) and the correct one overlap on `[16, 32) x [8, 32)` and disagree
/// on `[0, 16) x [0, 8)`: a pixel there reads bright under the bug (the
/// misplaced draw lands on it) and stays at the pass's own clear colour once
/// `origin` is honoured. See `oag_post::hd_bloom::Chain::run`'s own
/// doc comment for the black-strip evidence this mirrors.
#[test]
fn the_encode_pass_honours_the_scenes_own_offset() {
    let instance = wgpu::Instance::default();
    let adapters = oag_gpu::test_adapter::ordered(&instance);
    if adapters.is_empty() {
        eprintln!("no GPU adapter: skipping");
        return;
    }
    let adapter = &adapters[0];
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("a device with no extra features");

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let canvas = (64u32, 64u32);
    let origin = (16.0f32, 8.0f32);
    let viewport = (32u32, 32u32);
    let chain =
        Chain::new(&device, format, canvas, params(), Glow::Drawn).expect("the pipelines build");
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd bloom offset test output"),
        size: wgpu::Extent3d {
            width: canvas.0,
            height: canvas.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = output.create_view(&Default::default());
    let bytes = u64::from(canvas.0) * u64::from(canvas.1) * 4;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hd bloom offset test readback"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&Default::default());
    // The whole internal scene is white - only the resolve's *placement* is
    // under test, not what it reads.
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("hd bloom offset test scene"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: chain.scene_view(),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    chain.run(&queue, &mut encoder, &view, origin, viewport, None);
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(canvas.0 * 4),
                rows_per_image: Some(canvas.1),
            },
        },
        wgpu::Extent3d {
            width: canvas.0,
            height: canvas.1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    readback.slice(..).map_async(wgpu::MapMode::Read, |r| {
        r.expect("the readback maps");
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = readback
        .slice(..)
        .get_mapped_range()
        .expect("the buffer is mapped");
    let red_at = |x: u32, y: u32| -> u8 { data[((y * canvas.0 + x) * 4) as usize] };
    // Inside the true rectangle: the resolved white scene, unmistakably lit.
    let inside = red_at(32, 24);
    // Inside the pre-fix rectangle (`(0, 0)`-anchored) but outside the true
    // one - bright only if the encode pass ignored `origin`.
    let mislanded = red_at(4, 4);
    // Outside both rectangles either way - a sanity check that nothing is
    // drawing everywhere regardless of viewport.
    let untouched = red_at(60, 60);
    drop(data);
    readback.unmap();

    assert!(
        inside > 50,
        "the true rectangle ({inside}) should read the resolved white scene"
    );
    assert_eq!(
        mislanded, 0,
        "a pixel outside the true rectangle read {mislanded}, not 0 - the \
         encode pass drew at the canvas origin instead of the scene's own \
         offset"
    );
    assert_eq!(
        untouched, 0,
        "a pixel outside every candidate rectangle should stay at the \
         pass's own clear colour"
    );
}

/// The ladder averages encoded texels, not light (the maintainer's choice of
/// 2026-10-27: RPCS3 reads the original that way; `docs/rendering/hd-track-tone.md`,
/// "Decide the adaptation law"). Which texels it taps is `ladder_tests`'.
///
/// Half of an 80x76 scene is linear 0 and half 0.4, split on a line every level of
/// the ladder halves evenly, so `adapted = 0.4^(1/2.2) / 2`. The resolve's exposure
/// `max - adapted * boost` turns that into the right half's byte. The encode of the
/// linear mean (`0.2^(1/2.2)`) lands more than the tolerance away.
#[test]
fn the_adaptation_is_the_encoded_mean() {
    let instance = wgpu::Instance::default();
    let adapters = oag_gpu::test_adapter::ordered(&instance);
    if adapters.is_empty() {
        eprintln!("no GPU adapter: skipping");
        return;
    }
    let adapter = &adapters[0];
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("a device with no extra features");

    let format = wgpu::TextureFormat::Rgba8Unorm;
    let size = (80u32, 76u32);
    let chain_params = Params {
        tone_adaption_boost: 1.0,
        tone_darkening_clamp: 10.0,
        tone_maximum_brightness: 2.0,
        feedback: 0.0,
        ..params()
    };
    let chain = Chain::new(&device, format, size, chain_params, Glow::Suppressed)
        .expect("the pipelines build");
    // The left half black, the right half 0.4 (as the half float 0x3666,
    // 0.3999023), written straight into the scene texture.
    let value = |linear: f32| (if linear == 0.0 { 0u16 } else { 0x3666 }).to_le_bytes();
    let mut texels = Vec::new();
    for _row in 0..size.1 {
        for column in 0..size.0 {
            let linear = if column < size.0 / 2 { 0.0 } else { 0.4 };
            for channel in [linear, linear, linear, 0.0] {
                texels.extend_from_slice(&value(channel));
            }
        }
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: chain.scene_texture(),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.0 * 8),
            rows_per_image: Some(size.1),
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd bloom adaptation test output"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = output.create_view(&Default::default());
    let stride = (size.0 * 4).next_multiple_of(256);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hd bloom adaptation test readback"),
        size: u64::from(stride) * u64::from(size.1),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    chain.run(&queue, &mut encoder, &view, (0.0, 0.0), size, None);
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(size.1),
            },
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    readback.slice(..).map_async(wgpu::MapMode::Read, |r| {
        r.expect("the readback maps");
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = readback
        .slice(..)
        .get_mapped_range()
        .expect("the buffer is mapped");
    let at = (size.1 / 2 * stride + (size.0 * 3 / 4) * 4) as usize;
    let got = f64::from(data[at]);
    drop(data);
    readback.unmap();

    let stored = 0.399_902_3f64;
    let adapted = stored.powf(1.0 / 2.2) / 2.0;
    let scale = 2.0 - adapted;
    let want = (stored * scale).min(1.0).powf(1.0 / 2.2) * 255.0;
    assert!(
        (got - want).abs() <= 2.5,
        "the right half resolved to byte {got}, the encoded mean predicts {want:.1}"
    );
}

/// The mean red byte of the dark right half of a frame whose left half is white, after
/// the chain with the glow drawn and its reach set to `reach`: what the glow spills over
/// the edge.
fn spill_over_the_edge(device: &wgpu::Device, queue: &wgpu::Queue, reach: (f32, f32)) -> f64 {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let size = (64u32, 64u32);
    let chain_params = Params {
        horizontal_size: 4.0,
        vertical_size: 4.0,
        ..params()
    };
    let chain =
        Chain::new(device, format, size, chain_params, Glow::Drawn).expect("the pipelines build");
    let half = |linear: bool| (if linear { 0x3c00u16 } else { 0 }).to_le_bytes();
    let mut texels = Vec::new();
    for _row in 0..size.1 {
        for column in 0..size.0 {
            for channel in [
                column < size.0 / 2,
                column < size.0 / 2,
                column < size.0 / 2,
                false,
            ] {
                texels.extend_from_slice(&half(channel));
            }
        }
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: chain.scene_texture(),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.0 * 8),
            rows_per_image: Some(size.1),
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd bloom reach test output"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = output.create_view(&Default::default());
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hd bloom reach test readback"),
        size: u64::from(size.0 * size.1 * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    chain.run_view(
        queue,
        device,
        &mut encoder,
        &view,
        View {
            seat: 0,
            rect: (0, 0, size.0, size.1),
            area: size,
            reach,
            first: true,
        },
    );
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.0 * 4),
                rows_per_image: Some(size.1),
            },
        },
        wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("the readback maps"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = readback.slice(..).get_mapped_range().expect("mapped");
    let mut sum = 0.0;
    for row in 0..size.1 {
        for column in size.0 / 2..size.0 {
            sum += f64::from(data[((row * size.0 + column) * 4) as usize]);
        }
    }
    sum / f64::from(size.0 / 2 * size.1)
}

/// **A shorter reach spills less glow over an edge.** A split screen sets it to the
/// views' own scale for the frame, so a view's glow keeps its size against what it
/// surrounds; whole pictures leave it at `(1, 1)`. Drop the view's `reach` effect on the
/// blur's tap spacing and the two readings are equal.
#[test]
fn a_shorter_reach_spills_less_glow_over_an_edge() {
    let instance = wgpu::Instance::default();
    let adapters = oag_gpu::test_adapter::ordered(&instance);
    if adapters.is_empty() {
        eprintln!("no GPU adapter: skipping");
        return;
    }
    let (device, queue) = pollster::block_on(adapters[0].request_device(&Default::default()))
        .expect("a device with no extra features");
    let whole = spill_over_the_edge(&device, &queue, (1.0, 1.0));
    let short = spill_over_the_edge(&device, &queue, (0.25, 0.25));
    assert!(
        short < whole,
        "a reach of a quarter spilled {short} against the authored reach's {whole}"
    );
}

/// Resolves a flat scene holding `stored` on every channel, built for `store`,
/// and returns the centre texel's red byte; `None` with no adapter.
fn resolve_flat(store: SceneStore, stored: f64) -> Option<u8> {
    resolve_flat_with(params(), store, stored)
}

/// [`resolve_flat`] under a tone and bloom block of the caller's.
fn resolve_flat_with(params: Params, store: SceneStore, stored: f64) -> Option<u8> {
    resolve_flat_switched(params, None, store, stored)
}

/// [`resolve_flat_with`] on a chain built under `built` and handed `switched` before it runs.
fn resolve_flat_switched(
    built: Params,
    switched: Option<Params>,
    store: SceneStore,
    stored: f64,
) -> Option<u8> {
    let instance = wgpu::Instance::default();
    let adapters = oag_gpu::test_adapter::ordered(&instance);
    let adapter = adapters.first()?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let canvas = (64u32, 64u32);
    let mut chain = Chain::new(
        &device,
        format,
        canvas,
        Params { store, ..built },
        Glow::Drawn,
    )
    .expect("the pipelines build");
    if let Some(switched) = switched {
        chain.set_settings(switched);
    }
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd bloom store test output"),
        size: wgpu::Extent3d {
            width: canvas.0,
            height: canvas.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = output.create_view(&Default::default());
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hd bloom store test readback"),
        size: u64::from(canvas.0) * u64::from(canvas.1) * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("hd bloom store test scene"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: chain.scene_view(),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: stored,
                    g: stored,
                    b: stored,
                    a: 0.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    chain.run(&queue, &mut encoder, &view, (0.0, 0.0), canvas, None);
    encoder.copy_texture_to_buffer(
        output.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(canvas.0 * 4),
                rows_per_image: Some(canvas.1),
            },
        },
        wgpu::Extent3d {
            width: canvas.0,
            height: canvas.1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    readback.slice(..).map_async(wgpu::MapMode::Read, |r| {
        r.expect("the readback maps");
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = readback
        .slice(..)
        .get_mapped_range()
        .expect("the buffer is mapped");
    Some(data[((32 * canvas.0 + 32) * 4) as usize])
}

/// A scene stored encoded is decoded where the chain reads it: a flat linear
/// grey `0.2` resolves to the same byte whether the target holds `0.2` as
/// computed or its sRGB encoding (HD's `SET_SHADER_PACKER` store,
/// `docs/rendering/hd-track-tone.md`, "HD's blends combine encoded values").
/// Read without the decode, the encoded scene would resolve far brighter.
#[test]
fn an_encoded_scene_resolves_as_the_light_it_encodes() {
    let linear = 0.2f64;
    let (Some(computed), Some(encoded)) = (
        resolve_flat(SceneStore::Computed, linear),
        resolve_flat(SceneStore::Encoded, 1.055 * linear.powf(1.0 / 2.4) - 0.055),
    ) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    assert!(
        computed.abs_diff(encoded) <= 2,
        "computed {computed}, encoded {encoded}"
    );
    assert!(computed > 40, "the grey resolves lit ({computed})");
}

/// The resolve is an identity on a dark stored value: the original's final
/// frame equals its scene target below level 128, where no bloom reaches
/// (`docs/rendering/hd-track-tone.md`, "The texture unit's decode is the sRGB
/// curve"). The scene's decode and the final encode are one curve; a `2.2`
/// power decode under the sRGB encode would resolve level 41 as 36. The tone
/// block is the authored one, whose exposure is 1 at this level, and the
/// boost fades the frame term out.
#[test]
fn a_dark_encoded_scene_value_resolves_to_itself() {
    let authored = Params {
        adaption_rate: 1.0,
        adaption_boost: 20.0,
        tone_adaption_boost: 20.0,
        tone_darkening_clamp: 3.0,
        tone_maximum_brightness: 4.0,
        feedback: 0.0,
        ..params()
    };
    let Some(resolved) = resolve_flat_with(authored, SceneStore::Encoded, 0.162) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    assert!(
        resolved.abs_diff(41) <= 1,
        "stored 0.162 resolved {resolved}"
    );
}

/// On a scene storing encoded values the adaptation averages the stored bytes, so a flat
/// stored value adapts to itself
/// (`docs/rendering/hd-track-tone.md`, "The adaptation averages the stored bytes").
/// Byte 26 is `adapted = 0.102`, below the exposure's `0.15` floor, so the exposure
/// `4 - 0.102 * 20 = 1.96` resolves it to 39. A `2.2` power on the re-encode adapts to
/// `0.125`, exposes by `1.50` and resolves to 33.
#[test]
fn a_dark_encoded_scene_adapts_to_its_stored_byte() {
    let authored = Params {
        alpha_contribution: 0.0,
        frame_contribution: 0.0,
        adaption_rate: 1.0,
        tone_adaption_boost: 20.0,
        tone_darkening_clamp: 3.0,
        tone_maximum_brightness: 4.0,
        feedback: 0.0,
        ..params()
    };
    let Some(resolved) = resolve_flat_with(authored, SceneStore::Encoded, 26.0 / 255.0) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    assert!(
        resolved.abs_diff(39) <= 1,
        "stored byte 26 resolved {resolved}"
    );
}

/// The resolve's feedback term, `lerp(scene, 2 * feedbackBuffer, scaleFeedback)`: on a flat
/// scene the feedback buffer (the quarter-res scene) is the scene, so a Zone race's `-0.4`
/// resolves a surface to `1.4 - 0.8 = 0.6` of its light, and `0.0` to itself
/// (`docs/ghidra/functions/ps3-hdfury-eu/zone-frame.md`, "The feedback term"). The tone
/// block is the authored one, whose exposure is 1 here, and the boost fades the frame term
/// out, so the scale is the feedback's alone.
#[test]
fn a_negative_feedback_darkens_a_flat_scene_to_its_share() {
    let authored = Params {
        adaption_rate: 1.0,
        adaption_boost: 20.0,
        tone_adaption_boost: 20.0,
        tone_darkening_clamp: 3.0,
        tone_maximum_brightness: 4.0,
        ..params()
    };
    let zone = Params {
        feedback: -0.4,
        ..authored
    };
    let stored = 0.5f64;
    let (Some(plain), Some(fed)) = (
        resolve_flat_with(authored, SceneStore::Encoded, stored),
        resolve_flat_with(zone, SceneStore::Encoded, stored),
    ) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let light = ((stored + 0.055) / 1.055).powf(2.4);
    let want = ((1.055 * (0.6 * light).powf(1.0 / 2.4) - 0.055) * 255.0).round() as u8;
    assert!(plain.abs_diff(128) <= 1, "no feedback resolved {plain}");
    assert!(
        fed.abs_diff(want) <= 1,
        "feedback -0.4 resolved {fed}, want {want}: 0.6 of the scene's light"
    );
}

/// [`exposure`] is the scale the resolve pass applies: a flat dark scene resolves to the byte
/// the function predicts from the adapted luma, not to the unscaled one. The first frame's
/// forced-rate adaptation reads the texel through a `1/2.2` power (measured here: the sRGB
/// piece predicts 24 where the resolve gives 15).
#[test]
fn the_exposure_function_is_the_scale_the_resolve_applies() {
    let tone = Params {
        alpha_contribution: 0.0,
        frame_contribution: 0.0,
        adaption_rate: 1.0,
        tone_adaption_boost: 35.0,
        tone_darkening_clamp: 3.0,
        tone_maximum_brightness: 4.0,
        feedback: 0.0,
        ..params()
    };
    let linear = 0.002f64;
    let encode = |v: f64| {
        if v <= 0.003_130_8 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    let adapted = linear.powf(1.0 / 2.2);
    let scale = f64::from(exposure(adapted as f32, 35.0, 3.0, 4.0));
    let expected = (encode(linear * scale) * 255.0).round() as i32;
    let unscaled = (encode(linear) * 255.0).round() as i32;
    let Some(resolved) = resolve_flat_with(tone, SceneStore::Computed, linear) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    assert!(
        (i32::from(resolved) - expected).abs() <= 1,
        "resolved {resolved}, exposure {scale:.3} predicts {expected}"
    );
    assert!(
        expected - unscaled >= 5,
        "the scale moves the byte ({unscaled} to {expected})"
    );
}

/// A block handed to a built chain is the one its next run resolves under, tone and gate
/// alike, and what the chain was built for stays: a scene built to store encoded values is
/// still decoded where it is read, whatever store the new block names.
#[test]
fn a_chain_runs_under_the_settings_it_was_last_handed() {
    let dark = Params {
        alpha_contribution: 0.0,
        frame_contribution: 0.0,
        adaption_rate: 1.0,
        tone_adaption_boost: 0.0,
        tone_darkening_clamp: 0.0,
        tone_maximum_brightness: 1.0,
        feedback: 0.0,
        ..params()
    };
    // A boost low enough that a flat grey of 63 leaves the exposure off its floor.
    let bright = Params {
        tone_adaption_boost: 5.0,
        tone_darkening_clamp: 3.0,
        tone_maximum_brightness: 4.0,
        feedback: 0.0,
        ..dark
    };
    let stored = 63.0 / 255.0;
    let store = SceneStore::Encoded;
    let Some(built_dark) = resolve_flat_with(dark, store, stored) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let built_bright = resolve_flat_with(bright, store, stored).expect("an adapter a moment ago");
    // The new block names another store: the chain keeps the one it was built for.
    let handed = Params {
        store: SceneStore::Computed,
        ..bright
    };
    let switched =
        resolve_flat_switched(dark, Some(handed), store, stored).expect("an adapter a moment ago");
    assert_eq!(
        built_dark, 63,
        "an exposure of one resolves the byte it was given"
    );
    assert!(
        built_bright > built_dark + 10,
        "the two blocks are told apart: {built_dark} and {built_bright}"
    );
    assert_eq!(
        switched, built_bright,
        "a chain handed the bright block resolves as one built under it"
    );
}

#[test]
fn exposure_falls_with_the_adapted_luma_and_stops_at_the_clamp() {
    assert!((exposure(0.0, 35.0, 3.0, 4.0) - 4.0).abs() < 1e-6);
    assert!((exposure(0.0163, 35.0, 3.0, 4.0) - 3.4295).abs() < 1e-4);
    assert!((exposure(1.0, 35.0, 3.0, 4.0) - 1.0).abs() < 1e-6);
}

/// HD's scene in the original's 8-bit target, read by the resolve through its sRGB view,
/// resolves a flat encoded value as the float target does, on texel centres and half a
/// texel off (the one-tap read stands in for the four decoded taps), and only a scene that
/// stores encoded values is put in it.
#[test]
fn the_8bit_scene_resolves_as_the_float_one() {
    let eight_bit = |final_half_texel| Params {
        eight_bit: true,
        final_half_texel,
        ..params()
    };
    for shift in [false, true] {
        for byte in [41.0f64, 128.0, 200.0] {
            let stored = byte / 255.0;
            let float = resolve_flat_with(
                Params {
                    final_half_texel: shift,
                    ..params()
                },
                SceneStore::Encoded,
                stored,
            );
            let (Some(float), Some(eight)) = (
                float,
                resolve_flat_with(eight_bit(shift), SceneStore::Encoded, stored),
            ) else {
                eprintln!("no GPU adapter: skipping");
                return;
            };
            assert!(
                float.abs_diff(eight) <= 1,
                "level {byte}, shifted {shift}: float {float}, 8-bit {eight}"
            );
        }
    }
    assert_eq!(
        oag_gpu::formats::scene_format(SceneStore::Encoded, true),
        oag_gpu::formats::SCENE_FORMAT_8BIT
    );
    assert_eq!(
        oag_gpu::formats::scene_format(SceneStore::Computed, true),
        SCENE_FORMAT
    );
}

/// A right eye's lane dropped is taken again from the window's, at the luma the window has
/// adapted to since.
#[test]
fn a_forgotten_right_eye_copies_the_window_again() {
    let instance = wgpu::Instance::default();
    let adapters = oag_gpu::test_adapter::ordered(&instance);
    let Some(adapter) = adapters.first() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("a device with no extra features");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let size = (64u32, 64u32);
    let chain =
        Chain::new(&device, format, size, params(), Glow::Suppressed).expect("the pipelines build");
    chain.prepare_right_eye(&device, &queue);
    let right = |chain: &Chain| {
        let lane = chain.right_eye.borrow();
        lane.as_ref()
            .expect("a right eye")
            .read_adapted(&device, &queue)
    };
    let before = right(&chain);
    // A white scene, which the window alone adapts to.
    let white: Vec<u8> =
        std::iter::repeat_n(0x3c00u16.to_le_bytes(), (size.0 * size.1 * 4) as usize)
            .flatten()
            .collect();
    queue.write_texture(
        chain.scene_texture().as_image_copy(),
        &white,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.0 * 8),
            rows_per_image: Some(size.1),
        },
        chain.scene_texture().size(),
    );
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hd bloom right eye test output"),
        size: chain.scene_texture().size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for _ in 0..4 {
        let mut encoder = device.create_command_encoder(&Default::default());
        chain.run(
            &queue,
            &mut encoder,
            &output.create_view(&Default::default()),
            (0.0, 0.0),
            size,
            None,
        );
        queue.submit(Some(encoder.finish()));
    }
    let window = chain.adapted(&device, &queue);
    assert!(
        window > before + 0.1,
        "the window adapted: {before} to {window}"
    );
    assert_eq!(right(&chain), before, "the right eye's stayed");

    chain.forget_right_eye();
    chain.prepare_right_eye(&device, &queue);
    assert!(
        (right(&chain) - window).abs() < 0.01,
        "the right eye starts at {}, the window stands at {window}",
        right(&chain)
    );
}
