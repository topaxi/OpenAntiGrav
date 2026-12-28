use super::*;

#[test]
fn a_race_takes_its_own_colour_through_to_the_draw() {
    let entry = (vec![255; 4 * 4 * 4], 4, 4);
    let sheet = Sheet::build_with(&[], tinted(&entry, [1, 2, 3], [4, 5, 6]), &mut Vec::new());
    let sampled = |racing| {
        let drawn = draw(
            &sheet,
            Source::Records,
            racing,
            (960.0, 544.0),
            Spot::PSP,
            1.0,
        );
        let Some(Draw::Sprite { uv, .. }) = drawn else {
            panic!("a picture: {drawn:?}");
        };
        uv
    };
    let of = |src: &str| {
        let placed = sheet.get(src).expect(src);
        let (width, height) = (placed.width as f32, placed.height as f32);
        placed.sheet_rect([0.0, 0.0, width, height])
    };
    assert_eq!(sampled(false), of(PROFILE));
    assert_eq!(sampled(true), of(RACE));
}

#[test]
fn the_baked_drawing_is_what_the_parser_draws() {
    let svg = include_str!("../../../../assets/ui/save/icon.svg");
    let parsed = oag_hud::svg::VectorIcon::parse(PROFILE.to_string(), svg.as_bytes())
        .expect("parses")
        .rasterise(OWN_SIDE, OWN_SIDE)
        .expect("a size");
    let baked = own().rgba;
    let shown = |rgba: &[u8]| -> Vec<u8> {
        rgba.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| if a == 0 { [0; 4] } else { [r, g, b, a] })
            .collect()
    };
    assert_eq!(shown(&baked), shown(&parsed));
}
