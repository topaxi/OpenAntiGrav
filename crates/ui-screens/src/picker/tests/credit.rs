use super::*;

/// The author's line stands under the loyalty bar, not on the skin's name, and a long one is
/// shrunk to stay inside the panel.
#[test]
fn a_credit_stands_under_the_loyalty_bar_and_inside_the_panel() {
    let xml = SKIN_ROW_XML.replace(
        "</LeftLayer>",
        r#"<Image name="Loyalty Bar" x="10" y="180" width="148" height="10" src="a.mip"></Image>
</LeftLayer>"#,
    );
    let (mut picker, _) = skin_row_picker(false);
    let layout = Layout::read(
        &Screens::from_xml(&xml),
        Kind::Ship,
        &strings(),
        FaceScales::default(),
        PSP,
    )
    .expect("the skin row screen reads");
    let placed = oag_ui::frontend::Placed {
        x: 0,
        y: 0,
        width: 12,
        height: 10,
        quad_extent: None,
        quad_centre: None,
        blend: None,
        scale: [1.0, 1.0],
    };
    for author in ["Al".to_string(), "W".repeat(32)] {
        let credit = format!("Variant by {author}");
        picker.set_credits(vec![("Assegai".into(), "Zone".into(), credit.clone())]);
        let layers = draw_list(
            &picker,
            &layout,
            &pulse_skin(),
            &Frame::default(),
            None,
            false,
            &|_| Some(placed),
            &|text| text.len() as f32 * 6.0,
        );
        let (x, y, scale) = layers
            .body
            .iter()
            .find_map(|draw| match draw {
                Draw::Text {
                    text, x, y, scale, ..
                } if *text == credit => Some((*x, *y, *scale)),
                _ => None,
            })
            .expect("the credit is drawn");
        let name = layers
            .body
            .iter()
            .find_map(|draw| match draw {
                Draw::Text { text, scale, .. } if text == "Zone" => Some(*scale),
                _ => None,
            })
            .expect("the skin's name is drawn");
        // The bar runs from 180 to 190; the glyphs start below the line's own top.
        assert!(y >= 186.0 * layout.scale[1], "{y} is on the panel above");
        let end = x + credit.len() as f32 * 6.0 * scale;
        let edge = layout.panel[0] + layout.panel[2];
        assert!(end <= edge, "{credit} ends at {end}, past {edge}");
        assert_eq!(author.len() == 32, scale < name, "{scale} against {name}");
    }
}
