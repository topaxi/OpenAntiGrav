//! A glyph atlas larger than the device's textures is drawn reduced, never a validation panic:
//! a texture pack's face and its button glyphs are read before any device exists.
//!
//! **Skips with no adapter.**

use super::*;

/// A real face 128 texels wide whose picture is `factor` times that, so the atlas is
/// `128 * factor` wide, with one glyph.
fn big_face(factor: u32) -> Atlas {
    let font = oag_texture::fnt::Font {
        kerning: Vec::new(),
        line_height: 12,
        unknown: 0,
        width: 128,
        height: 8,
        palette: vec![[0, 0, 0, 0], [200, 200, 200, 255]],
        indices: vec![0; 128 * 8],
        glyphs: vec![oag_texture::fnt::Glyph {
            codepoint: u16::from(b'A'),
            width: 4,
            height: 4,
            u0: 2,
            u1: 6,
            v0: 1,
            v1: 5,
            advance: 5,
            bearing: 0,
        }],
    };
    let (width, height) = (128 * factor, 8 * factor);
    let picture = oag_texture::replacer::Image {
        width,
        height,
        rgba: [255, 255, 255, 255].repeat((width * height) as usize),
    };
    Atlas::from_replaced_font(&font, &picture).expect("a whole multiple")
}

/// A device whose `max_texture_dimension_2d` is exactly `limit`, or `None` with no adapter.
fn small_device(limit: u32) -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits {
            max_texture_dimension_2d: limit,
            ..wgpu::Limits::default()
        },
        ..Default::default()
    }))
    .ok()
}

#[test]
fn an_atlas_over_the_devices_limit_is_drawn_reduced_in_all_three_slots() {
    let limit = 1024;
    let Some((device, queue)) = small_device(limit) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let big = big_face(16);
    assert!(big.width > limit, "the fixture is over the limit");
    let mut renderer = Renderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8Unorm,
        None,
        big.clone(),
        &oag_hud::sprite::Sheet::default(),
    )
    .expect("the ui pipeline");
    renderer.set_face_atlas(&device, &queue, Some(big.clone()), Some("Title"));
    renderer.set_buttons_atlas(&device, &queue, Some(big.clone()), "Buttons");
    for (slot, atlas) in [
        ("glyph atlas", Some(&renderer.atlas)),
        ("face atlas", renderer.face_atlas.as_ref()),
        ("buttons atlas", renderer.buttons_atlas.as_ref()),
    ] {
        let atlas = atlas.expect("loaded");
        assert!(
            atlas.width.max(atlas.height) <= limit,
            "{slot} is {}x{}",
            atlas.width,
            atlas.height
        );
        assert_eq!(
            oag_ui::font::measure(atlas, "A"),
            oag_ui::font::measure(&big, "A"),
            "{slot}: reducing a face moves no line"
        );
    }
}

#[test]
fn an_atlas_that_fits_is_uploaded_as_it_is() {
    let Some((device, _queue)) = small_device(1024) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let small = big_face(4);
    let kept = fit_to_device(&device, "test", small.clone());
    assert_eq!((kept.width, kept.height), (small.width, small.height));
}

#[test]
fn a_sheet_over_the_devices_limit_is_uploaded_reduced_and_drawn_at_its_own_size() {
    let limit = 1024;
    let Some((device, queue)) = small_device(limit) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut sheet = oag_hud::sprite::Sheet::default();
    (sheet.width, sheet.height) = (600, 2600);
    sheet.rgba = [255; 4].repeat(600 * 2600);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let (width, height, rgba) = resources::fitted_sheet(&sheet, limit);
    assert_eq!((width, height, rgba.len()), (200, 867, 200 * 867 * 4));
    // Both places that upload one: a texture past the limit is a validation error, which panics.
    let mut renderer =
        Renderer::new(&device, &queue, format, None, big_face(1), &sheet).expect("the ui pipeline");
    renderer.set_sprites(&device, &queue, &sheet);
    assert_eq!(
        renderer.sprites,
        (600, 2600),
        "the quads keep the sheet's own size"
    );
}
