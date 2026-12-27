use super::*;

fn picture() -> DecodedImage {
    DecodedImage {
        src: "ours".into(),
        width: 4,
        height: 4,
        rgba: [200, 10, 20, 255].repeat(16),
        quad_extent: None,
        quad_centre: None,
        blend: None,
    }
}

#[test]
fn a_still_the_disc_lacks_is_drawn_plain_and_said_so() {
    let mut report = Vec::new();
    let plain = card(r"A\FE\image_01.mip", None, &picture(), &mut report).expect("a card");
    assert_eq!((plain.width, plain.height), CARD);
    assert_eq!(&plain.rgba[..4], [200, 10, 20, 255], "no white border");
    assert_eq!(report.len(), 1, "{report:?}");
    assert!(report[0].contains("without border or mask"), "{report:?}");
}

#[test]
fn a_still_the_disc_has_shapes_the_card_and_is_not_reported() {
    let mask = oag_texture::decode::Picture {
        width: 4,
        height: 4,
        bits_per_pixel: 32,
        rgba: [0, 0, 0, 255].repeat(16),
        container: oag_texture::decode::Container::Mip,
        bottom_up: false,
    };
    let mut report = Vec::new();
    let shaped = card("image_01.mip", Some(&mask), &picture(), &mut report).expect("a card");
    assert_eq!((shaped.width, shaped.height), (4, 4));
    assert_eq!(
        &shaped.rgba[..4],
        [200, 10, 20, 255],
        "in the shape of the disc card"
    );
    assert!(report.is_empty(), "{report:?}");
}
