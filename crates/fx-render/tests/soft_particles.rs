//! `psys::soft` on a real device, read back: a particle a surface stands in front of fades out
//! instead of ending, and one in the open draws as the plain pipeline draws it.
//!
//! **Skips when there is no adapter.**

use crate::target::{self, Target};
use oag_core::math::camera::perspective;
use oag_fx::psys::sprite::{Sheet, Sprite};
use oag_fx_render::psys::{Pipeline, soft::Placement};
use oag_mesh::mesh::GpuVertex;
use oag_mesh_render::mesh_render::{DEPTH_FORMAT, Velocity};

const SIZE: u32 = 8;
const NEAR: f32 = 0.1;
const FAR: f32 = 1000.0;
/// The quad's distance, and half its edge: how far behind a surface it still shows.
const AWAY: f32 = 40.0;
const HALF: f32 = 24.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const STORE: oag_display::scene_store::SceneStore = oag_display::scene_store::SceneStore::Computed;

fn quad(sheet: &mut Sheet) -> Vec<GpuVertex> {
    let rect = sheet
        .place(&Sprite {
            width: 4,
            height: 4,
            rgba: [255u8; 4].repeat(16).into(),
            chain: None,
        })
        .expect("the sprite fits");
    let corner = |x: f32, y: f32| GpuVertex {
        position: [x * HALF, y * HALF, -AWAY],
        normal: [1.0, 0.0, 0.0],
        colour: [0.8, 0.8, 0.8, 1.0],
        texcoord: [(rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0],
        ..bytemuck::Zeroable::zeroed()
    };
    [(-1, -1), (1, -1), (-1, 1), (1, -1), (1, 1), (-1, 1)]
        .map(|(x, y)| corner(x as f32, y as f32))
        .to_vec()
}

/// The red at the frame's centre with a surface `surface` away over the whole frame, in a depth
/// of `samples`; `None` for no surface at all.
fn centre_red(surface: Option<f32>, samples: u32, soft: bool) -> Option<u8> {
    let (device, queue) = target::device()?;
    let mut pipeline = Pipeline::new(&device, FORMAT, STORE, 1, Velocity::None);
    let mut sheet = Sheet::default();
    let additive = quad(&mut sheet);
    pipeline.sync_sheet(&queue, &sheet);
    let projection = perspective(std::f32::consts::FRAC_PI_2, 1.0, NEAR, FAR);
    let view_projection = projection.to_cols_array_2d();
    pipeline.upload(&queue, &view_projection, 1.0, &additive, &[]);

    let depth = surface.map_or(1.0, |w| FAR * (w - NEAR) / (w * (FAR - NEAR)));
    let target = Target::new(&device, FORMAT, (SIZE, SIZE));
    let mut encoder = device.create_command_encoder(&Default::default());
    target.draw(&mut encoder, [0.0; 3], depth, |pass| {
        if !soft {
            pipeline.draw(pass, pipeline.drawn());
        }
    });
    if soft {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene depth"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let depth_view = texture.create_view(&Default::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene depth"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(depth),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let placement = Placement {
            additive,
            view_projection,
            depth_offset: projection.w_axis.z,
            draw_alpha: 1.0,
            viewport: (0.0, 0.0, SIZE as f32, SIZE as f32),
            ..Default::default()
        };
        pipeline.soft(&device, FORMAT, STORE, samples).encode(
            &device,
            &mut encoder,
            &target.colour_view,
            &depth_view,
            &placement,
        );
    }
    let bytes = target.read(&device, &queue, encoder);
    Some(bytes[((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize])
}

#[test]
fn a_particle_in_front_of_everything_draws_as_the_plain_pipeline_draws_it() {
    for samples in [1, 4] {
        for surface in [None, Some(AWAY + 0.5)] {
            let Some(red) = centre_red(surface, samples, true) else {
                return;
            };
            let plain = centre_red(surface, samples, false).expect("the same device");
            assert!(plain > 150, "the quad is in the picture: {plain}");
            assert!(
                red.abs_diff(plain) <= 1,
                "{surface:?}, {samples} samples: {red} against {plain}"
            );
        }
    }
}

#[test]
fn a_surface_in_front_fades_a_particle_over_half_its_edge() {
    for samples in [1, 4] {
        let Some(full) = centre_red(None, samples, true) else {
            return;
        };
        // Just behind, then a quarter, half and three quarters of the way out.
        let shown: Vec<f32> = [0.1, HALF * 0.25, HALF * 0.5, HALF * 0.75]
            .map(|gap| {
                let red = centre_red(Some(AWAY - gap), samples, true).expect("the same device");
                f32::from(red) / f32::from(full)
            })
            .to_vec();
        assert!(shown[0] > 0.98, "no step at the surface: {shown:?}");
        assert!((shown[2] - 0.5).abs() < 0.02, "halfway is half: {shown:?}");
        assert!(shown.windows(2).all(|w| w[1] < w[0] - 0.05), "{shown:?}");
    }
}

#[test]
fn a_particle_well_behind_a_surface_is_hidden() {
    let Some(red) = centre_red(Some(AWAY - HALF - 1.0), 1, true) else {
        return;
    };
    assert_eq!(red, 0);
}
