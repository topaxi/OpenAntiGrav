//! What the overlay draws on a craft stays on it inside the safe area and under a bent HUD
//! (`oag_hud::safe_area::anchor_to_craft`).

use oag_hud::{Label, PlayerTag, Readout, VertAlign};
use oag_ui::frontend::{Align, Draw};

const CRAFT: [f32; 2] = [1780.0, 90.0];

/// Where the tag's text is drawn, from `build_frame`: HD's art on its own grid, at HD's default
/// safe area of 90.
fn tag_at(overlay: &mut super::Overlay) -> [f32; 2] {
    let readout = Readout {
        player_tags: vec![PlayerTag {
            screen: CRAFT,
            alpha: 1.0,
            name: "A".into(),
            scale: 1.0,
        }],
        ..Readout::default()
    };
    let (frame, _) = overlay.build_frame(&readout, None, (0.0, 0.0, 1920.0, 1080.0));
    frame
        .hud_text
        .iter()
        .chain(&frame.default_text)
        .chain(&frame.small_text)
        .chain(&frame.skin_text)
        .filter_map(|draw| match draw {
            Draw::Text { x, y, text, .. } if text == "A" => Some([*x, *y]),
            _ => None,
        })
        // The last of its draws: a shadow, where the art has one, comes first.
        .next_back()
        .expect("the tag is drawn")
}

#[test]
fn a_name_tag_stays_on_its_craft_at_the_default_safe_area_and_on_a_bent_hud() {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        println!("skipping: no GPU adapter");
        return;
    };
    let Ok((device, queue)) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
    else {
        println!("skipping: no device");
        return;
    };
    let mut assets = super::retarget_tests::assets();
    assets.art = oag_hd::hud::ART;
    assets.space = oag_display::space::Space::HD;
    assets.tag_label = Some(Label {
        name: "PlrTag0".into(),
        x: 0.0,
        y: 0.0,
        font: oag_hud::Font::Hud,
        scale: 1.0,
        stretch: 1.0,
        color: [1.0; 4],
        border: None,
        align: Align::Centre,
        vertalign: VertAlign::Bottom,
        idstring: None,
        string: None,
    });
    let mut overlay = super::Overlay::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8Unorm,
        &assets,
        oag_display::display::HudScale::Linear,
    )
    .expect("the overlay")
    .expect("a layout");
    assert_eq!(overlay.safe_area_scale, 0.9, "HD's default");
    let [x, top] = tag_at(&mut overlay);
    assert!((x - CRAFT[0]).abs() < 0.01, "flat: x {x}");
    // The text stands a line above its anchor, which the frame scales with the rest.
    let line = CRAFT[1] - top;

    overlay.set_dynamic_hud(oag_display::display::DynamicHud::Concave, false);
    let [x, top] = tag_at(&mut overlay);
    let size = overlay.space.size;
    let anchor = top + line;
    let bent = anchor + oag_hud::concave::dy(x, anchor, size, overlay.warp_amplitude());
    assert!(
        (x - CRAFT[0]).abs() < 0.01 && (bent - CRAFT[1]).abs() < 0.01,
        "bent: {x}, {bent}"
    );
}
