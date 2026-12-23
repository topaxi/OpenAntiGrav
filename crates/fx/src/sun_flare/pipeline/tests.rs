//! The occlusion pass in a packed stereo eye, on a real device: the sun's probe is a disc of the
//! picture, and each eye smooths it from its own value. The tests skip where there is no adapter.

use super::*;
use crate::sun_flare::{Probe, SphereProbe};
use oag_display::scene_store::SceneStore;

/// The whole picture's side and the sun probe's radius in it, in pixels.
const PICTURE: u32 = 200;
const RADIUS: f32 = 40.0;
/// The depth the sun's primitive is tested at; a scene nearer than this covers it.
const SUN_DEPTH: f32 = 0.5;

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: Pipeline,
}

fn atlas(side: u32) -> Atlas {
    Atlas {
        width: side,
        height: side,
        levels: vec![vec![255; (side * side * 4) as usize]],
    }
}

impl Rig {
    fn new(occlusion: Occlusion) -> Option<Self> {
        let instance = wgpu::Instance::default();
        let Some(adapter) = oag_gpu::test_adapter::ordered(&instance).into_iter().next() else {
            eprintln!("no GPU adapter: skipping");
            return None;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .expect("a device with no extra features");
        let setup = Setup {
            sun: true,
            direction: [0.0, 0.0, -1.0],
            sun_colour: [1.0; 3],
            scale: 1.0,
            sun_scale: 1.0,
            brightness: 1.0,
            sun_brightness: 1.0,
            rays: crate::sun_flare::Rays::None,
            occlusion,
            textures: [atlas(1), atlas(1), atlas(1)],
            sprite_texture: None,
            sprite_lod_bias: 0.0,
        };
        let pipeline = Pipeline::new(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8Unorm,
            SceneStore::Computed,
            false,
            &setup,
        )
        .expect("the flare builds");
        Some(Self {
            device,
            queue,
            pipeline,
        })
    }

    /// A depth picture of `size`, covering the sun (depth 0) where `covered` says.
    fn depth(&self, size: (u32, u32), covered: impl Fn(u32, u32) -> bool) -> wgpu::TextureView {
        let texels: Vec<f32> = (0..size.1)
            .flat_map(|y| (0..size.0).map(move |x| (x, y)))
            .map(|(x, y)| if covered(x, y) { 0.0 } else { 1.0 })
            .collect();
        self.device
            .create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor {
                    label: Some("sun test depth"),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                wgpu::util::TextureDataOrder::MipMajor,
                bytemuck::cast_slice(&texels),
            )
            .create_view(&Default::default())
    }

    /// One frame of one view: `share` of the picture's columns and rows, `eye` as
    /// [`Placement::eye`]. Returns the occlusion value it left.
    fn draw(&self, depth: &wgpu::TextureView, share: (f32, f32), eye: Option<bool>) -> f32 {
        let size = (PICTURE as f32 * share.0, PICTURE as f32 * share.1);
        let placement = Placement {
            quads: Vec::new(),
            probe: Probe {
                centre: [size.0 / 2.0, size.1 / 2.0],
                radius: RADIUS * share.1,
                depth: SUN_DEPTH,
            },
            sprite_probes: [SphereProbe::default(); MAX_SPRITES],
            projection: oag_core::math::Mat4::IDENTITY,
            sprites: Vec::new(),
            sprite_view: None,
            viewport: [0.0, 0.0, size.0, size.1],
            squeeze: share.0 / share.1,
            eye,
        };
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun test target"),
            size: wgpu::Extent3d {
                width: size.0 as u32,
                height: size.1 as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.pipeline.encode(
            &self.device,
            &self.queue,
            &mut encoder,
            &target.create_view(&Default::default()),
            depth,
            &placement,
        );
        self.queue.submit(Some(encoder.finish()));
        self.value([
            0,
            0,
            size.0 as u32,
            size.1 as u32,
            u32::from(eye == Some(true)),
        ])
    }

    fn value(&self, key: [u32; 5]) -> f32 {
        let views = self.pipeline.views.borrow();
        let view = views.iter().find(|v| v.key == key).expect("the view drew");
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun test readback"),
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            view.targets[view.current].texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: OCCLUSION_WIDTH,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("the readback maps"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU");
        let data = readback.slice(..).get_mapped_range().expect("mapped");
        f32::from_le_bytes([data[0], data[1], data[2], data[3]])
    }
}

const QUERY: Occlusion = Occlusion::Query {
    distance: 1.0,
    size: 1.0,
};

/// Omega's cone over a full-white 32x32 mask, `stale` 0 and `scale` 1: the value is the share of
/// the square that is open.
fn cone() -> Occlusion {
    Occlusion::Cone {
        half_angle: 0.1,
        stale: 0.0,
        scale: 1.0,
        mask: atlas(32),
    }
}

/// A scene covering the picture left of a column, or above a row, `10` pixels short of the sun.
/// A probe that is an oval of the eye covers a different share of it. Fails when
/// [`Placement::squeeze`] does not reach the shader.
#[test]
fn a_packed_eyes_sun_probe_is_the_pictures() {
    let mut off = Vec::new();
    for (name, occlusion) in [("2048 disc", QUERY), ("Omega cone", cone())] {
        let Some(rig) = Rig::new(occlusion) else {
            return;
        };
        let edge = PICTURE / 2 - 10;
        for (axis, across) in [("column", true), ("row", false)] {
            let ratio = |share: (f32, f32)| {
                let size = (
                    (PICTURE as f32 * share.0) as u32,
                    (PICTURE as f32 * share.1) as u32,
                );
                let depth = rig.depth(size, |x, y| {
                    let (at, share) = if across { (x, share.0) } else { (y, share.1) };
                    ((at as f32 + 0.5) / share) < edge as f32
                });
                rig.draw(&depth, share, None)
            };
            let whole = ratio((1.0, 1.0));
            for (packing, share) in [("side by side", (0.5, 1.0)), ("top and bottom", (1.0, 0.5))] {
                let eye = ratio(share);
                println!("{name} {axis} {packing}: {eye:.4} against {whole:.4}");
                if (eye - whole).abs() >= 0.03 {
                    off.push(format!("{name} {axis} {packing}: {eye} against {whole}"));
                }
            }
        }
    }
    assert!(off.is_empty(), "{off:?}");
}

/// The left eye sees the sun and the right has it covered, both over one viewport. Each eye's
/// value is what it would be alone: a history keyed by the viewport makes the left eye climb
/// from the right's zero. Fails when [`Placement::eye`] does not key the history.
#[test]
fn each_eye_smooths_its_own_occlusion() {
    let Some(rig) = Rig::new(QUERY) else {
        return;
    };
    let whole = (1.0, 1.0);
    let open = rig.depth((PICTURE, PICTURE), |_, _| false);
    let covered = rig.depth((PICTURE, PICTURE), |_, _| true);
    for frame in 0..6 {
        let left = rig.draw(&open, whole, Some(false));
        let right = rig.draw(&covered, whole, Some(true));
        println!("frame {frame}: left {left:.3} right {right:.3}");
        assert_eq!((left, right), (1.0, 0.0), "frame {frame}");
    }
}

/// Two eyes that see the same are equal to the mono picture at every step of the climb back after
/// the sun is uncovered, from the first stereo frame on, also after a mono frame between two
/// stereo runs. Fails when the right eye starts fresh or carries an old value.
#[test]
fn equal_eyes_climb_as_the_mono_picture_does() {
    let (Some(mono), Some(stereo)) = (Rig::new(QUERY), Rig::new(QUERY)) else {
        return;
    };
    let whole = (1.0, 1.0);
    let depths = |rig: &Rig| {
        (
            rig.depth((PICTURE, PICTURE), |_, _| false),
            rig.depth((PICTURE, PICTURE), |_, _| true),
        )
    };
    let (mono_open, mono_covered) = depths(&mono);
    let (open, covered) = depths(&stereo);
    mono.draw(&mono_covered, whole, None);
    stereo.draw(&covered, whole, None);
    let mut climbed = Vec::new();
    for frame in 0..10 {
        if frame == 5 {
            // A paused or photographed frame: one picture, then stereo again.
            mono.draw(&mono_open, whole, None);
            stereo.draw(&open, whole, None);
        }
        let want = mono.draw(&mono_open, whole, None);
        let left = stereo.draw(&open, whole, Some(false));
        let right = stereo.draw(&open, whole, Some(true));
        assert_eq!((left, right), (want, want), "frame {frame}");
        climbed.push(want);
    }
    assert!(climbed[0] < 0.5 && climbed[9] > 0.9, "{climbed:?}");
}
