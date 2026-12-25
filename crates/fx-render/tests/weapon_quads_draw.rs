//! The Cannon's quad pipeline and the depth it writes: two additive quads, the nearer drawn
//! first, as the bolt's crossed pair can be.
//!
//! **Skips when there is no adapter.**

use crate::target::{self, Target};
use oag_display::scene_store::SceneStore;
use oag_fx::weapon_quads::FlareTexture;
use oag_fx_render::weapon_quads::Pipeline;
use oag_mesh::mesh::GpuVertex;
use oag_mesh_render::mesh_render::Velocity;

const SIZE: u32 = 64;

/// Two triangles over the whole of clip space at depth `z`, a quarter red.
fn quad(z: f32) -> [GpuVertex; 6] {
    [
        [-1., -1.],
        [1., -1.],
        [-1., 1.],
        [-1., 1.],
        [1., -1.],
        [1., 1.],
    ]
    .map(|[x, y]| GpuVertex {
        position: [x, y, z],
        normal: [0.0, 0.0, 1.0],
        colour: [0.25, 0.0, 0.0, 1.0],
        texcoord: [0.5, 0.5],
        lit: 0.0,
        ..bytemuck::Zeroable::zeroed()
    })
}

/// The centre texel's red after the near quad and then the far one.
fn centre_red(depth_write: bool) -> Option<u8> {
    let (device, queue) = target::device()?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let white = FlareTexture {
        width: 1,
        height: 1,
        rgba: vec![255; 4],
        mips: Vec::new(),
        lod_bias: 0.0,
    };
    let mut pipeline = Pipeline::new(
        &device,
        &queue,
        format,
        SceneStore::Computed,
        &white,
        &white,
        1,
        Velocity::None,
        depth_write,
    );
    let identity = [
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 1.],
    ];
    let both: Vec<GpuVertex> = [quad(0.2), quad(0.5)].concat();
    pipeline.upload(&queue, &identity, &both, &[]);
    let target = Target::new(&device, format, (SIZE, SIZE));
    let mut encoder = device.create_command_encoder(&Default::default());
    let drawn = pipeline.drawn();
    target.draw(&mut encoder, [0.0; 3], 1.0, |pass| {
        pipeline.draw(pass, drawn)
    });
    let bytes = target.read(&device, &queue, encoder);
    let centre = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
    Some(bytes[centre])
}

/// Without the depth write the far quad adds to the near one; with it the far one is cut away.
#[test]
fn a_quad_behind_another_adds_its_light_only_when_depth_is_not_written() {
    let Some(written) = centre_red(true) else {
        eprintln!("no adapter: skipped");
        return;
    };
    let unwritten = centre_red(false).expect("the adapter was there a moment ago");
    assert!(written > 0, "the near quad drew nothing");
    assert!(
        unwritten >= written.saturating_mul(2) - 2,
        "{unwritten} without the write, {written} with it"
    );
}
