//! A packed eye is drawn with Omega's and 2048's glow spaced by the whole picture
//! (`docs/rendering/stereo.md`, "A packed eye has its slot's pixels"): the chains' own reach tests
//! are in `oag-post`, this one holds the scene to telling them the eye's share.

use super::scene_build::test_gpu;
use super::split_blur::hull_scene;
use super::split_exposure::{omega_params, wo_params};
use super::*;
use crate::stereo::EyePair;
use oag_display::display::{Fov, MotionBlur, Msaa, Shadows};

/// The picture's side. Omega's levels are 540 rows whatever the picture, so a small one would
/// show no reach at all.
const PICTURE: u32 = 512;

fn target(device: &wgpu::Device, width: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("stereo glow test target"),
        size: wgpu::Extent3d {
            width,
            height: PICTURE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The red bytes of `texture`, row by row, its width a multiple of 64.
fn red(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<f64> {
    let size = texture.size();
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("stereo glow test readback"),
        size: u64::from(size.width * size.height * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * 4),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit(Some(encoder.finish()));
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("the readback maps"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = buffer.slice(..).get_mapped_range().expect("mapped");
    data.iter().step_by(4).map(|&v| f64::from(v)).collect()
}

/// The settings every draw here takes.
fn settings() -> ViewSettings<'static> {
    ViewSettings {
        fov: Fov::AUTHORED,
        cull: false,
        pvs_cull: false,
        anim_seconds: None,
        shadows: Shadows::Off,
        camera_jitter: None,
        zone_spectrum: &[],
        portal: None,
    }
}

/// Omega's tone map with a bloom that takes anything the fixture draws.
fn omega() -> oag_post::omega_tonemap::Params {
    oag_post::omega_tonemap::Params {
        composite: oag_post::omega_tonemap::Composite {
            bloom: Some(oag_post::omega_tonemap::Bloom {
                threshold: 0.02,
                offset: 0.1,
                scale: 1.0,
                power: 1.0,
                alpha_scale: 0.0,
                blend_factors: [2.0, 2.0, 2.0, 2.0],
            }),
            ..oag_post::omega_tonemap::Composite::NONE
        },
        ..omega_params()
    }
}

/// 2048's composite with a gate that lets the fixture's hull glow.
fn wo() -> oag_post::wo_composite::Params {
    oag_post::wo_composite::Params {
        bloom_factor: 2.0,
        bloom_gate: 0.0,
        ..wo_params()
    }
}

/// The mean distance of the side-by-side eye from the mono picture squeezed into its columns, in
/// grey levels of the red channel.
fn apart(omega: Option<oag_post::omega_tonemap::Params>, is_wo: bool) -> Option<f64> {
    let (device, queue) = test_gpu()?;
    let race = race_with_a_grid();
    let params = (None, omega, is_wo.then(wo));
    let scene = |width: u32| {
        let mut scene = hull_scene(
            &device,
            &queue,
            &race,
            Msaa::Off,
            params.0,
            params.1,
            params.2,
        );
        scene.resize(&device, wgpu::TextureFormat::Rgba8Unorm, (width, PICTURE));
        scene
    };
    let mono = target(&device, PICTURE);
    let mut encoder = device.create_command_encoder(&Default::default());
    scene(PICTURE).render(
        Encoding {
            gpu: Gpu {
                device: &device,
                queue: &queue,
                view: &mono.create_view(&Default::default()),
            },
            encoder: &mut encoder,
        },
        &race,
        (0.0, 0.0, PICTURE as f32, PICTURE as f32),
        settings(),
        WindowEffects::default(),
    );
    queue.submit(Some(encoder.finish()));
    let mono = red(&device, &queue, &mono);

    let (width, height) = (PICTURE / 2, PICTURE);
    let eye = scene(width);
    eye.set_squeeze(0.5);
    let targets = [target(&device, width), target(&device, width)];
    let views = targets
        .each_ref()
        .map(|target| target.create_view(&Default::default()));
    eye.render_stereo(
        views.each_ref().map(|view| Gpu {
            device: &device,
            queue: &queue,
            view,
        }),
        &race,
        (0.0, 0.0, width as f32, height as f32),
        (
            settings(),
            [MotionBlur::Off; 2].map(|motion_blur| WindowEffects {
                motion_blur,
                ..Default::default()
            }),
        ),
        (
            EyePair { a: 0.0, b: 0.0 },
            oag_display::stereo::Layout::SideBySide,
        ),
        |_, _, _, _| {},
    );
    let left = red(&device, &queue, &targets[0]);
    let mut sum = 0.0;
    for y in 0..height {
        for x in 0..width {
            let at = (y * PICTURE + 2 * x) as usize;
            let whole = (mono[at] + mono[at + 1]) / 2.0;
            sum += (whole - left[(y * width + x) as usize]).abs();
        }
    }
    Some(sum / f64::from(width * height))
}

/// Fails when the scene draws a packed eye's chain without its share of the picture.
#[test]
fn a_packed_eye_of_omega_and_2048_glows_as_the_mono_picture_does() {
    for (name, omega, is_wo) in [("Omega", Some(omega()), false), ("2048", None, true)] {
        let Some(off) = apart(omega, is_wo) else {
            return;
        };
        println!("{name}: {off:.3}");
        assert!(off < 1.0, "{name}: the eye is {off:.3} from the picture");
    }
}
