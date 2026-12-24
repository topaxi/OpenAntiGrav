//! The wake of 2048's own craft on a picture of one colour: the strip's centre is that picture
//! through the wake's colour with its glow on top, its edge and whatever stands in front of it are
//! left as they were (`docs/ghidra/functions/vita-2048-eu-v104/exhaust.md`, "The turbulence
//! trail").
//!
//! **Skips when there is no adapter.**

use crate::target::{self, Target};
use oag_fx::exhaust::wake::Placement;
use oag_fx::exhaust::wake::WakeVertex;
use oag_fx_render::exhaust::wake::Pipeline;

/// 32 float texels are one 512-byte row.
const SIZE: u32 = 32;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const GREY: f64 = 0.5;

/// A strip up the middle of the view, half its width, ten units away, with `glow` on its centre.
fn placement(glow: f32) -> Placement {
    let vertex = |x: f32, y: f32, alpha: f32| WakeVertex {
        position: [x, y, -10.0],
        centre: [0.0, y, -10.0],
        colour: if alpha > 0.0 {
            [0.5, 0.5, 1.0, alpha]
        } else {
            [1.0, 1.0, 1.0, 0.0]
        },
        glow: if alpha > 0.0 { [glow, alpha] } else { [0.0; 2] },
    };
    let projection = oag_core::math::camera::perspective(90f32.to_radians(), 1.0, 0.1, 1000.0);
    Placement {
        vertices: [-20.0, 20.0]
            .into_iter()
            .flat_map(|y| {
                [
                    vertex(-5.0, y, 0.0),
                    vertex(0.0, y, 1.0),
                    vertex(5.0, y, 0.0),
                ]
            })
            .collect(),
        strips: vec![2],
        view_projection: projection,
        projection,
        viewport: [0.0, 0.0, SIZE as f32, SIZE as f32],
    }
}

/// The middle row after the wake is drawn over a grey scene standing at window depth `depth`.
fn drawn(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    placement: &Placement,
    depth: f32,
) -> Vec<[f32; 4]> {
    let target = Target::new(device, FORMAT, (SIZE, SIZE));
    let mut encoder = device.create_command_encoder(&Default::default());
    target.draw(&mut encoder, [GREY; 3], depth, |_| ());
    Pipeline::new(device, FORMAT, false).encode(
        device,
        queue,
        &mut encoder,
        &target.colour_view,
        &target.depth_view,
        placement,
    );
    let row = (SIZE * 16) as usize;
    let start = row * SIZE as usize / 2;
    target.read(device, queue, encoder)[start..start + row]
        .as_chunks::<16>()
        .0
        .iter()
        .map(|texel| bytemuck::pod_read_unaligned(texel))
        .collect()
}

#[test]
fn a_wake_tints_the_picture_and_adds_its_glow() {
    let wanted = wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::FLOAT32_BLENDABLE;
    let Some((device, queue)) = target::device_with(wanted) else {
        eprintln!("no GPU adapter with float blending: skipping");
        return;
    };
    // The middle texel's centre is a sixteenth of the way to the strip's edge.
    let near = |got: [f32; 4], want: [f32; 3], what: &str| {
        for (got, want) in got.iter().zip(want) {
            assert!((got - want).abs() < 0.04, "{what}: {got} for {want}");
        }
    };
    let grey = [GREY as f32; 3];
    let dark = drawn(&device, &queue, &placement(0.0), 1.0);
    near(dark[SIZE as usize / 2], [0.25, 0.25, 0.5], "the centre");
    near(dark[2], grey, "beside the strip");
    let lit = drawn(&device, &queue, &placement(0.4), 1.0);
    near(lit[SIZE as usize / 2], [0.65, 0.65, 0.9], "the glow");
    let hidden = drawn(&device, &queue, &placement(0.4), 0.5);
    near(hidden[SIZE as usize / 2], grey, "behind a wall");
    // The strip's own window depth is 0.9901, and no depth test cuts what is just behind a surface.
    let buried = drawn(&device, &queue, &placement(0.0), 0.9871);
    near(
        buried[SIZE as usize / 2],
        [0.425, 0.425, 0.5],
        "just under a surface",
    );
    // A split view or a lowered resolution draws into part of the target.
    let part = Placement {
        viewport: [16.0, 8.0, 16.0, 16.0],
        ..placement(0.0)
    };
    let part = drawn(&device, &queue, &part, 1.0);
    near(part[24], [0.25, 0.25, 0.5], "the centre of the part drawn");
    near(part[SIZE as usize / 2], grey, "the part's edge");
    near(part[8], grey, "outside the part");
}
