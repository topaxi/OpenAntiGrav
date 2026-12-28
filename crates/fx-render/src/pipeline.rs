//! The one place an effect's pipeline is made: [`desc`] states it as plain data and
//! [`lower`] turns that into the GPU's object.

pub mod desc;
#[cfg(test)]
mod tests;

use desc::{
    Attribute, AttributeFormat, Binding, BindingKind, ColourFormat, Compare, Cull, Description,
    Stages, Topology, Velocity, Writes,
};
use oag_mesh_render::mesh_render;

/// What every pipeline of one effect is lowered against.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PassShape<'a> {
    pub device: &'a wgpu::Device,
    /// What [`ColourFormat::Scene`] stands for.
    pub format: wgpu::TextureFormat,
    pub sample_count: u32,
    pub velocity: mesh_render::Velocity,
}

impl<'a> PassShape<'a> {
    /// A pass with one attachment at one sample: the passes outside the race pass.
    pub(crate) fn single(device: &'a wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            device,
            format,
            sample_count: 1,
            velocity: mesh_render::Velocity::None,
        }
    }
}

/// The module of one of this crate's compiled shaders.
pub(crate) fn shader(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// The bind group layout of one group.
pub(crate) fn bind_group_layout(
    device: &wgpu::Device,
    label: &str,
    bindings: &[Binding],
) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = bindings.iter().map(entry).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

/// A group over `layout` whose `resources` are bound from 0 up.
pub fn bind_group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

/// The pipeline layout over `groups`, in group order.
pub(crate) fn pipeline_layout(
    device: &wgpu::Device,
    label: &str,
    groups: &[&wgpu::BindGroupLayout],
) -> wgpu::PipelineLayout {
    let groups: Vec<_> = groups.iter().map(|&group| Some(group)).collect();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}

/// Lowers `desc` into a pipeline over `layout` and `shader`.
pub(crate) fn lower(
    target: PassShape<'_>,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    desc: &Description<'_>,
) -> wgpu::RenderPipeline {
    let attributes: Vec<Vec<wgpu::VertexAttribute>> = desc
        .buffers
        .iter()
        .map(|buffer| buffer.attributes.iter().map(attribute).collect())
        .collect();
    let buffers: Vec<_> = desc
        .buffers
        .iter()
        .zip(&attributes)
        .map(|(buffer, attributes)| {
            Some(wgpu::VertexBufferLayout {
                array_stride: buffer.stride,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            })
        })
        .collect();
    let mut targets = vec![Some(wgpu::ColorTargetState {
        format: match desc.colour.format {
            ColourFormat::Scene => target.format,
            ColourFormat::Distortion => oag_gpu::formats::DISTORTION_FORMAT,
            ColourFormat::R32Float => wgpu::TextureFormat::R32Float,
        },
        blend: desc.colour.blend.map(mesh_render::lower_blend_state),
        write_mask: match desc.colour.writes {
            Writes::Rgb => wgpu::ColorWrites::COLOR,
            Writes::Rgba => wgpu::ColorWrites::ALL,
        },
    })];
    let mut fragment = desc.fragment;
    match desc.velocity {
        Velocity::Absent => {}
        Velocity::Masked => targets.extend(target.velocity.target(true)),
        Velocity::Coverage { entry } => {
            let (chosen, second) = target.velocity.blended(desc.fragment, entry, true);
            fragment = chosen;
            targets.extend(second);
        }
    }
    target
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(desc.label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(desc.vertex),
                buffers: &buffers,
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(fragment),
                targets: &targets,
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: desc.constants,
                    ..Default::default()
                },
            }),
            primitive: wgpu::PrimitiveState {
                topology: match desc.topology {
                    Topology::TriangleList => wgpu::PrimitiveTopology::TriangleList,
                    Topology::TriangleStrip => wgpu::PrimitiveTopology::TriangleStrip,
                },
                cull_mode: match desc.cull {
                    Cull::None => None,
                    Cull::Front => Some(wgpu::Face::Front),
                    Cull::Back => Some(wgpu::Face::Back),
                },
                ..Default::default()
            },
            depth_stencil: desc.depth.map(|depth| wgpu::DepthStencilState {
                format: mesh_render::DEPTH_FORMAT,
                depth_write_enabled: Some(depth.write),
                depth_compare: Some(match depth.test {
                    Compare::Less => wgpu::CompareFunction::Less,
                    Compare::LessEqual => wgpu::CompareFunction::LessEqual,
                    Compare::Always => wgpu::CompareFunction::Always,
                }),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: depth.bias.constant,
                    slope_scale: depth.bias.slope,
                    clamp: depth.bias.clamp,
                },
            }),
            multisample: wgpu::MultisampleState {
                count: if desc.multisampled {
                    target.sample_count
                } else {
                    1
                },
                ..Default::default()
            },
            multiview_mask: None,
            cache: oag_gpu::driver_cache::handle(target.device).as_ref(),
        })
}

fn attribute(attribute: &Attribute) -> wgpu::VertexAttribute {
    wgpu::VertexAttribute {
        format: match attribute.format {
            AttributeFormat::Float32 => wgpu::VertexFormat::Float32,
            AttributeFormat::Float32x2 => wgpu::VertexFormat::Float32x2,
            AttributeFormat::Float32x3 => wgpu::VertexFormat::Float32x3,
            AttributeFormat::Float32x4 => wgpu::VertexFormat::Float32x4,
            AttributeFormat::Uint32x2 => wgpu::VertexFormat::Uint32x2,
        },
        offset: attribute.offset,
        shader_location: attribute.location,
    }
}

fn entry(binding: &Binding) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: binding.slot,
        visibility: match binding.stages {
            Stages::Vertex => wgpu::ShaderStages::VERTEX,
            Stages::Fragment => wgpu::ShaderStages::FRAGMENT,
            Stages::VertexFragment => wgpu::ShaderStages::VERTEX_FRAGMENT,
        },
        ty: match binding.kind {
            BindingKind::Uniform { min_size } => wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: min_size.and_then(std::num::NonZeroU64::new),
            },
            BindingKind::Texture {
                filterable,
                multisampled,
            } => wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled,
            },
            BindingKind::Sampler => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        },
        count: None,
    }
}
