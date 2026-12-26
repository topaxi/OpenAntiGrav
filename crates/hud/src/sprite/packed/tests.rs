use super::super::{DecodedImage, Placed, Sheet};

/// Pictures with a different colour in every texel, some clear.
fn pictures(sizes: &[(u32, u32)]) -> Vec<DecodedImage> {
    sizes
        .iter()
        .enumerate()
        .map(|(n, &(width, height))| DecodedImage {
            src: format!("p{n}"),
            width,
            height,
            rgba: (0..width * height)
                .flat_map(|at| {
                    [
                        n as u8 + 1,
                        (at % 251) as u8,
                        (at / 251) as u8,
                        (at % 7) as u8 * 40,
                    ]
                })
                .collect(),
            quad_extent: None,
            quad_centre: None,
            blend: None,
        })
        .collect()
}

/// What a sampler reads at `(dx, dy)` from the picture's own top left, clamped to the sheet's
/// edges and clear where there is nothing.
fn read(sheet: &Sheet, placed: Placed, dx: i64, dy: i64) -> [u8; 4] {
    let x = (i64::from(placed.x) + dx).clamp(0, i64::from(sheet.width) - 1) as usize;
    let y = (i64::from(placed.y) + dy).clamp(0, i64::from(sheet.height) - 1) as usize;
    let at = (y * sheet.width as usize + x) * 4;
    sheet.rgba[at..at + 4].try_into().expect("a texel")
}

#[test]
fn every_picture_reads_round_itself_as_it_does_in_one_column() {
    let sizes = [
        (40, 30),
        (7, 9),
        (40, 5),
        (13, 13),
        (1, 1),
        (20, 33),
        (7, 9),
    ];
    let mut report = Vec::new();
    let stacked = Sheet::build_with(&[], pictures(&sizes), &mut report);
    let packed = Sheet::build_packed(pictures(&sizes), &mut report);
    assert_eq!(packed.width % 4, 0);
    assert!(packed.width * packed.height < stacked.width * stacked.height);
    for (n, &(width, height)) in sizes.iter().enumerate() {
        let name = format!("p{n}");
        let (a, b) = (
            stacked.get(&name).expect("stacked"),
            packed.get(&name).expect("packed"),
        );
        assert_eq!((b.width, b.height), (width, height));
        for dy in -1..=i64::from(height) {
            for dx in -1..=i64::from(width) {
                assert_eq!(
                    read(&packed, b, dx, dy),
                    read(&stacked, a, dx, dy),
                    "{name} at {dx},{dy}"
                );
            }
        }
    }
}

#[test]
fn shelves_share_no_row_and_no_texel() {
    let sizes: Vec<(u32, u32)> = (0..60).map(|n| (3 + n * 5 % 41, 2 + n * 7 % 23)).collect();
    let mut report = Vec::new();
    let sheet = Sheet::build_packed(pictures(&sizes), &mut report);
    let placed: Vec<Placed> = (0..sizes.len())
        .map(|n| sheet.get(&format!("p{n}")).expect("placed"))
        .collect();
    for a in &placed {
        assert!(a.x + a.width < sheet.width && a.y + a.height < sheet.height);
        for b in &placed {
            if a == b {
                continue;
            }
            if a.y < b.y {
                assert!(a.y + a.height < b.y - 1, "{a:?} {b:?}");
            } else if a.y == b.y && a.x < b.x {
                assert!(a.x + a.width < b.x - 1, "{a:?} {b:?}");
            }
        }
    }
}
