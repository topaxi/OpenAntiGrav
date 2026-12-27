use super::*;

/// A 6x4 mask with a transparent one-texel column on the right.
fn mask() -> Vec<u8> {
    (0..4)
        .flat_map(|_| (0..6).flat_map(|x| [0, 0, 0, if x == 5 { 0 } else { 255 }]))
        .collect()
}

fn texel(card: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * 6 + x) * 4;
    [card[i], card[i + 1], card[i + 2], card[i + 3]]
}

#[test]
fn a_picture_takes_the_masks_shape_with_a_white_rim() {
    let mask = mask();
    let red = [200u8, 10, 20, 255].repeat(5 * 4);
    let card = cut(
        Pixels {
            width: 6,
            height: 4,
            rgba: &mask,
        },
        Pixels {
            width: 5,
            height: 4,
            rgba: &red,
        },
    )
    .expect("a card");
    assert_eq!(texel(&card, 0, 0), [255, 255, 255, 255], "the rim");
    assert_eq!(texel(&card, 4, 2), [255, 255, 255, 255], "the rim");
    assert_eq!(texel(&card, 2, 1), [200, 10, 20, 255], "the picture");
    assert_eq!(texel(&card, 5, 1), [0, 0, 0, 0], "outside the mask");
}

#[test]
fn a_wide_picture_is_cropped_about_its_centre_not_squashed() {
    let mask = mask();
    // Left and right fifths green, the middle blue: a 5x4 box of a 15x4 picture is its middle.
    let wide: Vec<u8> = (0..4)
        .flat_map(|_| {
            (0..15).flat_map(|x| {
                if (5..10).contains(&x) {
                    [0, 0, 255, 255]
                } else {
                    [0, 255, 0, 255]
                }
            })
        })
        .collect();
    let card = cut(
        Pixels {
            width: 6,
            height: 4,
            rgba: &mask,
        },
        Pixels {
            width: 15,
            height: 4,
            rgba: &wide,
        },
    )
    .expect("a card");
    for x in 1..4 {
        assert_eq!(texel(&card, x, 1), [0, 0, 255, 255], "column {x}");
    }
}

#[test]
fn a_mask_with_nothing_opaque_cuts_nothing() {
    let clear = [0u8; 16];
    let white = [255u8; 16];
    let square = |rgba| Pixels {
        width: 2,
        height: 2,
        rgba,
    };
    assert_eq!(cut(square(&clear), square(&white)), None);
}
