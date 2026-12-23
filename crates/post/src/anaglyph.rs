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
        if stale(self.right.as_ref(), left, left.usage()) {
            self.right = Some(twin(device, left, left.usage(), "right eye"));
        }
        &self.right.as_ref().expect("made above").1
    }

    /// The right eye's target and its view as [`Self::right_eye`] last made them.
    #[must_use]
    pub fn right(&self) -> Option<&Eye> {
        self.right.as_ref()
    }

    /// Replaces `left`'s picture with the anaglyph of it and `right`, over the whole of `size`.
    /// With the eyes `swapped`, `right` is taken for the left eye and `left` for the right. Both
    /// eyes are the same size, their pictures at the same place; `left` is copied first, so it
    /// needs `COPY_SRC`.
    pub fn lay(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        right: &wgpu::TextureView,
        left: (&wgpu::Texture, &wgpu::TextureView),
        size: (u32, u32),
        swapped: bool,
    ) {
        let (left, target) = left;
        let usage = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING;
        if stale(self.left.as_ref(), left, usage) {
            self.left = Some(twin(device, left, usage, "left eye"));
        }
        let (copy, copied) = self.left.as_ref().expect("made above");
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
            target,
            (0.0, 0.0),
            size,
        );
    }
}

/// Whether `held` is not a twin of `left` with `usage`.
fn stale(held: Option<&Eye>, left: &wgpu::Texture, usage: wgpu::TextureUsages) -> bool {
    held.is_none_or(|(texture, _)| {
        (
            texture.size(),
            texture.format(),
            texture.usage(),
            texture.sample_count(),
        ) != (left.size(), left.format(), usage, left.sample_count())
    })
}

/// A texture of `left`'s size and format with `usage`, and its view.
fn twin(
    device: &wgpu::Device,
    left: &wgpu::Texture,
    usage: wgpu::TextureUsages,
    label: &'static str,
) -> Eye {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: left.size(),
        mip_level_count: left.mip_level_count(),
        sample_count: left.sample_count(),
        dimension: left.dimension(),
        format: left.format(),
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    (texture, view)
}
