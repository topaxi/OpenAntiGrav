//! The bracket marker a title with no `ReverseHUD` draws ([`super::reverse_view`]).

use super::*;
use oag_ui::frontend::Draw;

const LAYOUT: &str = r#"
<Screen>
<Mode3D>
<Model name="weapon_icon_grid"><Values Src="grid.vex" x="240" y="250" z="0"></Values></Model>
<Model name="missile_sight_1"><Values Src="sight.vex" x="0" y="0" z="0"></Values></Model>
<Model name="missile_sight_2"><Values Src="sight.vex" x="0" y="0" z="0"></Values></Model>
<Model name="missile_sight_3"><Values Src="sight.vex" x="0" y="0" z="0"></Values></Model>
<Model name="missile_sight_4"><Values Src="sight.vex" x="0" y="0" z="0"></Values></Model>
</Mode3D>
<Text name="PlrTag0"><Values x="0" y="0" Font="HUD" Scale="0.5"></Values></Text>
</Screen>
"#;

fn drawn(armed: bool) -> (Vec<[f32; 4]>, Vec<String>) {
    let art = |x| sprite::Placed {
        x,
        y: 0,
        width: 8,
        height: 8,
        quad_extent: None,
        quad_centre: None,
        blend: None,
        scale: [1.0, 1.0],
    };
    let layout = Layout::from_xml(LAYOUT);
    let sheet = sprite::Sheet::placed_at(&[("grid.vex#white", art(0)), ("sight.vex", art(8))]);
    let strings = oag_ui::language::StringTable::default();
    let label = layout.label("PlrTag0").expect("the tags' face").clone();
    let cx = Context {
        default_border: layout.default_border(),
        tag_label: Some(&label),
        layout: &layout,
        strings: &strings,
        sheet: &sheet,
        art: oag_pure::hud::ART,
        hud_line_height: 25.0,
        small_line_height: 10.0,
        default_line_height: 10.0,
        skin_line_height: 10.0,
        skin_atlas: None,
        template_digit: None,
    };
    let readout = Readout {
        looking_back: true,
        rear_markers: vec![reverse_view::RearMarker {
            slot: 1,
            screen: [240.0, 136.0],
            distance: 0.0,
            armed,
        }],
        ..Readout::default()
    };
    let frame = draw_list(&cx, &readout);
    let colors = frame
        .sprites
        .iter()
        .filter_map(|draw| match draw {
            Draw::BlendedSprite { color, .. } => Some(*color),
            _ => None,
        })
        .collect();
    let texts = [frame.hud_text, frame.default_text, frame.small_text]
        .concat()
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    (colors, texts)
}

#[test]
fn the_box_is_white_and_see_through_and_an_armed_craft_adds_one_neutral_icon() {
    let (unarmed, texts) = drawn(false);
    assert_eq!(unarmed.len(), 4, "the four corners");
    let (armed, _) = drawn(true);
    assert_eq!(armed.len(), 5, "and the empty slot");
    for color in armed {
        assert_eq!(color, [1.0, 1.0, 1.0, 0.75]);
    }
    assert!(texts.iter().any(|text| text == "0 M"), "{texts:?}");
}
