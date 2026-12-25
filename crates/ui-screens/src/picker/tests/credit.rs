use super::*;

/// The author's line stands under the loyalty bar; a short one stands still, and one wider than
/// the bar scrolls inside it.
#[test]
fn a_credit_under_the_loyalty_bar_scrolls_only_when_it_is_wider_than_the_bar() {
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
    for (author, long) in [("Al".to_string(), false), ("W".repeat(32), true)] {
        let credit = format!("Variant by {author}");
        picker.set_credits(vec![("Assegai".into(), "Zone".into(), credit.clone())]);
        let at = |picker: &mut Picker, seconds: f32| {
            picker.set_since_selection(seconds);
            let mut list = draw_list(
                picker,
                &layout,
                &pulse_skin(),
                &Frame::default(),
                None,
                false,
                &|_| Some(placed),
                &|text| text.len() as f32 * 6.0,
            )
            .flatten();
            let clips = crate::picker::credit::scroll(
                &mut list,
                0,
                [Some((picker, &layout)), None],
                &|_, text| text.len() as f32 * 6.0,
            );
            let (index, x, y) = list
                .iter()
                .enumerate()
                .find_map(|(index, draw)| match draw {
                    Draw::Text { text, x, y, .. } if *text == credit => Some((index, *x, *y)),
                    _ => None,
                })
                .expect("the credit is drawn");
            assert!(y >= 190.0, "{y} is on the panel above");
            (index, x, clips)
        };
        let (index, rest, clips) = at(&mut picker, 0.0);
        let (_, later, _) = at(&mut picker, oag_ui::anim::MARQUEE_HOLD + 0.05);
        if long {
            let edge = layout.panel[0] + layout.panel[2];
            assert!(
                matches!(clips[..], [(at, left, right)] if at == index && left == rest && right <= edge),
                "{clips:?} against the draw {index} at {rest}, the panel ending at {edge}"
            );
            assert!(later < rest, "{later} has not scrolled from {rest}");
        } else {
            assert!(clips.is_empty(), "a short line is not clipped: {clips:?}");
            assert_eq!(later, rest, "a short line stands still");
        }
    }
}
