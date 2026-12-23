//! What [`super`] is asserted to do: the law against the numbers the original
//! drew and stepped live, and the chain drawn on a real device against the law.

use super::law::{self, Exposure, Params};
use super::*;

/// Queens Mall's own keys, read live off the setters (exposure.md).
fn mall() -> Params {
    Params {
        exposure_scale: 0.4,
        exposure_max: 12.0,
        exposure_speed: 0.1,
        bloom_factor: 0.2,
        bloom_gate: 0.2,
        exposure: Exposure::Adapting,
    }
}

/// The ram-fill probe: alpha 64 written into every gate pixel, after which E
/// read 0.843, then 0.662, then 0.539 at grabs about five frames apart, and
/// settled at 0.4000. The law steps the same way, and to the same place.
#[test]
fn the_step_walks_the_exposure_as_the_filled_readback_did() {
    let p = mall();
    let a = law::readback(64.0);
    assert!((a - 1.0).abs() < 1e-6, "byte 64 reads as {a}");
    let mut e = law::RESET_EXPOSURE;
    let mut walked = Vec::new();
    for step in 1..=200 {
        e = law::adapt(e, a, &p);
        if step == 5 || step == 10 || step == 16 {
            walked.push(e);
        }
    }
    for (got, want) in walked.iter().zip([0.843, 0.662, 0.539]) {
        assert!((got - want).abs() < 2e-3, "walked {walked:?}");
    }
    assert!((e - 0.4).abs() < 1e-4, "settled at {e}");
}

#[test]
fn a_readback_at_the_floor_takes_no_step_and_the_ceiling_holds() {
    let p = mall();
    assert_eq!(law::adapt(1.15, 0.01, &p), 1.15);
    assert_eq!(law::adapt(1.15, 0.0, &p), 1.15);
    // A near-black frame drives the target to 40; one step from 11.9 lands on the cap.
    assert_eq!(law::adapt(11.9, 0.0101, &p), 12.0);
}

/// The gate writes its luminance over four into an 8-bit alpha and the
/// readback scales the byte by 1/64: the two cancel, so `a` is the luminance
/// the gate saw, to within a byte. This is what puts a Vita's settled
/// exposure at `ExposureScale / mean luminance`.
#[test]
fn the_gate_alpha_and_the_readback_scale_cancel() {
    for grey in [0.05_f32, 0.2, 0.5, 1.0, 2.5] {
        let (_, alpha) = law::gate([[grey; 3]; 4], 1.15, 0.2);
        let byte = (alpha.clamp(0.0, 1.0) * 255.0).round();
        let a = law::readback(byte);
        assert!(
            (a - grey).abs() <= 0.5 * 4.0 / 255.0 + grey * 0.004,
            "grey {grey}: readback {a}"
        );
    }
}

/// The poke probe on Queens Mall: bloom off, E from 1.15 to 2.3, and the
/// frame's grey quantiles before and after. For a grey pixel the composite is
/// `y = e / sqrt(1 + e)`, so each quantile at 1.15 predicts the one at 2.3.
/// Measured to the 90th percentile (above it the hull's colour breaks the grey
/// form and the output clips).
#[test]
fn the_composite_predicts_the_doubled_exposure_the_poke_drew() {
    let measured = [
        (0.075_f32, 0.148_f32),
        (0.124, 0.238),
        (0.166, 0.314),
        (0.218, 0.403),
        (0.367, 0.630),
    ];
    for (at_reset, drawn) in measured {
        // Invert `y^2 (1 + e) = e^2` for the pixel's `e` at E = 1.15.
        let y2 = at_reset * at_reset;
        let e = (y2 + (y2 * y2 + 4.0 * y2).sqrt()) / 2.0;
        let grey = e / 1.15;
        let predicted = law::composite([grey; 3], [0.0; 3], 2.3, 0.0)[0];
        assert!(
            (predicted - drawn).abs() < 0.015,
            "from {at_reset}: law {predicted}, drawn {drawn}"
        );
    }
}

#[test]
fn the_blur_keeps_a_flat_picture_flat_to_within_its_own_rounding() {
    let sum: f32 = law::BLUR_WEIGHTS.iter().map(|w| 2.0 * w).sum::<f32>() * law::BLUR_NORMALISE;
    assert!((sum - 0.998).abs() < 1e-3, "kernel sums to {sum}");
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    Some(Gpu { device, queue })
}

const SIZE: (u32, u32) = (16, 16);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Clears the chain's scene to `colour`, runs one frame into a fresh
/// `Rgba8Unorm` target, and returns the centre pixel and the exposure state.
fn frame(gpu: &Gpu, chain: &Chain, colour: [f32; 3]) -> ([u8; 4], f32) {
    let (pixels, exposure) = frame_pixels(gpu, chain, colour);
    (pixel_at(&pixels, SIZE.0 / 2, SIZE.1 / 2), exposure)
}

/// The pixel at `(x, y)` of a [`frame_pixels`] buffer.
fn pixel_at(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = (y * ROW + x * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

/// Bytes a row of the readback buffer takes.
const ROW: u32 = 256;

/// A buffer the GPU writes `size` bytes into for a test to map.
fn readback(gpu: &Gpu, label: &str, size: u64) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

/// A fresh picture to composite into.
fn out_texture(gpu: &Gpu, (width, height): (u32, u32)) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("out"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// [`frame`], returning the whole readback buffer, `ROW` bytes a row.
fn frame_pixels(gpu: &Gpu, chain: &Chain, colour: [f32; 3]) -> (Vec<u8>, f32) {
    let out = out_texture(gpu, SIZE);
    let out_view = out.create_view(&Default::default());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("scene"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: chain.scene_view(),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: f64::from(colour[0]),
                    g: f64::from(colour[1]),
                    b: f64::from(colour[2]),
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    chain.run(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        &out_view,
        (0.0, 0.0),
        SIZE,
    );
    let row = ROW;
    let pixels = readback(gpu, "pixels", u64::from(row * SIZE.1));
    let state = readback(gpu, "state", STATE_SIZE);
    encoder.copy_texture_to_buffer(
        out.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &pixels,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        out.size(),
    );
    encoder.copy_buffer_to_buffer(chain.window_state(), 0, &state, 0, STATE_SIZE);
    gpu.queue.submit([encoder.finish()]);
    pixels.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    state.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback completes");
    let bytes = pixels
        .slice(..)
        .get_mapped_range()
        .expect("pixels")
        .to_vec();
    let words = state.slice(..).get_mapped_range().expect("state").to_vec();
    let exposure = f32::from_le_bytes([words[0], words[1], words[2], words[3]]);
    (bytes, exposure)
}

fn byte(v: f32) -> i32 {
    (v.clamp(0.0, 1.0) * 255.0).round() as i32
}

/// The chain on a real device at a held exposure, below the gate (so no bloom)
/// and above it: each pixel is the law's, and the held exposure never moves.
/// **Skips when there is no adapter**, so a green CI run is not evidence that
/// it ran.
#[test]
fn a_held_chain_draws_the_law_on_a_real_device() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let p = Params {
        exposure: Exposure::Held(law::RESET_EXPOSURE),
        ..mall()
    };
    let chain = Chain::new(&gpu.device, FORMAT, SIZE, p).expect("the chain builds");

    // Luminance 0.15, under the 0.2 gate: no bloom.
    let dark = [0.15_f32, 0.15, 0.15];
    let (pixel, exposure) = frame(&gpu, &chain, dark);
    assert_eq!(
        exposure,
        law::RESET_EXPOSURE,
        "a held exposure is never stepped"
    );
    let want = law::composite(dark, [0.0; 3], law::RESET_EXPOSURE, p.bloom_factor);
    for channel in 0..3 {
        let got = i32::from(pixel[channel]);
        assert!(
            (got - byte(want[channel])).abs() <= 2,
            "dark: drew {got}, the law says {}",
            byte(want[channel])
        );
    }

    // A flat 0.5 grey: the gate passes `(1.15 * 0.3)^2 * 2.0` into an 8-bit
    // target, the blurs keep it flat to 0.998 each, and the composite adds it.
    let grey = [0.5_f32; 3];
    let (pixel, _) = frame(&gpu, &chain, grey);
    let (gated, _) = law::gate([grey; 4], law::RESET_EXPOSURE, p.bloom_gate);
    let kernel: f32 = law::BLUR_WEIGHTS.iter().map(|w| 2.0 * w).sum::<f32>() * law::BLUR_NORMALISE;
    let bloom = gated.map(|g| (byte(g) as f32 / 255.0) * kernel * kernel);
    let want = law::composite(grey, bloom, law::RESET_EXPOSURE, p.bloom_factor);
    let unbloomed = law::composite(grey, [0.0; 3], law::RESET_EXPOSURE, p.bloom_factor);
    for channel in 0..3 {
        let got = i32::from(pixel[channel]);
        assert!(
            (got - byte(want[channel])).abs() <= 2,
            "grey: drew {got}, the law says {}",
            byte(want[channel])
        );
    }
    assert!(
        byte(want[0]) - byte(unbloomed[0]) > 10,
        "the bloom term is visible here: {} against {}",
        byte(want[0]),
        byte(unbloomed[0])
    );
}

/// The vignette on a real device: a flat grey picture under the gate is darkest in the
/// top corners (the far side of the mesh centred low in the frame), a little dark along the
/// top edge, and untouched in the bottom corners and the middle. Each pixel is the law's,
/// `composite * (1 - (vignetteTint * w)^2)` with `w` from the mesh's own triangles. The
/// original's top corners read 0.9 to 1.8 in luma on all three 2048 pairs, its bottom
/// corners lit (exposure.md, "The vignette"). **Skips when there is no adapter.**
#[test]
fn the_composite_draws_the_vignette_over_the_top_of_the_frame() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let p = Params {
        exposure: Exposure::Held(law::RESET_EXPOSURE),
        ..mall()
    };
    let chain = Chain::new(&gpu.device, FORMAT, SIZE, p).expect("the chain builds");
    let grey = [0.15_f32; 3];
    let (pixels, _) = frame_pixels(&gpu, &chain, grey);
    let plain = law::composite(grey, [0.0; 3], law::RESET_EXPOSURE, p.bloom_factor);
    let drawn = |x: u32, y: u32| {
        let clip = [
            (x as f32 + 0.5) / SIZE.0 as f32 * 2.0 - 1.0,
            1.0 - (y as f32 + 0.5) / SIZE.1 as f32 * 2.0,
        ];
        let v = law::vignette(law::vignette_w(clip));
        (pixel_at(&pixels, x, y), v)
    };
    for (x, y) in [
        (0, 0),
        (15, 0),
        (8, 0),
        (3, 1),
        (0, 15),
        (15, 15),
        (8, 15),
        (8, 8),
    ] {
        let (pixel, v) = drawn(x, y);
        for channel in 0..3 {
            let want = byte(plain[channel] * v[channel]);
            let got = i32::from(pixel[channel]);
            assert!(
                (got - want).abs() <= 3,
                "pixel ({x}, {y}) channel {channel}: drew {got}, the law says {want} (v {v:?})"
            );
        }
    }
    let corner = i32::from(pixel_at(&pixels, 0, 0)[0]);
    let foot = i32::from(pixel_at(&pixels, 0, 15)[0]);
    assert!(
        (foot - byte(plain[0])).abs() <= 2,
        "the bottom corner ({foot}) is the plain composite ({})",
        byte(plain[0])
    );
    assert!(
        corner * 2 < foot,
        "the top corner ({corner}) is under half the bottom corner's ({foot})"
    );
}

/// The mesh's `w` and the factor it makes, at the places the pairs measured.
#[test]
fn the_vignette_is_dark_at_the_top_corners_and_absent_below_the_centre() {
    // The frame's top corners, the far edge of a mesh centred at (0, -0.885).
    for x in [-1.0_f32, 1.0] {
        let w = law::vignette_w([x, 1.0]);
        assert!((0.95..=1.0).contains(&w), "w at the top corner is {w}");
        let v = law::vignette(w);
        assert!(
            v[0] < 0.1 && v[1] < 0.1,
            "red and green at the corner: {v:?}"
        );
        assert!(
            v[2] > v[0],
            "the 0.97 tint leaves blue a little lighter: {v:?}"
        );
    }
    // The top edge's middle is part of the way out.
    let top = law::vignette_w([0.0, 1.0]);
    assert!((0.5..0.7).contains(&top), "w at the top middle is {top}");
    // Nothing at the bottom, where the mesh is centred, or inside the inner circle.
    for clip in [
        [-1.0, -1.0],
        [1.0, -1.0],
        [0.0, -1.0],
        [0.0, 0.0],
        [0.9, 0.2],
    ] {
        assert_eq!(law::vignette_w(clip), 0.0, "w at {clip:?}");
        assert_eq!(law::vignette(0.0), [1.0; 3]);
    }
    // Outward from the inner circle `w` rises monotonically along the centre line.
    let along: Vec<f32> = (0..=10)
        .map(|k| law::vignette_w([0.0, law::VIGNETTE_CENTRE_Y + 1.4 + 0.075 * k as f32]))
        .collect();
    assert!(along.windows(2).all(|pair| pair[1] >= pair[0]), "{along:?}");
}

/// An adapting chain starts settled on its first frame - `min(Scale / a, Max)`
/// for the readback of that frame's gate - and stays there on the next, where
/// the step's fixed point is the same.
#[test]
fn an_adapting_chain_settles_where_the_law_does() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let p = mall();
    let chain = Chain::new(&gpu.device, FORMAT, SIZE, p).expect("the chain builds");
    // Luminance 0.16, under the gate, so the picture is the composite alone.
    let colour = [0.2_f32, 0.15, 0.1];
    let (_, alpha) = law::gate([colour; 4], 1.0, p.bloom_gate);
    let a = law::readback((alpha * 255.0).round());
    let settled = (p.exposure_scale / a).min(p.exposure_max);

    let (pixel, first) = frame(&gpu, &chain, colour);
    assert!(
        (first - settled).abs() < 1e-3,
        "first frame at {first}, the law settles at {settled}"
    );
    let (_, second) = frame(&gpu, &chain, colour);
    assert!(
        (second - settled).abs() < 1e-3,
        "second frame moved to {second}"
    );
    assert!(
        (first - law::RESET_EXPOSURE).abs() > 0.05,
        "the exposure moved off the reset value"
    );
    // And the frame is drawn at the settled exposure, not the reset one.
    let want = law::composite(colour, [0.0; 3], first, p.bloom_factor);
    let reset = law::composite(colour, [0.0; 3], law::RESET_EXPOSURE, p.bloom_factor);
    assert!(
        (i32::from(pixel[0]) - byte(want[0])).abs() <= 3,
        "drew {}, law {}",
        pixel[0],
        byte(want[0])
    );
    assert!(
        (byte(want[0]) - byte(reset[0])).abs() > 5,
        "settled and reset pictures differ"
    );
}

/// The step's readback is the mean of every fourth pixel of every fourth row of the gate
/// target's alpha byte over 64, on a gate of known bytes that differ pixel to pixel and a
/// sampled grid (63 x 38) that does not divide among the shader's invocations.
#[test]
fn the_readback_is_the_mean_of_every_fourth_gate_byte() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let size = (1000, 600);
    let chain = Chain::new(&gpu.device, FORMAT, size, mall()).expect("the chain builds");
    let (qw, qh) = quarter_of(size);
    // Writes the uniform the step reads; the gate it draws is replaced below.
    let out = out_texture(&gpu, size);
    let out_view = out.create_view(&Default::default());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    chain.run(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        &out_view,
        (0.0, 0.0),
        size,
    );
    gpu.queue.submit([encoder.finish()]);

    let alpha = |x: u32, y: u32| ((x * 7 + y * 13 + (x * y) % 5) % 256) as u8;
    let texels: Vec<u8> = (0..qh)
        .flat_map(|y| (0..qw).flat_map(move |x| [0, 0, 0, alpha(x, y)]))
        .collect();
    gpu.queue.write_texture(
        chain.sized.quarter[0].texture.as_image_copy(),
        &texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(qw * 4),
            rows_per_image: None,
        },
        chain.sized.quarter[0].texture.size(),
    );
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    chain.step(&mut encoder, &chain.adapt, &chain.window);
    let state = readback(&gpu, "state", STATE_SIZE);
    encoder.copy_buffer_to_buffer(chain.window_state(), 0, &state, 0, STATE_SIZE);
    gpu.queue.submit([encoder.finish()]);
    state.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback completes");
    let words = state.slice(..).get_mapped_range().expect("state").to_vec();
    let got = f32::from_le_bytes([words[8], words[9], words[10], words[11]]);

    let (mut sum, mut count) = (0_u32, 0_u32);
    for y in (0..qh).step_by(4) {
        for x in (0..qw).step_by(4) {
            sum += u32::from(alpha(x, y));
            count += 1;
        }
    }
    assert_eq!(count, 63 * 38);
    let want = law::readback(sum as f32 / count as f32);
    assert!(
        (got - want).abs() <= want * 1e-6,
        "readback {got}, every fourth byte's mean says {want}"
    );
}

mod split {
    use super::*;
    use crate::split_fixture::{SIZE, device, frame, paint, read_red};

    /// The mean of the middle half of the columns of `rows`. The vignette's top corners and
    /// edge are left out of a flat picture's mean by taking the rows below the mesh's inner
    /// circle (`w` is 0 there), which the views and the picture alone reach at different
    /// rows: a view's top is its own.
    fn mean(red: &[u8], rows: std::ops::Range<u32>) -> f64 {
        let mut sum = 0.0;
        let mut count = 0.0;
        for y in rows {
            for x in SIZE.0 / 4..SIZE.0 * 3 / 4 {
                sum += f64::from(red[(y * SIZE.0 + x) as usize]);
                count += 1.0;
            }
        }
        sum / count
    }

    fn dark_over_bright(_x: u32, y: u32) -> f32 {
        if y < SIZE.1 / 2 { 0.25 } else { 0.75 }
    }

    fn held() -> Params {
        Params {
            exposure: Exposure::Held(1.0),
            ..mall()
        }
    }

    /// One whole picture of a single brightness, run as a picture of its own.
    fn alone(device: &wgpu::Device, queue: &wgpu::Queue, level: f32) -> f64 {
        let chain = Chain::new(device, FORMAT, SIZE, held()).expect("pipelines build");
        paint(queue, chain.scene_texture(), |_, _| level);
        let output = frame(device);
        let target = output.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        chain.run(device, queue, &mut encoder, &target, (0.0, 0.0), SIZE);
        queue.submit(Some(encoder.finish()));
        mean(
            &read_red(device, queue, &output),
            SIZE.1 / 4 + 2..SIZE.1 - 2,
        )
    }

    /// Each view of a split resolves as the same picture would alone, from its own
    /// rectangle of the scene, and the seats' lanes are built once, kept, retired one at a
    /// time and all at once.
    #[test]
    fn each_view_resolves_as_it_would_alone_and_its_lane_is_kept() {
        let Some((device, queue)) = device() else {
            return;
        };
        let chain = Chain::new(&device, FORMAT, SIZE, held()).expect("pipelines build");
        paint(&queue, chain.scene_texture(), dark_over_bright);
        let output = frame(&device);
        let target = output.create_view(&Default::default());
        let half = SIZE.1 / 2;
        let draw_views = || {
            for (seat, y) in [(0, 0), (1, half)] {
                let mut encoder = device.create_command_encoder(&Default::default());
                chain.run_view(
                    &device,
                    &queue,
                    &mut encoder,
                    &target,
                    View {
                        seat,
                        rect: (0, y, SIZE.0, half),
                        first: seat == 0,
                    },
                );
                queue.submit(Some(encoder.finish()));
            }
        };
        draw_views();
        let red = read_red(&device, &queue, &output);
        let top = mean(&red, half / 4 + 2..half - 2);
        let bottom = mean(&red, half + half / 4 + 2..SIZE.1 - 2);
        let dark = alone(&device, &queue, 0.25);
        let bright = alone(&device, &queue, 0.75);
        assert!(
            (top - dark).abs() < 2.0,
            "the dark view resolved to {top}, the same picture alone to {dark}"
        );
        assert!(
            (bottom - bright).abs() < 2.0,
            "the bright view resolved to {bottom}, the same picture alone to {bright}"
        );
        assert!(
            bottom > top + 10.0,
            "the views differ: {top} against {bottom}"
        );
        assert_eq!((chain.seat_lanes(), chain.seat_lane_builds()), (2, 2));
        draw_views();
        assert_eq!((chain.seat_lanes(), chain.seat_lane_builds()), (2, 2));
        chain.retire_seat(1);
        assert_eq!(chain.seat_lanes(), 1);
        draw_views();
        assert_eq!((chain.seat_lanes(), chain.seat_lane_builds()), (2, 3));
        chain.retire_seats();
        assert_eq!(chain.seat_lanes(), 0);
    }
}

/// `Suppressed` takes the bloom term out of the composite and leaves the exposure what it was:
/// the gate that meters it still runs. `Reduced` has no form here and draws as `Drawn`.
#[test]
fn suppressing_the_glow_keeps_the_exposure_and_drops_the_bloom() {
    let Some(gpu) = gpu() else {
        return;
    };
    let draw = |glow| {
        let p = Params {
            bloom_factor: 1.0,
            bloom_gate: 0.1,
            ..mall()
        };
        let mut chain = Chain::new(&gpu.device, FORMAT, SIZE, p).expect("the chain builds");
        chain.set_glow(&gpu.device, glow);
        frame(&gpu, &chain, [0.8, 0.8, 0.8])
    };
    let (drawn, exposure) = draw(Glow::Drawn);
    let (suppressed, without) = draw(Glow::Suppressed);
    assert_eq!(draw(Glow::Reduced), (drawn, exposure));
    assert!(suppressed[0] < drawn[0], "{suppressed:?} against {drawn:?}");
    assert!(
        (exposure - without).abs() < 1e-6,
        "{exposure} against {without}"
    );
}

/// A 64 by 64 scene, black on its left half and a 0.5 grey on its right, through
/// [`Chain::run_blurred`] at `amount` into a fresh target; the readback, `ROW` bytes a row.
fn blurred_edge(gpu: &Gpu, chain: &Chain, amount: f32) -> Vec<u8> {
    blurred_edge_at(gpu, chain, amount, EDGE_SIZE)
}

/// The readback's bytes a row for a frame `width` pixels wide.
fn row_bytes(width: u32) -> u32 {
    (width * 4).next_multiple_of(256)
}

/// [`blurred_edge`] over a frame of `size`, [`row_bytes`] a row.
fn blurred_edge_at(gpu: &Gpu, chain: &Chain, amount: f32, size: (u32, u32)) -> Vec<u8> {
    // Rgba16Float halves: 0.0 and 0.5 (0x3800), alpha 1.0 (0x3c00).
    let texels: Vec<u8> = (0..size.1)
        .flat_map(|_| {
            (0..size.0).flat_map(|x| {
                let c: u16 = if x < size.0 / 2 { 0 } else { 0x3800 };
                [c, c, c, 0x3c00].into_iter().flat_map(u16::to_le_bytes)
            })
        })
        .collect();
    gpu.queue.write_texture(
        chain.sized.scene.texture.as_image_copy(),
        &texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.0 * 8),
            rows_per_image: None,
        },
        chain.sized.scene.texture.size(),
    );
    let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("out"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let out_view = out.create_view(&Default::default());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    chain.run_blurred(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        &out_view,
        ((0.0, 0.0), size),
        amount,
    );
    let pixels = readback(gpu, "pixels", u64::from(row_bytes(size.0) * size.1));
    encoder.copy_texture_to_buffer(
        out.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &pixels,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes(size.0)),
                rows_per_image: None,
            },
        },
        out.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    pixels.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback completes");
    pixels
        .slice(..)
        .get_mapped_range()
        .expect("pixels")
        .to_vec()
}

const EDGE_SIZE: (u32, u32) = (64, 64);

/// The scene blur on a real device, over a hard edge: at `a` 0 it draws the race's picture
/// byte for byte; at `a` 1 the edge is spread over the pixels either side of it (the dark side
/// lifted, the bright side lowered) while the far ends keep their level; at `a` 0.5 each pixel
/// is `sqrt(0.5 sharp^2 + 0.5 blurred^2)` of the two, `wo_composite_notonemap_fp`'s blend
/// ([`law::scene_blur`]). **Skips when there is no adapter.**
#[test]
fn the_scene_blur_spreads_an_edge_and_blends_by_its_amount() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    // A gate no pixel passes: the race's own glow adds nothing, so its edge is hard.
    let p = Params {
        exposure: Exposure::Held(law::RESET_EXPOSURE),
        bloom_gate: 2.0,
        ..mall()
    };
    let chain = Chain::new(&gpu.device, FORMAT, EDGE_SIZE, p).expect("the chain builds");
    let sharp = blurred_edge(&gpu, &chain, 0.0);
    let blurred = blurred_edge(&gpu, &chain, 1.0);
    let half = blurred_edge(&gpu, &chain, 0.5);
    // Below the vignette mesh's inner circle, and so is all the blur reaches from it.
    let y = 40;
    let at = |pixels: &[u8], x: u32| i32::from(pixel_at(pixels, x, y)[0]);
    let edge = EDGE_SIZE.0 / 2;
    assert!(
        at(&sharp, edge - 3) < 3 && at(&sharp, edge + 2) > 100,
        "the race's picture has its hard edge: {} | {}",
        at(&sharp, edge - 3),
        at(&sharp, edge + 2)
    );
    assert!(
        at(&blurred, edge - 3) > at(&sharp, edge - 3) + 20,
        "the blur lifts the dark side of the edge: {} against {}",
        at(&blurred, edge - 3),
        at(&sharp, edge - 3)
    );
    assert!(
        at(&blurred, edge + 2) + 20 < at(&sharp, edge + 2),
        "the blur lowers the bright side: {} against {}",
        at(&blurred, edge + 2),
        at(&sharp, edge + 2)
    );
    for x in [1, EDGE_SIZE.0 - 2] {
        assert!(
            (at(&blurred, x) - at(&sharp, x)).abs() <= 4,
            "far from the edge the level holds at x {x}: {} against {}",
            at(&blurred, x),
            at(&sharp, x)
        );
    }
    for x in edge - 8..edge + 8 {
        let s = at(&sharp, x) as f32 / 255.0;
        let b = at(&blurred, x) as f32 / 255.0;
        let want = law::scene_blur([s; 3], [b * b; 3], 0.5)[0];
        assert!(
            (at(&half, x) - byte(want)).abs() <= 2,
            "x {x}: a half blur drew {}, the blend of {} and {} is {}",
            at(&half, x),
            at(&sharp, x),
            at(&blurred, x),
            byte(want)
        );
    }
}

#[test]
fn the_scene_blur_ramps_by_its_step_and_stops_at_once() {
    let mut a = 0.0;
    for _ in 0..33 {
        a = law::scene_blur_step(a, true);
    }
    assert!((a - 0.99).abs() < 1e-4, "33 frames: {a}");
    assert_eq!(law::scene_blur_step(a, true), 1.0, "held at 1");
    assert_eq!(law::scene_blur_step(1.0, false), 0.0, "a stop is immediate");
    assert_eq!(
        law::downsample([[0.5; 3], [0.5; 3], [0.0; 3], [0.0; 3]]),
        [0.0625; 3],
        "the mean of the taps, squared"
    );
    assert_eq!(law::scene_blur([0.6; 3], [0.0; 3], 0.0), [0.6; 3]);
    let full = law::scene_blur([0.6; 3], [0.09; 3], 1.0)[0];
    assert!(
        (full - 0.3).abs() < 1e-6,
        "at 1 it is the blur alone: {full}"
    );
}

/// The scene blur runs on the Vita's quarter grid relative to the frame: 136 rows above the
/// Vita's 544 (the width by the frame's shape), the plain quarter at or below it.
#[test]
fn the_scene_blur_grid_is_the_vitas_quarter_of_the_frame() {
    assert_eq!(picture_blur_grid((960, 544)), (240, 136));
    assert_eq!(picture_blur_grid((480, 272)), (120, 68));
    assert_eq!(picture_blur_grid((1920, 1080)), (241, 136));
    assert_eq!(picture_blur_grid((3840, 2160)), (241, 136));
    assert_eq!(picture_blur_grid((2560, 1080)), (322, 136));
}

/// Above the Vita's 544 rows the scene blur keeps the Vita's softness relative to the frame:
/// on a frame twice as tall the spread of an edge is twice as many pixels wide
/// ([`picture_blur_grid`]), where a blur on our own quarter grid would keep it as many pixels.
/// **Skips when there is no adapter.**
#[test]
fn the_scene_blur_is_as_soft_relative_to_the_frame_above_the_vitas_rows() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let p = Params {
        exposure: Exposure::Held(law::RESET_EXPOSURE),
        bloom_gate: 2.0,
        ..mall()
    };
    // The pixels of the middle row between 10 % and 90 % of the way from the dark side's level
    // to the bright side's.
    let spread = |size: (u32, u32)| {
        let chain = Chain::new(&gpu.device, FORMAT, size, p).expect("the chain builds");
        let pixels = blurred_edge_at(&gpu, &chain, 1.0, size);
        let row = row_bytes(size.0) as usize;
        let at = |x: u32| f32::from(pixels[size.1 as usize / 2 * row + x as usize * 4]);
        let (low, high) = (at(size.0 / 8), at(size.0 * 7 / 8));
        (0..size.0)
            .filter(|&x| {
                let t = (at(x) - low) / (high - low);
                t > 0.1 && t < 0.9
            })
            .count() as f32
    };
    let vita = spread((544, 544));
    let tall = spread((1088, 1088));
    assert!(
        vita >= 2.0,
        "the blur spreads the edge at 544 rows: {vita} pixels"
    );
    assert!(
        tall > 1.6 * vita,
        "twice the rows, about twice the spread: {tall} pixels against {vita}"
    );
}

const EDGE: [f32; 3] = [1.098_408, 0.0, 0.5];

/// Altima's Zone table at its first stage, with the gate closed over both test pictures.
fn zone() -> law::Zone {
    law::Zone {
        program: law::ZoneProgram::Native { edge: EDGE },
        luminance: [0.333; 3],
        bloom_factor: 0.5,
        bloom_gate: 0.75,
    }
}

/// A Zone frame on a real device is `wo_composite_zone_fp`'s: the scene's own values with no
/// exposure, curve or vignette, and the channels rotated towards the corners. Dropping the
/// Zone constants draws the race's composite again. **Skips when there is no adapter.**
#[test]
fn a_zone_frame_keeps_its_colours_and_rotates_them_at_the_corners() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let p = Params {
        exposure: Exposure::Held(law::RESET_EXPOSURE),
        ..mall()
    };
    let chain = Chain::new(&gpu.device, FORMAT, SIZE, p).expect("the chain builds");
    let colour = [0.6_f32, 0.3, 0.1];
    let (race, _) = frame_pixels(&gpu, &chain, colour);
    chain.set_zone(Some(zone()));
    let (pixels, _) = frame_pixels(&gpu, &chain, colour);
    for (x, y) in [(8, 8), (0, 0), (15, 0), (0, 15), (15, 15), (3, 8), (8, 1)] {
        let clip = [x, y].map(|v| (v as f32 + 0.5) / 8.0 - 1.0);
        let want = law::zone_composite(colour, [colour; 2], [0.0; 3], EDGE, 0.5, clip);
        let got = pixel_at(&pixels, x, y);
        for c in 0..3 {
            assert!(
                (i32::from(got[c]) - byte(want[c])).abs() <= 2,
                "({x}, {y}): drew {got:?}, the law says {want:?}"
            );
        }
    }
    let corner = pixel_at(&pixels, 0, 0);
    assert!(corner[2] > corner[0], "red has turned to blue: {corner:?}");
    chain.set_zone(None);
    let (again, _) = frame_pixels(&gpu, &chain, colour);
    assert_eq!(pixel_at(&again, 8, 8), pixel_at(&race, 8, 8));
}

/// The outline is one Vita pixel wide, on the near side of a step in the picture, in the edge
/// colour less the program's bias, and a flat picture has none. **Skips when there is no
/// adapter.**
#[test]
fn a_zone_frame_outlines_a_step_in_the_picture() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let p = Params {
        exposure: Exposure::Held(law::RESET_EXPOSURE),
        ..mall()
    };
    let size = (960, 544);
    let chain = Chain::new(&gpu.device, FORMAT, size, p).expect("the chain builds");
    chain.set_zone(Some(zone()));
    let pixels = blurred_edge_at(&gpu, &chain, 0.0, size);
    // The red of the middle row: the step is at the middle column, where the rotation is nil.
    let row = (row_bytes(size.0) * size.1 / 2) as usize;
    let red = |x: usize| i32::from(pixels[row + x * 4]);
    let strong = law::zone_composite(
        [0.0; 3],
        [[0.5; 3], [0.0; 3]],
        [0.0; 3],
        EDGE,
        0.5,
        [0.0; 2],
    );
    assert!(strong[0] > 0.99, "the fixture's step saturates: {strong:?}");
    assert!((red(479) - byte(strong[0])).abs() <= 3, "{}", red(479));
    assert!(red(477) <= 1, "two pixels before the step: {}", red(477));
    assert!((red(481) - byte(0.5)).abs() <= 2, "{}", red(481));
}

/// The HD lineage's constants as 2048 leaves them, the gate closed over the test pictures.
fn zone_hd(uv_scale: [f32; 2]) -> law::Zone {
    law::Zone {
        program: law::ZoneProgram::HdLineage { uv_scale },
        luminance: law::LUMINANCE,
        bloom_factor: 0.2,
        bloom_gate: 0.75,
    }
}

/// A Zone frame on an HD circuit is `wo_composite_zone_hdfury_fp`'s: the root of the scene with
/// no exposure or vignette at the centre, and towards the corners the scene multiplied by its
/// second tap. **Skips when there is no adapter.**
#[test]
fn an_hd_lineage_zone_frame_takes_the_root_and_no_vignette() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let p = Params {
        exposure: Exposure::Held(law::RESET_EXPOSURE),
        ..mall()
    };
    let chain = Chain::new(&gpu.device, FORMAT, SIZE, p).expect("the chain builds");
    let colour = [0.36_f32, 0.2, 0.1];
    chain.set_zone(Some(zone_hd([1.005; 2])));
    let (pixels, _) = frame_pixels(&gpu, &chain, colour);
    for (x, y) in [(8, 8), (0, 0), (15, 0), (0, 15), (15, 15), (3, 8), (8, 1)] {
        let clip = [x, y].map(|v| (v as f32 + 0.5) / 8.0 - 1.0);
        let want = law::zone_hd_composite(colour, colour, [0.0; 3], 0.2, clip);
        let got = pixel_at(&pixels, x, y);
        for c in 0..3 {
            assert!(
                (i32::from(got[c]) - byte(want[c])).abs() <= 2,
                "({x}, {y}): drew {got:?}, the law says {want:?}"
            );
        }
    }
    assert!((i32::from(pixel_at(&pixels, 8, 8)[0]) - byte(0.6)).abs() <= 2);
}

/// The second tap is the scene at the pixel's UV scaled about the frame's centre: at a scale of
/// nothing every pixel multiplies by the middle of the picture. **Skips when there is no
/// adapter.**
#[test]
fn an_hd_lineage_zone_frame_reads_its_second_tap_about_the_centre() {
    let Some(gpu) = gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let p = Params {
        exposure: Exposure::Held(law::RESET_EXPOSURE),
        ..mall()
    };
    let size = (960, 544);
    let chain = Chain::new(&gpu.device, FORMAT, size, p).expect("the chain builds");
    chain.set_zone(Some(zone_hd([0.0; 2])));
    let pixels = blurred_edge_at(&gpu, &chain, 0.0, size);
    let row = (row_bytes(size.0) * size.1 / 2) as usize;
    let got = i32::from(pixels[row + 959 * 4]);
    // The middle of a step from 0 to 0.5.
    let want = law::zone_hd_composite([0.5; 3], [0.25; 3], [0.0; 3], 0.2, [1.0, 0.0]);
    assert!((got - byte(want[0])).abs() <= 3, "{got} against {want:?}");
    let tap = law::zone_second_tap([0.0, 1.0], [1.005; 2]);
    assert!(
        (tap[0] + 0.0025).abs() < 1e-6 && (tap[1] - 1.0025).abs() < 1e-6,
        "{tap:?}"
    );
}
