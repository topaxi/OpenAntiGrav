//! [`FlareTexture`] on the device.

use oag_fx::exhaust::FlareTexture;

/// Trilinear and clamped to the edge on every axis: what a flare or a sprite sheet is read
/// through, so its soft edge never bleeds the opposite one in.
pub(crate) fn clamped_sampler(device: &wgpu::Device, label: &str) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

/// Uploads this image, and a second beside it, as one bind group.
///
/// **Two textures because Wipeout HD's ribbon needs two**, and its material
/// says which is which by name: `hd_enginetrail_red_alphaisnoise.gtf` in
/// slot 0, whose alpha the program uses to displace the sample, and
/// `hd_enginetrail_blue_alphaistrail.gtf` in slot 2, whose alpha *is* the
/// ribbon's coverage. See
/// `docs/ghidra/functions/ps3-hdfury-eu/engine-flare.md`, "the ribbon's own
/// program".
///
/// `shape` is `None` for every title that names one texture, and then slot
/// 2 is bound to this same image so the layout stays satisfied - the shader
/// never reads it there, because `trail_shape` is only switched on where a
/// second was supplied.
pub(crate) fn bind(
    flare: &FlareTexture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    label: &str,
    wrap_v: bool,
    shape: Option<&FlareTexture>,
) -> wgpu::BindGroup {
    let texture = upload(flare, device, queue, label);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    // The ribbon's state list sets `sceGuTexWrap(GU_REPEAT, GU_REPEAT)`, and
    // it needs both: `u` tiles `LAYER_TEX_SCALE_U` times along the trail
    // plus a scroll offset, and `v` runs once around the diamond tube plus
    // its own scroll, so either coordinate routinely leaves `[0, 1]`. The
    // flare quad samples exactly 0..1 and keeps `v` clamped so its soft
    // edge cannot bleed the opposite row in under bilinear filtering.
    let v_mode = if wrap_v {
        wgpu::AddressMode::Repeat
    } else {
        wgpu::AddressMode::ClampToEdge
    };
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: v_mode,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        // Between levels where a chain is bound; one level has nothing to blend.
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    let shape_texture = shape.map(|shape| upload(shape, device, queue, label));
    let shape_view = shape_texture
        .as_ref()
        .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(shape_view.as_ref().unwrap_or(&view)),
            },
        ],
    })
}

/// This image as a texture on the device, with its pixels written: the base alone,
/// or the file's whole chain under a title bias ([`FlareTexture::lod_bias`]).
pub fn upload(
    flare: &FlareTexture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> wgpu::Texture {
    let size = (flare.width, flare.height);
    if flare.lod_bias == 0.0 {
        return oag_gpu::texture::upload_rgba8(device, queue, label, size, &flare.rgba);
    }
    oag_gpu::texture::upload_rgba8_chain(device, queue, label, size, &flare.rgba, &flare.mips)
}
