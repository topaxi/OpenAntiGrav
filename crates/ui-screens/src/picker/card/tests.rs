use super::*;

/// A 9x9 card as a disc still is: a transparent right column, a white frame texel on the top
/// left, a half-transparent texel beside the frame and one well inside, dark elsewhere.
fn mask() -> Vec<u8> {
    let mut mask: Vec<u8> = (0..9)
        .flat_map(|_| (0..9).flat_map(|x| [10, 10, 10, if x == 8 { 0 } else { 255 }]))
        .collect();
    let mut put = |x: usize, y: usize, texel: [u8; 4]| {
        mask[(y * 9 + x) * 4..(y * 9 + x) * 4 + 4].copy_from_slice(&texel);
    };
    put(0, 0, [240, 245, 250, 220]);
    put(7, 4, [10, 10, 10, 90]);
    put(3, 4, [10, 10, 10, 90]);
    put(4, 3, [250, 250, 250, 255]);
    mask
}

fn texel(card: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * 9 + x) * 4;
    [card[i], card[i + 1], card[i + 2], card[i + 3]]
}

fn square(rgba: &[u8], side: u32) -> Pixels<'_> {
    Pixels {
        width: side,
        height: side,
        rgba,
    }
}

const RED: [u8; 4] = [200, 10, 20, 255];

#[test]
fn a_picture_takes_the_masks_shape_and_frame() {
    let mask = mask();
    let red = RED.repeat(81);
    let card = cut(square(&mask, 9), square(&red, 9)).expect("a card");
    assert_eq!(
        texel(&card, 0, 0),
        [240, 245, 250, 220],
        "the frame's white"
    );
    assert_eq!(texel(&card, 7, 4), [200, 10, 20, 90], "the slope's alpha");
    assert_eq!(texel(&card, 1, 8), RED, "a dark frame texel is ours");
    assert_eq!(texel(&card, 8, 1), [0, 0, 0, 0], "outside the shape");
}

#[test]
fn inside_the_frame_the_picture_is_opaque_and_ours() {
    let mask = mask();
    let red = RED.repeat(81);
    let card = cut(square(&mask, 9), square(&red, 9)).expect("a card");
    assert_eq!(
        texel(&card, 3, 4),
        RED,
        "the alpha dip is the disc's content"
    );
    assert_eq!(
        texel(&card, 4, 3),
        RED,
        "white inside is the disc's content"
    );
}

#[test]
fn a_wide_picture_is_cropped_about_its_centre_not_squashed() {
    let mask = mask();
    // Left and right thirds green, the middle blue: an 8x9 box of a 24x9 picture is its middle.
    let wide: Vec<u8> = (0..9)
        .flat_map(|_| {
            (0..24).flat_map(|x| {
                if (8..16).contains(&x) {
                    [0, 0, 255, 255]
                } else {
                    [0, 255, 0, 255]
                }
            })
        })
        .collect();
    let card = cut(
        square(&mask, 9),
        Pixels {
            width: 24,
            height: 9,
            rgba: &wide,
        },
    )
    .expect("a card");
    for x in 1..7 {
        assert_eq!(texel(&card, x, 5), [0, 0, 255, 255], "column {x}");
    }
}

#[test]
fn a_mask_with_nothing_opaque_cuts_nothing() {
    let clear = [0u8; 16];
    let white = [255u8; 16];
    assert_eq!(cut(square(&clear, 2), square(&white, 2)), None);
}

#[test]
fn a_plain_card_is_the_whole_picture_with_no_frame() {
    let red = RED.repeat(4 * 2);
    let card = plain(
        2,
        1,
        Pixels {
            width: 4,
            height: 2,
            rgba: &red,
        },
    )
    .expect("a card");
    assert_eq!(card, [RED, RED].concat());
}
