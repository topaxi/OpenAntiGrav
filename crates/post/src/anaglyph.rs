//! Stereo 3D's anaglyph output: the left eye keeps its red, the right eye's green and blue are
//! drawn over it (ADR-0129 decision 4, "Anaglyph": ours, chosen; HD 02.00's developer anaglyph
//! mix is unread). The left eye's picture becomes the anaglyph; the right eye is drawn into a
//! target the pass keeps, its twin.

/// The pass, built once for the format both eyes are drawn in.
#[derive(Debug)]
pub struct Anaglyph {
    /// Lays green and blue (the eyes in order) and red (the eyes swapped).
    pipelines: [wgpu::RenderPipeline; 2],
    layout: wgpu::BindGroupLayout,
    right: Option<Eye>,
}

/// An eye's target and its view.
pub type Eye = (wgpu::Texture, wgpu::TextureView);

impl Anaglyph {
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = crate::pass::shader(
            device,
            "anaglyph",
            include_str!(concat!(env!("OUT_DIR"), "/anaglyph.wgsl")),
        );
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
        let pipelines = [
            wgpu::ColorWrites::GREEN | wgpu::ColorWrites::BLUE,
            wgpu::ColorWrites::RED,
        ]
        .map(|mask| {
            let mut target = crate::pass::replacing(format);
            target.write_mask = mask;
            crate::pass::fullscreen_pipeline(
                device,
                &shader,
                &pipeline_layout,
                "anaglyph",
                "fs_main",
                target,
            )
        });
        Self {
            pipelines,
            layout,
            right: None,
        }
    }

    /// The right eye's target, `left`'s twin (its size, format and use), made again when
    /// `left` changes.
    pub fn right_eye(&mut self, device: &wgpu::Device, left: &wgpu::Texture) -> &wgpu::TextureView {
        let stale = self.right.as_ref().is_none_or(|(texture, _)| {
            (
                texture.size(),
                texture.format(),
                texture.usage(),
                texture.sample_count(),
            ) != (
                left.size(),
                left.format(),
                left.usage(),
                left.sample_count(),
            )
        });
        if stale {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("right eye"),
                size: left.size(),
                mip_level_count: left.mip_level_count(),
                sample_count: left.sample_count(),
                dimension: left.dimension(),
                format: left.format(),
                usage: left.usage(),
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            self.right = Some((texture, view));
        }
        &self.right.as_ref().expect("made above").1
    }

    /// The right eye's target and its view as [`Self::right_eye`] last made them.
    #[must_use]
    pub fn right(&self) -> Option<&Eye> {
        self.right.as_ref()
    }

    /// Lays `right`'s green and blue over `left`, over the whole of `size`; `left`'s red stays.
    /// With the eyes `swapped`, `right`'s red is laid instead and `left` keeps its green and
    /// blue. Both eyes are the same size, their pictures at the same place.
    pub fn lay(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        right: &wgpu::TextureView,
        left: &wgpu::TextureView,
        size: (u32, u32),
        swapped: bool,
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
            &self.pipelines[usize::from(swapped)],
            &[&group],
            left,
            (0.0, 0.0),
            size,
        );
    }
}
