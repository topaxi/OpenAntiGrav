//! The full-screen passes the Omega and WO chains are built from: a render pipeline over
//! the bufferless triangle (or a bufferless mesh a vertex entry generates), a pass that
//! loads what is there and draws it into a rectangle, a pass that only clears, and the
//! colour target a pass writes, and the layouts and groups they read through.

/// A render pipeline that draws the full-screen triangle (`vs_main`) and shades it with
/// `entry` into `target`.
pub(crate) fn fullscreen_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    label: &str,
    entry: &str,
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    mesh_pipeline(device, shader, layout, label, "vs_main", entry, target)
}

/// A render pipeline whose vertices `vertex` generates from the vertex index alone, shaded
/// with `entry` into `target`.
pub(crate) fn mesh_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    label: &str,
    vertex: &str,
    entry: &str,
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            targets: &[Some(target)],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: oag_gpu::driver_cache::handle(device).as_ref(),
    })
}

/// A colour target that replaces what it holds.
pub(crate) fn replacing(format: wgpu::TextureFormat) -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    }
}

/// One full-screen pass with no blending, loading what is there.
pub(crate) fn draw(
    encoder: &mut wgpu::CommandEncoder,
    label: &'static str,
    pipeline: &wgpu::RenderPipeline,
    groups: &[&wgpu::BindGroup],
    target: &wgpu::TextureView,
    origin: (f32, f32),
    rect: (u32, u32),
) {
    draw_with(
        encoder,
        label,
        pipeline,
        groups,
        target,
        wgpu::LoadOp::Load,
        origin,
        rect,
        3,
    );
}

/// [`draw`] for a [`mesh_pipeline`]'s `vertices` vertices.
#[expect(clippy::too_many_arguments, reason = "one pass's whole description")]
pub(crate) fn draw_mesh(
    encoder: &mut wgpu::CommandEncoder,
    label: &'static str,
    pipeline: &wgpu::RenderPipeline,
    groups: &[&wgpu::BindGroup],
    target: &wgpu::TextureView,
    origin: (f32, f32),
    rect: (u32, u32),
    vertices: u32,
) {
    draw_with(
        encoder,
        label,
        pipeline,
        groups,
        target,
        wgpu::LoadOp::Load,
        origin,
        rect,
        vertices,
    );
}

/// [`draw`], with the target's `load` op and the vertex count chosen by the caller.
#[expect(clippy::too_many_arguments, reason = "one pass's whole description")]
pub(crate) fn draw_with(
    encoder: &mut wgpu::CommandEncoder,
    label: &'static str,
    pipeline: &wgpu::RenderPipeline,
    groups: &[&wgpu::BindGroup],
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    origin: (f32, f32),
    rect: (u32, u32),
    vertices: u32,
) {
    let stamp = oag_gpu::timing::stamp(label);
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
        occlusion_query_set: None,
        multiview_mask: None,
    });
    oag_gpu::perfprobe::marks::mark(&mut pass, label);
    pass.set_pipeline(pipeline);
    pass.set_viewport(origin.0, origin.1, rect.0 as f32, rect.1 as f32, 0.0, 1.0);
    for (index, group) in groups.iter().enumerate() {
        pass.set_bind_group(index as u32, *group, &[]);
    }
    pass.draw(0..vertices, 0..1);
    oag_gpu::perfprobe::marks::close(&mut pass);
}

/// A pass that clears `target` to opaque black and draws nothing.
pub(crate) fn clear(
    encoder: &mut wgpu::CommandEncoder,
    label: &'static str,
    target: &wgpu::TextureView,
) {
    let stamp = oag_gpu::timing::stamp(label);
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
        occlusion_query_set: None,
        multiview_mask: None,
    });
    oag_gpu::perfprobe::marks::mark(&mut pass, label);
    oag_gpu::perfprobe::marks::close(&mut pass);
}

/// One colour texture and its view.
#[derive(Debug)]
pub(crate) struct Target {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "held so the view stays valid; the tests read it")
    )]
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
}

impl Target {
    pub(crate) fn new(
        device: &wgpu::Device,
        label: &str,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
    ) -> Self {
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
            // `COPY_DST` so a test can lay known pixels into the scene.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        Self { texture, view }
    }
}

/// An unfilterable-float texture at `binding` for a fragment program: what `textureLoad` wants,
/// and what a depth-format view may bind as.
pub(crate) fn load_entry(binding: u32, multisampled: bool) -> wgpu::BindGroupLayoutEntry {
    texture_entry(binding, wgpu::ShaderStages::FRAGMENT, false, multisampled)
}

/// A texture a pass reads: filterable unless it is `multisampled`.
pub(crate) fn texture_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    filterable: bool,
    multisampled: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        },
        count: None,
    }
}

/// The three bindings a chain's passes read a picture through: the texture at 0, its sampler at
/// 1 and the chain's constants at 2.
pub(crate) fn source_entries(visibility: wgpu::ShaderStages) -> [wgpu::BindGroupLayoutEntry; 3] {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    [
        texture_entry(0, visibility, true, false),
        entry(
            1,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ),
        entry(
            2,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        ),
    ]
}

/// A group over [`source_entries`]: `source`, `sampler` and `uniform`.
pub(crate) fn source_group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    source: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    uniform: &wgpu::Buffer,
) -> wgpu::BindGroup {
    group(
        device,
        label,
        layout,
        &[
            wgpu::BindingResource::TextureView(source),
            wgpu::BindingResource::Sampler(sampler),
            uniform.as_entire_binding(),
        ],
    )
}

/// A group whose `resources` are bound from 0 up.
pub(crate) fn group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries(resources),
    })
}

/// [`group`] for one made while frames are drawn, and so counted (`oag_gpu::perfprobe`).
pub(crate) fn counted_group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    oag_gpu::perfprobe::bind_group(
        device,
        &wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &entries(resources),
        },
    )
}

fn entries<'a>(resources: &[wgpu::BindingResource<'a>]) -> Vec<wgpu::BindGroupEntry<'a>> {
    (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding,
            resource: resource.clone(),
        })
        .collect()
}

/// A sampler clamped at the edges, filtering by `filter`.
pub(crate) fn sampler(
    device: &wgpu::Device,
    label: &str,
    filter: wgpu::FilterMode,
) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        mag_filter: filter,
        min_filter: filter,
        ..Default::default()
    })
}

/// A linear sampler clamped at the edges.
pub(crate) fn linear_sampler(device: &wgpu::Device, label: &str) -> wgpu::Sampler {
    sampler(device, label, wgpu::FilterMode::Linear)
}

/// A point sampler clamped at the edges.
pub(crate) fn nearest_sampler(device: &wgpu::Device, label: &str) -> wgpu::Sampler {
    sampler(device, label, wgpu::FilterMode::Nearest)
}

/// A uniform buffer of `T`, written with the queue.
pub(crate) fn uniform_buffer<T>(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: std::mem::size_of::<T>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A WGSL shader module from `source`, labelled `label`.
pub(crate) fn shader(
    device: &wgpu::Device,
    label: &str,
    source: &'static str,
) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// A texture a pass copies another into and samples.
pub(crate) fn copy_texture(
    device: &wgpu::Device,
    label: &str,
    size: wgpu::Extent3d,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
