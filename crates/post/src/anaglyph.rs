//! Stereo 3D's anaglyph output: the left eye keeps its red, the right eye's green and blue are
//! drawn over it (ADR-0129 decision 4, "Anaglyph": ours, chosen; HD 02.00's developer anaglyph
//! mix is unread). No target of its own: the left eye's picture becomes the anaglyph.

/// The pass, built once for the format both eyes are drawn in.
#[derive(Debug)]
pub struct Anaglyph {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl Anaglyph {
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("anaglyph"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(concat!(env!("OUT_DIR"), "/anaglyph.wgsl")).into(),
            ),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("anaglyph"),
            entries: &[crate::pass::texture_entry(
                0,
                wgpu::ShaderStages::FRAGMENT,
                false,
                false,
            )],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("anaglyph"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let mut target = crate::pass::replacing(format);
        target.write_mask = wgpu::ColorWrites::GREEN | wgpu::ColorWrites::BLUE;
        let pipeline = crate::pass::fullscreen_pipeline(
            device,
            &shader,
            &pipeline_layout,
            "anaglyph",
            "fs_main",
            target,
        );
        Self { pipeline, layout }
    }

    /// Lays `right`'s green and blue over `left`, over the whole of `size`; `left`'s red stays.
    /// Both eyes are the same size, their pictures at the same place.
    pub fn lay(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        right: &wgpu::TextureView,
        left: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let group = crate::pass::group(
            device,
            "anaglyph",
            &self.layout,
            &[wgpu::BindingResource::TextureView(right)],
        );
        crate::pass::draw(
            encoder,
            "anaglyph",
            &self.pipeline,
            &[&group],
            left,
            (0.0, 0.0),
            size,
        );
    }
}
