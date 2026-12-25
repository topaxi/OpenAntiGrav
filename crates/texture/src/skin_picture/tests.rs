use super::*;
use crate::png::encode_rgba;

/// A square picture whose pixel is `(red, x / scale, y / scale)`.
fn coded(side: u32, red: u8) -> Vec<u8> {
    let mut rgba = Vec::new();
    for y in 0..side {
        for x in 0..side {
            rgba.extend_from_slice(&[red, (x * 255 / side) as u8, (y * 255 / side) as u8, 7]);
        }
    }
    rgba
}

/// A 256 picture with a colour of its own in each quarter's top left and bottom left pixel.
fn marked() -> Image {
    let mut image = Image {
        width: SIDE,
        height: SIDE,
        rgba: vec![0; (SIDE * SIDE * 4) as usize],
    };
    let mut mark = |x: u32, y: u32, value: u8| {
        let at = ((y * SIDE + x) * 4) as usize;
        image.rgba[at] = value;
    };
    mark(0, 0, 1);
    mark(128, 0, 2);
    mark(0, 128, 3);
    mark(0, 127, 4);
    image
}

fn parsed(image: &Image) -> Picture {
    Picture::parse(&encode_rgba(image.width, image.height, &image.rgba)).expect("a good picture")
}

#[test]
fn the_quarters_are_the_three_textures_upside_down() {
    let textures = parsed(&marked()).textures();
    for (texture, value) in textures.iter().zip([1u8, 2, 3]) {
        assert_eq!((texture.width, texture.height), (128, 128));
        // The quarter's top row is the texture's bottom one.
        assert_eq!(texture.rgba[127 * 128 * 4], value);
        assert_eq!(texture.rgba[3], 255, "every pixel is opaque");
    }
    // The bottom row of the first quarter is the first texture's top one.
    assert_eq!(textures[0].rgba[0], 4);
}

#[test]
fn a_composed_picture_reads_back() {
    let textures = [
        Image {
            width: 128,
            height: 128,
            rgba: coded(128, 10),
        },
        Image {
            width: 128,
            height: 128,
            rgba: coded(128, 20),
        },
        Image {
            width: 128,
            height: 128,
            rgba: coded(128, 30),
        },
    ];
    let back = parsed(&compose(&textures)).textures();
    for (got, want) in back.iter().zip(&textures) {
        assert_eq!(got.rgba[..2], want.rgba[..2]);
        assert_eq!(
            got.rgba[got.rgba.len() - 4..][..3],
            want.rgba[want.rgba.len() - 4..][..3]
        );
    }
}

#[test]
fn a_bad_picture_is_refused_with_its_reason() {
    let small = encode_rgba(128, 128, &vec![0; 128 * 128 * 4]);
    assert_eq!(
        Picture::parse(&small),
        Err(Refused::Size {
            width: 128,
            height: 128
        })
    );
    let wide = encode_rgba(512, 256, &vec![0; 512 * 256 * 4]);
    assert!(matches!(Picture::parse(&wide), Err(Refused::Size { .. })));
    let odd = encode_rgba(768, 768, &vec![0; 768 * 768 * 4]);
    assert!(matches!(Picture::parse(&odd), Err(Refused::Size { .. })));
    assert_eq!(Picture::parse(b"not a png"), Err(Refused::NotAPng));
    let mut broken = encode_rgba(256, 256, &vec![0; 256 * 256 * 4]);
    broken.truncate(40);
    assert_eq!(Picture::parse(&broken), Err(Refused::NotAPng));
    let huge = vec![0; MAX_BYTES as usize + 1];
    assert!(matches!(
        Picture::parse(&huge),
        Err(Refused::TooLarge { .. })
    ));
    // A header claiming a huge picture is refused off the header, before any decode.
    let mut claim = encode_rgba(256, 256, &vec![0; 256 * 256 * 4]);
    claim[16..20].copy_from_slice(&100_000u32.to_be_bytes());
    claim[20..24].copy_from_slice(&100_000u32.to_be_bytes());
    assert!(matches!(Picture::parse(&claim), Err(Refused::Size { .. })));
}

#[test]
fn the_quarter_atlas_is_three_textures_and_the_bases_own_corner() {
    let fill = |red: u8| Image {
        width: 128,
        height: 128,
        rgba: [red, 0, 0, 255].repeat(128 * 128),
    };
    let base = Image {
        width: 64,
        height: 64,
        rgba: [99, 0, 0, 255].repeat(64 * 64),
    };
    let atlas = quarter_atlas(&[fill(1), fill(2), fill(3)], &base);
    assert_eq!((atlas.width, atlas.height), (64, 64));
    let at = |x: usize, y: usize| atlas.rgba[(y * 64 + x) * 4];
    assert_eq!((at(0, 0), at(63, 0), at(0, 63), at(63, 63)), (3, 99, 1, 2));
}
