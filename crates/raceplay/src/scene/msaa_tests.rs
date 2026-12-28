//! The multisampled colour pass on a tile GPU: what a split's later views load
//! must be stored, and no pass stores what it resolves.

use super::frame::{depth_texture, msaa_color_texture};
use super::motion::{Attachments, msaa_ops, velocity_texture};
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

    attachments.keep_msaa(&device);
    let kept = attachments.msaa_for(true).expect("multisampled");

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
                store: wgpu::StoreOp::Store,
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

/// A pass that both stores and resolves draws a black scene on a Mali-G78
/// (`docs/rendering/msaa-store.md`), whichever texture it draws into.
#[test]
fn a_multisampled_pass_resolves_or_stores_never_both() {
    for resolves in [false, true] {
        let (resolve, store) = msaa_ops(resolves, ());
        assert_eq!(resolve.is_some(), resolves);
        assert_eq!(store == wgpu::StoreOp::Store, !resolves);
    }
}
