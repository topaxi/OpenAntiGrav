//! The spot-light maps: each craft lands in its lamp's square as the depth of its far side, and a
//! view with no craft under a lamp records nothing.
//!
//! Skips when there is no adapter.

use oag_core::math::{Mat4, Vec3};
use oag_mesh_render::mesh_render::Geometry;
use oag_mesh_render::mesh_render::spot_table::{LAMP_LAYER, lamp_square};
use oag_render::shadow::lamp::{LampDraw, Maps};
use oag_render::shadow::map::{Caster, DEPTH_SIZE, Map, Resolution};

/// Positions alone: the caster reads nothing else.
fn quad(device: &wgpu::Device, queue: &wgpu::Queue) -> (Geometry, wgpu::Buffer) {
    use bytemuck::Zeroable;
    // Counter-clockwise seen from below, so its back faces up.
    let vertices = [
        [-1.0, 0.0, -1.0],
        [1.0, 0.0, -1.0],
        [1.0, 0.0, 1.0],
        [-1.0, 0.0, 1.0],
    ]
    .map(|position| oag_mesh::mesh::GpuVertex {
        position,
        ..Zeroable::zeroed()
    });
    let indices = [0u32, 1, 2, 0, 2, 3];
    let buffer = |bytes: &[u8], usage| {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes.len() as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, bytes);
        buffer
    };
    (
        Geometry::single(
            buffer(bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX),
            4,
        ),
        buffer(bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
    )
}

/// The lamp layer, row-major.
fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, map: &Map) -> Vec<f32> {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(DEPTH_SIZE * DEPTH_SIZE * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: LAMP_LAYER,
            },
            ..map.depth_texture().as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(DEPTH_SIZE * 4),
                rows_per_image: Some(DEPTH_SIZE),
            },
        },
        wgpu::Extent3d {
            width: DEPTH_SIZE,
            height: DEPTH_SIZE,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("draining the queue");
    let view = buffer.slice(..).get_mapped_range().expect("mapping");
    view.as_chunks()
        .0
        .iter()
        .map(|&texel| f32::from_le_bytes(texel))
        .collect()
}

#[test]
fn a_craft_lands_in_its_lamps_square_with_its_front_faces_culled() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("requesting the device");
    let map = Map::with_lamp_layer(&device, Resolution::ORIGINAL, true);
    let mut maps = Maps::new(&device, map.depth_texture());
    let (geometry, indices) = quad(&device, &queue);
    let whole = 0..6;
    let ranges = std::slice::from_ref(&whole);
    // Ten units over the quad, looking straight down through a right angle: 1 to 30.
    let matrix = oag_core::math::camera::perspective(std::f32::consts::FRAC_PI_2, 1.0, 1.0, 30.0)
        * oag_core::math::camera::look_at(Vec3::Y * 10.0, Vec3::ZERO, Vec3::Z);
    let draw = |rank, model| LampDraw {
        rank,
        matrix,
        caster: Caster {
            geometry: &geometry,
            indices: &indices,
            ranges,
            model,
        },
    };
    let turned = Mat4::from_rotation_x(std::f32::consts::PI);
    let mut render = |draws: &[LampDraw<'_>]| {
        let mut encoder = device.create_command_encoder(&Default::default());
        maps.render(&queue, &mut encoder, draws);
        queue.submit([encoder.finish()]);
        (maps.draws(), read_back(&device, &queue, &map))
    };
    let (count, depth) = render(&[
        draw(0, Mat4::IDENTITY),
        draw(1, turned),
        draw(2, Mat4::IDENTITY),
    ]);
    assert_eq!(count, 3);
    let covered = |rank| {
        let (x, side) = lamp_square(rank, DEPTH_SIZE);
        let texels: Vec<f32> = (0..side)
            .flat_map(|row| (x..x + side).map(move |column| (row * DEPTH_SIZE + column) as usize))
            .map(|at| depth[at])
            .filter(|&texel| texel < 1.0)
            .collect();
        (
            texels.len() as f32 / (side * side) as f32,
            texels.first().copied(),
        )
    };
    // Two units across at ten away is a tenth of the square each way.
    let (share, nearest) = covered(0);
    assert!((share - 0.01).abs() < 0.001, "{share}");
    let expected = 30.0 / 29.0 * (1.0 - 1.0 / 10.0);
    assert!((nearest.expect("a texel") - expected).abs() < 1e-3);
    assert_eq!(covered(1).0, 0.0, "a face turned to the lamp is culled");
    assert!((covered(2).0 - 0.01).abs() < 0.002, "{}", covered(2).0);
    assert_eq!(
        depth.iter().filter(|&&texel| texel < 1.0).count(),
        [0, 2]
            .map(|rank| {
                let (_, side) = lamp_square(rank, DEPTH_SIZE);
                (covered(rank).0 * (side * side) as f32).round() as usize
            })
            .iter()
            .sum::<usize>(),
        "nothing outside the two squares"
    );
    let (count, after) = render(&[]);
    assert_eq!(count, 0);
    assert!(after == depth, "an empty view records no pass");
}
