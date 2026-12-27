//! The scene pass's own attachments: the depth buffer and, under MSAA, the
//! multisampled colour target it resolves from.
//!
//! Split out of `frame.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. The seam is
//! the one `frame/craft.rs` already used: these two are the only things in
//! that file that build a resource rather than encoding a frame.

use crate::gpu_texture::texture_2d;
use crate::mesh_render;

pub(crate) fn depth_texture(
    device: &wgpu::Device,
    size: (u32, u32),
    sample_count: u32,
) -> wgpu::Texture {
    texture_2d(
        device,
        "race depth",
        (size.0.max(1), size.1.max(1)),
        sample_count,
        mesh_render::DEPTH_FORMAT,
        // `TEXTURE_BINDING` because the motion blur pass reads the depth the
        // scene just wrote to reproject each pixel against the previous
        // camera - see `oag_post::motion_blur`. Declared even at MSAA
        // sample counts, where that pass does not run: the flag costs
        // nothing, and a conditional usage would be one more thing the two
        // call sites could disagree about.
        wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | crate::scene::motion::readable_in_tests(),
    )
}

/// The multisampled colour attachment MSAA draws into, resolved into the
/// caller's own target at the end of [`Scene::render`]'s one pass.
///
/// `None` at `sample_count` 1: a single-sample scene draws straight into the
/// caller's view and there is nothing here to resolve.
///
/// `transient` asks for memory the GPU may never back, and forbids every
/// `LoadOp::Load` and `StoreOp::Store` on the texture, so a split screen draws
/// into a second one (`Attachments::keep_msaa`).
pub(crate) fn msaa_color_texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    sample_count: u32,
    transient: bool,
) -> Option<wgpu::Texture> {
    let usage = if transient {
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT
    } else {
        wgpu::TextureUsages::RENDER_ATTACHMENT
    };
    (sample_count > 1).then(|| {
        texture_2d(
            device,
            "race msaa colour",
            (size.0.max(1), size.1.max(1)),
            sample_count,
            format,
            usage,
        )
    })
}

/// Whether a transient attachment saves memory on this device (tile GPUs).
/// The browser answers `None`, and an unknown usage bit is refused there.
pub(crate) fn transient_saves_memory(device: &wgpu::Device) -> bool {
    device.adapter_info().transient_saves_memory == Some(true)
}
