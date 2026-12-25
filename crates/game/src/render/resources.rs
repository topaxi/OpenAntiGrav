//! The GPU resources behind [`super::Renderer`]: its bind group, the
//! layout entries it is declared with, and the texture uploads - split out
//! of `render.rs` under the 1,000-line rule in `scripts/check-file-size.py`,
//! a move with no behaviour change. A child module rather than a sibling
//! because [`ui_bind_group`] is rebuilt by `Renderer::set_sprites`
//! as well as at construction.

/// The UI pipeline's one bind group: uniforms, the glyph atlas, the sprite
/// sheet, the face atlas and the buttons atlas. Built at construction and
/// again by `Renderer::set_sprites`/`Renderer::set_face_atlas`/
/// `Renderer::set_buttons_atlas`, which is why it is a function.
#[expect(
    clippy::too_many_arguments,
    reason = "one bind group's worth of resources, not independent concerns"
)]
pub(super) fn ui_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buffer: &wgpu::Buffer,
    atlas_view: &wgpu::TextureView,
    atlas_sampler: &wgpu::Sampler,
    sprite_view: &wgpu::TextureView,
    sprite_sampler: &wgpu::Sampler,
    face_view: &wgpu::TextureView,
    face_sampler: &wgpu::Sampler,
    // `buttons_view` alone, not a `buttons_sampler` too: the descriptor is
    // identical to `face_sampler`'s own (linear, see `render::face::face_sampler`),
    // so the same `wgpu::Sampler` resource is bound twice rather than a second,
    // indistinguishable one created for it.
    buttons_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ui"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(atlas_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(atlas_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(sprite_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(sprite_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(face_view),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::Sampler(face_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::TextureView(buttons_view),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::Sampler(face_sampler),
            },
        ],
    })
}

pub(super) fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(super) fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// The binding type a sampler of the chosen filter mode needs.
pub(super) fn sampler_kind(filtering: bool) -> wgpu::SamplerBindingType {
    if filtering {
        wgpu::SamplerBindingType::Filtering
    } else {
        wgpu::SamplerBindingType::NonFiltering
    }
}

pub(super) fn sampler_entry(
    binding: u32,
    kind: wgpu::SamplerBindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(kind),
        count: None,
    }
}

/// A single-channel texture, for a movie's Y, U and V planes.
///
/// Kept separate from [`blank_rg8`] rather than folded into it: the glyph atlas
/// needs two channels and a movie plane needs one, and a plane created with two
/// makes `upload_frame`'s `bytes_per_row` half a row - which wgpu rejects as
/// "number of bytes per row is less than the number of bytes in a complete row",
/// an error that names the symptom and not the cause.
pub(super) fn blank_r8(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// A two-channel texture for the glyph atlas: body/outline mask and coverage.
pub(super) fn blank_rg8(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The sprite sheet as a texture this device can hold, reduced by a whole factor where either
/// side passes its `max_texture_dimension_2d`. The quads and uniforms keep the sheet's own
/// size, which the shader only uses as a fraction, so nothing placed on it moves.
pub(super) fn upload_sheet(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    sheet: &oag_hud::sprite::Sheet,
) -> wgpu::Texture {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let limit = device.limits().max_texture_dimension_2d;
    let factor = sheet.width.max(sheet.height).div_ceil(limit);
    if factor <= 1 {
        return upload_rgba(
            device,
            queue,
            "sprite sheet",
            format,
            sheet.width,
            sheet.height,
            &sheet.rgba,
        );
    }
    let (width, height) = (sheet.width.div_ceil(factor), sheet.height.div_ceil(factor));
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log::warn!(
            "sprite sheet: {}x{} is more than this device's {limit}-texel textures; \
             drawn at {width}x{height}",
            sheet.width,
            sheet.height
        );
    }
    let reduced = oag_texture::box_average::box_average(
        &sheet.rgba,
        sheet.width,
        sheet.height,
        width,
        height,
    );
    upload_rgba(
        device,
        queue,
        "sprite sheet",
        format,
        width,
        height,
        &reduced,
    )
}

pub(super) fn upload_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    bytes: &[u8],
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        texture.as_image_copy(),
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    texture
}

/// Uploads the glyph atlas's two planes as one two-channel texture.
///
/// `r` is the body/outline mask and `g` is coverage. Interleaved here rather than
/// kept as two textures because one sample is cheaper than two and the bind group
/// stays the size it was. See `oag_ui::font::Atlas`.
pub(super) fn upload_rg8(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    luma: &[u8],
    coverage: &[u8],
) -> wgpu::Texture {
    let texture = blank_rg8(device, label, width, height);
    let mut bytes = Vec::with_capacity(luma.len() * 2);
    for (&l, &c) in luma.iter().zip(coverage) {
        bytes.push(l);
        bytes.push(c);
    }
    queue.write_texture(
        texture.as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 2),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    texture
}
