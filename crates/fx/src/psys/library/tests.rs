//! [`Library::repack_if_unplaced`]: what it moves and what it leaves alone.

use super::*;
use crate::psys::sprite::Sprite;
use crate::psys::tests::effect;

/// A library holding one billboard effect per size, named `0`, `1`, ... in arrival order.
fn library(sizes: &[(u16, u16)]) -> Library {
    let mut library = Library::new();
    for (at, &(width, height)) in sizes.iter().enumerate() {
        let fill = u8::try_from(at + 1).expect("a few sprites");
        let mut one = (*effect(&at.to_string(), false, 10.0)).clone();
        one.emitters[0].sprite = Some(Sprite {
            width,
            height,
            rgba: vec![fill; usize::from(width) * usize::from(height) * 4].into(),
            chain: None,
        });
        library.insert(&at.to_string(), one);
    }
    library
}

fn rects(library: &Library, count: usize) -> Vec<Option<[f32; 4]>> {
    (0..count)
        .map(|at| library.get(&at.to_string()).expect("loaded").emitters[0].sheet_rect)
        .collect()
}

/// Arriving smallest first, the two smaller sprites leave no hole for the 2048 square; packed
/// again largest first all three fit, and each emitter's rectangle moves with its sprite.
#[test]
fn a_sprite_that_did_not_fit_as_it_arrived_is_placed_by_the_repack() {
    let mut library = library(&[(1024, 1024), (1024, 2048), (2048, 2048)]);
    let before = rects(&library, 3);
    assert_eq!(before[2], None, "arrival order leaves the last unplaced");
    let uploaded = library.sheet().generation();

    library.repack_if_unplaced();

    let after = rects(&library, 3);
    assert!(after.iter().all(Option::is_some), "{after:?}");
    let side = crate::psys::sprite::SHEET_SIZE as f32;
    assert_eq!(
        after[2],
        Some([0.0, 0.0, 2048.0 / side, 2048.0 / side]),
        "the largest goes first"
    );
    assert!(
        library.sheet().generation() > uploaded,
        "an uploader sees the sheet changed"
    );
}

/// A sheet with nothing unplaced keeps its arrival layout, though largest first would move it.
#[test]
fn a_sheet_that_fits_is_not_packed_again() {
    let mut library = library(&[(512, 512), (1024, 1024)]);
    let before = rects(&library, 2);
    let uploaded = library.sheet().generation();

    library.repack_if_unplaced();

    assert_eq!(rects(&library, 2), before);
    assert_eq!(
        before[0].expect("placed")[0],
        0.0,
        "arrived first, sits first"
    );
    assert_eq!(library.sheet().generation(), uploaded);
}
