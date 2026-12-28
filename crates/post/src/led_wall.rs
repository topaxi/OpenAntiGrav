//! A picture as a wall of lamps in the scenery shows it: the lamps' grid laid over it, and a
//! mip chain under the result, without which the grid shimmers from any distance.
//!
//! The texture holds sRGB-encoded bytes, as an advert card's does, so a mesh samples it in
//! place of its own albedo.

/// Levels of the wall's texture: down to where a lamp is an eighth of a texel.
const LEVELS: u32 = 4;

/// How a camera's picture is read for the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Camera {
    /// Reading the picture gives linear light: its view is in an sRGB format.
    pub decodes: bool,
    /// The wall's mesh runs `v` upwards.
    pub v_up: bool,
}

/// The wall's own texture and the passes that fill it.
#[derive(Debug)]
pub struct LedWall {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    advert: wgpu::RenderPipeline,
    camera: wgpu::RenderPipeline,
    halve: wgpu::RenderPipeline,
    levels: Vec<wgpu::TextureView>,
    /// `halvings[n]` reads level `n`.
    halvings: Vec<wgpu::BindGroup>,
    view: wgpu::TextureView,
    size: (u32, u32),
}

impl LedWall {
    /// The bytes a mesh samples as they are.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    /// A dark wall of `size` pixels.
    #[must_use]
    pub fn new(device: &wgpu::Device, size: (u32, u32), camera: Camera) -> Self {
        let shader = crate::pass::shader(
            device,
            "led wall",
            include_str!(concat!(env!("OUT_DIR"), "/led_wall.wgsl")),
        );
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("led wall"),
            entries: &crate::pass::source_entries(fragment)[..2],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("led wall"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |vertex: &str, entry: &str| {
            crate::pass::mesh_pipeline(
                device,
                &shader,
                &pipeline_layout,
                "led wall",
                vertex,
                entry,
                crate::pass::replacing(Self::FORMAT),
            )
        };
        let sampler = crate::pass::linear_sampler(device, "led wall");
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("led wall"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let levels: Vec<_> = (0..LEVELS)
            .map(|level| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let read = |source: &wgpu::TextureView| read_group(device, &layout, source, &sampler);
        Self {
            advert: pipeline("vs_main", "fs_wall"),
            camera: pipeline(
                if camera.v_up { "vs_flipped" } else { "vs_main" },
                if camera.decodes {
                    "fs_wall_linear"
                } else {
                    "fs_wall"
                },
            ),
            halve: pipeline("vs_main", "fs_halve"),
            halvings: levels[..levels.len() - 1].iter().map(read).collect(),
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            levels,
            layout,
            sampler,
            size,
        }
    }

    /// The whole wall, every level: what a material samples.
    #[must_use]
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Puts the mesh's own picture on the wall, in a submission of its own: encoded bytes, the way up the mesh reads them.
    pub fn show_advert(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        advert: &wgpu::TextureView,
    ) {
        self.fill(device, queue, advert, &self.advert);
    }

    /// Puts the camera's picture on the wall, stretched over it, in a submission of its own.
    pub fn show_camera(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        picture: &wgpu::TextureView,
    ) {
        self.fill(device, queue, picture, &self.camera);
    }

    fn fill(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &wgpu::TextureView,
        wall: &wgpu::RenderPipeline,
    ) {
        let group = read_group(device, &self.layout, source, &self.sampler);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("led wall"),
        });
        let steps = std::iter::once((wall, &group))
            .chain(self.halvings.iter().map(|group| (&self.halve, group)));
        for (level, (target, (pipeline, group))) in self.levels.iter().zip(steps).enumerate() {
            crate::pass::draw(
                &mut encoder,
                "led wall",
                pipeline,
                &[group],
                target,
                (0.0, 0.0),
                ((self.size.0 >> level).max(1), (self.size.1 >> level).max(1)),
            );
        }
        queue.submit(Some(encoder.finish()));
    }
}

fn read_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    source: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    crate::pass::group(
        device,
        "led wall",
        layout,
        &[
            wgpu::BindingResource::TextureView(source),
            wgpu::BindingResource::Sampler(sampler),
        ],
    )
}

#[cfg(test)]
mod tests;
