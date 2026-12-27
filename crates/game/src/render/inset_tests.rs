use oag_display::space::Space;
use oag_ui::frontend::Draw;

/// A renderer told to inset leaves the corner of a full-grid-sized widget uncovered, and one
/// that is not told covers it: the wiring `Renderer::render_with` applies, not only the maths.
///
/// **Skips with no adapter.**
#[test]
fn the_renderer_insets_its_widgets_once_told_to() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let Ok((device, queue)) = pollster::block_on(adapter.request_device(&Default::default()))
    else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let corner = |scale: f32| -> u8 {
        let mut renderer = crate::render::Renderer::new(
            &device,
            &queue,
            format,
            None,
            oag_ui::font::Atlas::build(),
            &oag_hud::sprite::Sheet::default(),
        )
        .expect("the ui pipeline");
        renderer.set_space(Space {
            size: (8.0, 8.0),
            display_aspect: 1.0,
        });
        renderer.set_inset(scale);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("inset test"),
            size: wgpu::Extent3d {
                width: 8,
                height: 8,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("inset readback"),
            size: u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * 8,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        // Not a full-grid fill (which is the page's clear and stays put): one a texel short.
        renderer.render(
            &device,
            &queue,
            &mut encoder,
            &view,
            &[Draw::Fill {
                rect: [0.0, 0.0, 7.0, 7.0],
                color: [1.0; 4],
            }],
            (0.0, 0.0, 8.0, 8.0),
            None,
        );
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),
                    rows_per_image: Some(8),
                },
            },
            wgpu::Extent3d {
                width: 8,
                height: 8,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU");
        let pixel = slice.get_mapped_range().expect("the readback")[0];
        readback.unmap();
        pixel
    };
    assert_eq!(corner(1.0), 255, "uninset, the widget covers the corner");
    assert_eq!(corner(0.5), 0, "inset, the corner is left black");
}
