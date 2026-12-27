//! A split screen on a tile GPU: its later views load what the earlier ones drew,
//! which a transient MSAA target cannot do.

use super::frame::{depth_texture, msaa_color_texture};
use super::motion::{Attachments, velocity_texture};
use crate::tests::scene_build::test_gpu;

const SIZE: (u32, u32) = (8, 8);
const SAMPLES: u32 = 4;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[test]
fn a_split_over_a_transient_msaa_target_draws_into_a_stored_one() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let msaa = msaa_color_texture(&device, FORMAT, SIZE, SAMPLES, true);
    let attachments = Attachments::new(
        &depth_texture(&device, SIZE, SAMPLES),
        &velocity_texture(&device, SIZE, SAMPLES),
        msaa.as_ref(),
    );

    let (_, single) = attachments.msaa_for(false).expect("multisampled");
    assert_eq!(single, wgpu::StoreOp::Discard);

    attachments.keep_msaa(&device);
    let (kept, store) = attachments.msaa_for(true).expect("multisampled");
    assert_eq!(store, wgpu::StoreOp::Store);

    // A later view's pass: wgpu refuses `Load` on a transient target.
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("later view"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: kept,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    queue.submit([encoder.finish()]);
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "{error:?}");
}

/// Storing the resolved samples draws a black scene on a Mali-G78
/// (`docs/rendering/msaa-store.md`), so a single view discards them whether or
/// not its target is transient.
#[test]
fn a_single_view_discards_the_samples_of_an_ordinary_msaa_target() {
    let Some((device, _queue)) = test_gpu() else {
        return;
    };
    let msaa = msaa_color_texture(&device, FORMAT, SIZE, SAMPLES, false);
    let attachments = Attachments::new(
        &depth_texture(&device, SIZE, SAMPLES),
        &velocity_texture(&device, SIZE, SAMPLES),
        msaa.as_ref(),
    );

    let (_, store) = attachments.msaa_for(false).expect("multisampled");
    assert_eq!(store, wgpu::StoreOp::Discard);
}
