//! One ring on a real device, against the pixel program's law
//! (`docs/ghidra/functions/ps4-omega-eu/shockwave.md`, "The programs").

use super::*;
use crate::omega_tonemap::tests::params;
use crate::split_fixture::device;
use oag_core::math::{Mat4, Vec3, camera};

const SIZE: u32 = 64;
const NEAR: f32 = 1.0;
const FAR: f32 = 100.0;
/// How far ahead of the eye the ring is, and the scene behind it.
const AHEAD: f32 = 10.0;
const SCENE: f32 = 30.0;
/// A pixel in the ring's middle band, four units right of the centre.
const AT: (u32, u32) = (44, 33);

fn ring() -> Ripple {
    Ripple {
        centre: [0.0, 0.0, -AHEAD],
        depth_bias: -1.0,
        radii: [0.0, 3.0, 5.0, 8.0],
        strength: 2.0,
        alpha: 0.5,
        phase: 3.0,
        wave: 0.3,
        damping: -0.05,
    }
}

fn projection() -> Mat4 {
    camera::perspective(std::f32::consts::FRAC_PI_2, 1.0, NEAR, FAR)
}

/// The depth a surface `distance` ahead is stored at.
fn stored(distance: f32) -> f32 {
    let clip = projection() * oag_core::math::Vec4::new(0.0, 0.0, -distance, 1.0);
    clip.z / clip.w
}

fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff) / 1024.0;
    match exponent {
        0 => sign * fraction * 2.0_f32.powi(-14),
        _ => sign * (1.0 + fraction) * 2.0_f32.powi(exponent - 15),
    }
}

/// The offsets at [`AT`] after drawing `rings` over a scene `behind` ahead.
fn offsets(rings: &[Ripple], behind: f32) -> Option<[f32; 2]> {
    let (device, queue) = device()?;
    let texture = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let target = texture(
        DISTORTION_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let depth = texture(
        wgpu::TextureFormat::R32Float,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let texels = vec![stored(behind); (SIZE * SIZE) as usize];
    queue.write_texture(
        depth.as_image_copy(),
        bytemuck::cast_slice(&texels),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIZE * 4),
            rows_per_image: None,
        },
        depth.size(),
    );
    let view = target.create_view(&Default::default());
    let chain = Chain::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        (SIZE, SIZE),
        params(),
    )
    .expect("pipelines build");
    chain.attach_rings(&device, true, false);
    let mut encoder = device.create_command_encoder(&Default::default());
    // A new texture reads as zero: what the particle pass's clear leaves.
    chain.draw_rings(
        (&device, &queue),
        &mut encoder,
        &view,
        (0.0, 0.0, SIZE as f32, SIZE as f32),
        &Rings {
            rings: rings.iter().map(|ripple| ripple.ring()).collect(),
            projection: projection(),
            depth: depth.create_view(&Default::default()),
        },
    );
    let row = (SIZE * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("the readback maps"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU");
    let data = readback.slice(..).get_mapped_range().expect("mapped");
    let start = (AT.1 * row + AT.0 * 4) as usize;
    let read = |at: usize| half(u16::from_le_bytes([data[at], data[at + 1]]));
    Some([read(start), read(start + 2)])
}

/// The program's arithmetic at [`AT`], in its own view space: `x` right, `y` up, `z` the depth.
fn law(ring: &Ripple) -> [f32; 2] {
    let ndc = |at: u32| (at as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
    // A field of view of a right angle: the view's half width is the distance.
    let at = Vec3::new(ndc(AT.0) * AHEAD, -ndc(AT.1) * AHEAD, AHEAD);
    let out = (at.x * at.x + at.y * at.y).sqrt();
    // The radial coordinate runs a third a band.
    let radial = (1.0 + (out - 3.0) / 2.0) / 3.0;
    let behind = ring.phase - radial;
    let slope = ring.alpha
        * ring.strength
        * (ring.damping * behind).exp()
        * (ring.wave * (ring.wave * behind).cos() + ring.damping * (ring.wave * behind).sin());
    let normal = at.cross(Vec3::new(at.x, at.y, 0.0)).normalize();
    let ray = (at - normal.cross(at) * slope).normalize();
    let bent = at + ray * (SCENE - (AHEAD + ring.depth_bias));
    let screen = |p: Vec3| [0.5 * p.x / p.z, -0.5 * p.y / p.z];
    let (a, b) = (screen(at), screen(bent));
    [b[0] - a[0], b[1] - a[1]]
}

#[test]
fn a_ring_writes_the_programs_offset() {
    let Some(got) = offsets(&[ring()], SCENE) else {
        return;
    };
    let want = law(&ring());
    assert!(want[0].abs() > 0.02, "the case bends nothing: {want:?}");
    for (got, want) in got.iter().zip(want) {
        assert!(
            (got - want).abs() < 2e-3,
            "wrote {got}, the law says {want}"
        );
    }
}

#[test]
fn two_rings_add_their_offsets() {
    let Some(got) = offsets(&[ring(), ring()], SCENE) else {
        return;
    };
    let want = law(&ring());
    assert!((got[0] - 2.0 * want[0]).abs() < 4e-3, "{got:?} {want:?}");
}

/// The wave has not reached the middle band yet, and a surface nearer than the ring by more than
/// its bias is left alone.
#[test]
fn a_ring_leaves_what_its_wave_and_its_depth_gate_say_to() {
    let early = Ripple {
        phase: 0.2,
        ..ring()
    };
    if let Some(got) = offsets(&[early], SCENE) {
        assert_eq!(got, [0.0; 2]);
    }
    if let Some(got) = offsets(&[ring()], AHEAD - 2.0) {
        assert_eq!(got, [0.0; 2]);
    }
    // Half a unit nearer than the ring is inside its bias of one.
    if let Some(got) = offsets(&[ring()], AHEAD - 0.5) {
        assert_ne!(got, [0.0; 2]);
    }
}

#[test]
fn a_strong_ring_saturates() {
    let strong = Ripple {
        strength: 300.0,
        ..ring()
    };
    if let Some(got) = offsets(&[strong], 3000.0_f32.min(FAR - 1.0)) {
        assert!(got.iter().all(|v| v.abs() <= 1.0), "{got:?}");
    }
}
