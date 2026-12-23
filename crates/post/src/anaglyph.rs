//! Stereo 3D's anaglyph output: both eyes mixed into red and cyan by Dubois' least-squares
//! matrix (ADR-0129 decision 4, "Anaglyph": ours, chosen; HD 02.00's developer anaglyph mix is
//! unread; `docs/rendering/stereo.md`, "Outputs"). The left eye's picture becomes the anaglyph;
//! the right eye is drawn into a target the pass keeps, its twin.

/// The pass, built once for the format both eyes are drawn in.
#[derive(Debug)]
pub struct Anaglyph {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    right: Option<Eye>,
    /// The left eye's picture as it was before the anaglyph went over it, which the pass reads.
    left: Option<Eye>,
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
            entries: &[0, 1].map(|binding| {
                crate::pass::texture_entry(binding, wgpu::ShaderStages::FRAGMENT, false, false)
            }),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("anaglyph"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = crate::pass::fullscreen_pipeline(
            device,
            &shader,
            &pipeline_layout,
            "anaglyph",
            "fs_main",
            crate::pass::replacing(format),
        );
        Self {
            pipeline,
            layout,
            right: None,
            left: None,
        }
    }

    /// The right eye's target, `left`'s twin (its size, format and use), made again when
    /// `left` changes.
    pub fn right_eye(&mut self, device: &wgpu::Device, left: &wgpu::Texture) -> &wgpu::TextureView {
        &twin_of(&mut self.right, device, left, "right eye").1
    }

    /// The right eye's target and its view as [`Self::right_eye`] last made them.
    #[must_use]
    pub fn right(&self) -> Option<&Eye> {
        self.right.as_ref()
    }

    /// Replaces `left`'s picture with the anaglyph of it and `right`, over the whole of `size`.
    /// With the eyes `swapped`, `right` is taken for the left eye and `left` for the right. Both
    /// eyes are the same size, their pictures at the same place; `left` is copied first, so it
    /// needs `COPY_SRC`, `COPY_DST` and `TEXTURE_BINDING`.
    pub fn lay(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        right: &wgpu::TextureView,
        left: &wgpu::Texture,
        size: (u32, u32),
        swapped: bool,
    ) {
        let (copy, copied) = twin_of(&mut self.left, device, left, "left eye");
        encoder.copy_texture_to_texture(left.as_image_copy(), copy.as_image_copy(), left.size());
        let mut eyes = [copied, right];
        if swapped {
            eyes.reverse();
        }
        let group = crate::pass::group(
            device,
            "anaglyph",
            &self.layout,
            &eyes.map(wgpu::BindingResource::TextureView),
        );
        crate::pass::draw(
            encoder,
            "anaglyph",
            &self.pipeline,
            &[&group],
            &left.create_view(&Default::default()),
            (0.0, 0.0),
            size,
        );
    }
}

/// The twin of `left` (its size, format and use) that `held` keeps, made again when `left` changes.
fn twin_of<'a>(
    held: &'a mut Option<Eye>,
    device: &wgpu::Device,
    left: &wgpu::Texture,
    label: &'static str,
) -> &'a Eye {
    held.take_if(|(texture, _)| {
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
    held.get_or_insert_with(|| {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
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
        (texture, view)
    })
}
