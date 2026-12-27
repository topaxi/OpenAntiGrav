//! Draws a craft's hull shadow under a drawn road and counts the pixels it darkens.
//!
//! The polygon is laid on the collision floor and the drawn road can stand above that
//! (`docs/rendering/shadows.md`, "The drawn road stands above the collision floor"): a shadow
//! lost there leaves a frame that still renders, so the pixels are the only observable.
//!
//! Skips when there is no adapter.

use oag_core::math::{Vec3, camera};
use oag_mesh::craft_shadow::DEPTH_PULL;
use oag_mesh::mesh::GpuVertex;
use oag_mesh_render::mesh_render::{DEPTH_FORMAT, Velocity};
use oag_render::shadow::Pipeline;

const SIZE: u32 = 64;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// How far below the eye the collision floor lies.
const FLOOR: f32 = -10.0;

fn vertex(position: [f32; 3], pull: f32) -> GpuVertex {
    GpuVertex {
        position,
        normal: [0.0, 1.0, 0.0],
        colour: [0.0, 0.0, 0.0, 1.0],
        texcoord: [0.5, 0.5],
        lit: pull,
        ..bytemuck::Zeroable::zeroed()
    }
}

/// How many pixels a shadow on the floor darkens, seen from straight above through a drawn road
/// `road` units nearer the eye.
fn darkened(device: &wgpu::Device, queue: &wgpu::Queue, road: f32, pull: f32) -> usize {
    let projection = camera::perspective(1.0, 1.0, 0.1, 1000.0);
    let view = camera::look_at(Vec3::ZERO, Vec3::NEG_Y, Vec3::Z);
    let clip = projection * view;
    let on_road = clip.project_point3(Vec3::new(0.0, FLOOR + road, 0.0)).z;
    let mut pipeline = Pipeline::new(device, queue, FORMAT, &[], 1, Velocity::None);
    let [a, b, c, d] = [[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]]
        .map(|[x, z]| vertex([x, FLOOR, z], pull));
    pipeline.upload(queue, &clip.to_cols_array_2d(), &[], &[a, b, c, a, c, d]);

    let texture = |label, format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let colour = texture("colour", FORMAT, wgpu::TextureUsages::COPY_SRC);
    let depth = texture("depth", DEPTH_FORMAT, wgpu::TextureUsages::empty());
    let colour_view = colour.create_view(&Default::default());
    let depth_view = depth.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hull shadow"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &colour_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(on_road),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pipeline.draw(&mut pass, pipeline.runs());
    }
    let row = SIZE * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        colour.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(SIZE),
            },
        },
        colour.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("draining the queue");
    let view = slice.get_mapped_range().expect("mapping");
    view.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] < 128)
        .count()
}

#[test]
fn a_road_drawn_above_the_collision_floor_does_not_bury_the_shadow() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let open = darkened(&device, &queue, -1.0, 0.0);
    assert!(open > 100, "{open} pixels on a road below the polygon");
    // Without the pull the road covers it, which is what the pull is for.
    assert_eq!(darkened(&device, &queue, 1.0, 0.0), 0);
    // With it the shadow is whole and in the same place: the same pixels, not a larger outline.
    assert_eq!(darkened(&device, &queue, 1.0, DEPTH_PULL), open);
    // A surface well in front of the floor still hides it.
    assert_eq!(darkened(&device, &queue, DEPTH_PULL + 1.0, DEPTH_PULL), 0);
}
