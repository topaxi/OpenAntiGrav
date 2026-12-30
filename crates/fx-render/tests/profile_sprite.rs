//! `psys.wesl`'s procedural profile, read back off a real device, against
//! `oag_fx::psys::profile::shaded`, which a console's sprite is made from: the two are one law.
//!
//! **Skips when there is no adapter.**

use crate::target::{self, Target};
use oag_fx::psys::profile::shaded;
use oag_fx_render::psys::Pipeline;
use oag_mesh::mesh::GpuVertex;
use oag_mesh_render::mesh_render::Velocity;

const SIZE: u32 = 64;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const STORE: oag_display::scene_store::SceneStore = oag_display::scene_store::SceneStore::Computed;

#[test]
fn the_sprites_law_is_the_shaders() {
    let Some((device, queue)) = target::device() else {
        return;
    };
    for cap in [0.5, 0.2, 0.05] {
        let corner = |x: f32, y: f32| GpuVertex {
            position: [x, y, 0.5],
            normal: [0.0, 0.0, 1.0],
            colour: [1.0; 4],
            texcoord: [(x + 1.0) / 2.0, (1.0 - y) / 2.0],
            lit: cap,
            ..bytemuck::Zeroable::zeroed()
        };
        let quad = [(-1, -1), (1, -1), (-1, 1), (1, -1), (1, 1), (-1, 1)]
            .map(|(x, y)| corner(x as f32, y as f32));
        let mut pipeline = Pipeline::new(&device, FORMAT, STORE, 1, Velocity::None);
        let whole = oag_core::math::Mat4::IDENTITY.to_cols_array_2d();
        pipeline.upload(&queue, &whole, 1.0, &quad, &[]);
        let target = Target::new(&device, FORMAT, (SIZE, SIZE));
        let mut encoder = device.create_command_encoder(&Default::default());
        target.draw(&mut encoder, [0.0; 3], 1.0, |pass| {
            pipeline.draw(pass, pipeline.drawn());
        });
        let bytes = target.read(&device, &queue, encoder);
        let mut brightest = 0;
        for (i, texel) in bytes.as_chunks::<4>().0.iter().enumerate() {
            let [x, y] = [i as u32 % SIZE, i as u32 / SIZE];
            let [colour, alpha] = shaded([x, y].map(|c| (c as f32 + 0.5) / SIZE as f32), cap);
            // Added to black by its alpha.
            let want = colour * alpha * 255.0;
            brightest = brightest.max(texel[0]);
            assert!(
                (f32::from(texel[0]) - want).abs() <= 1.5,
                "cap {cap}, {x} {y}: {} for {want}",
                texel[0]
            );
        }
        assert!(brightest > 200, "the glow is in the picture: {brightest}");
    }
}
