//! The 2048-lineage sun flare's occlusion pass and draw over a black scene: Omega's cone term
//! (`stale + scale * mean(open * mask)`) halves the flare when scenery covers the sun and keeps
//! it, 2048's visibility query removes it.
//!
//! Dropping the occlusion pass, the term's stale part, the query's depth test or the draw turns
//! this red. The textures are flat opaque white, so the test reads geometry and occlusion, not
//! the authored texels.
//!
//! **Skips when there is no adapter.**

use oag_core::math::{Vec3, camera};
use oag_fx::sun_flare::{Atlas, Occlusion, Placement, Rays, Setup, pipeline::Pipeline};
use oag_gpu::formats::SceneStore;
use oag_mesh::mesh_render::DEPTH_FORMAT;

/// 64 RGBA8 texels are one 256-byte row, the copy's alignment.
const SIZE: u32 = 64;

fn white(size: u32) -> Atlas {
    Atlas {
        width: size,
        height: size,
        levels: vec![vec![255; (size * size * 4) as usize]],
    }
}

fn setup(occlusion: Occlusion) -> Setup {
    Setup {
        direction: Vec3::new(-0.2, 0.15, -1.0).normalize().into(),
        sun_colour: [0.04; 3],
        scale: 1.0,
        sun_scale: 0.0,
        brightness: 1.0,
        sun_brightness: 1.0,
        rays: Rays::None,
        occlusion,
        textures: [white(2), white(2), white(2)],
    }
}

/// The summed red channel after the flare over black with the scene's depth at `depth`
/// everywhere (1.0 is the sky, 0.0 something against the camera), drawn `frames` times.
fn red_sum(setup: &Setup, depth: f32, frames: usize) -> Option<u64> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    device.on_uncaptured_error(std::sync::Arc::new(|e| panic!("wgpu validation: {e}")));
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let pipeline = Pipeline::new(&device, &queue, format, SceneStore::Computed, false, setup)
        .expect("white textures build");
    let size = wgpu::Extent3d {
        width: SIZE,
        height: SIZE,
        depth_or_array_layers: 1,
    };
    let texture = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun flare draw"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let depth_texture = texture(
        DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let depth_view = depth_texture.create_view(&Default::default());
    let colour = texture(
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let colour_view = colour.create_view(&Default::default());
    let view = camera::look_at(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
    let projection = camera::perspective(60f32.to_radians(), 1.0, 0.1, 10000.0);
    let placement = Placement::new(
        setup,
        view,
        projection,
        [0.0, 0.0, SIZE as f32, SIZE as f32],
    )
    .expect("the sun is in view");
    for _ in 0..frames {
        let mut encoder = device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun flare scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &colour_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(depth),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        pipeline.encode(
            &device,
            &queue,
            &mut encoder,
            &colour_view,
            &depth_view,
            &placement,
        );
        queue.submit([encoder.finish()]);
    }
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sun flare readback"),
        size: u64::from(SIZE * SIZE * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        colour.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE * 4),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("mapped"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback completes");
    let bytes = readback
        .slice(..)
        .get_mapped_range()
        .expect("mapped")
        .to_vec();
    Some(bytes.chunks(4).map(|texel| u64::from(texel[0])).sum())
}

fn cone() -> Occlusion {
    Occlusion::Cone {
        half_angle: 0.013_09,
        scale: 1.0,
        stale: 1.0,
        mask: white(32),
    }
}

#[test]
fn omegas_cone_keeps_half_the_flare_over_a_covered_sun() {
    let Some(open) = red_sum(&setup(cone()), 1.0, 1) else {
        eprintln!("no adapter: skipped");
        return;
    };
    let covered = red_sum(&setup(cone()), 0.0, 1).expect("the adapter was there a moment ago");
    assert!(
        covered > 0,
        "the stale term keeps the flare over a covered sun"
    );
    // Term 2.0 open, 1.0 covered: twice the light, within the 8-bit rounding.
    let ratio = open as f64 / covered as f64;
    assert!(
        (1.8..2.2).contains(&ratio),
        "open {open}, covered {covered}"
    );
}

#[test]
fn the_2048_query_draws_over_an_open_sun_and_nothing_over_a_covered_one() {
    let query = Occlusion::Query {
        distance: 2000.0,
        size: 120.0,
    };
    let Some(open) = red_sum(&setup(query.clone()), 1.0, 3) else {
        eprintln!("no adapter: skipped");
        return;
    };
    assert!(open > 0, "an open sun adds light");
    let covered = red_sum(&setup(query), 0.0, 3).expect("the adapter was there a moment ago");
    assert_eq!(covered, 0, "light added over a covered sun");
}
