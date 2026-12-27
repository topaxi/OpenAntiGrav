//! [`SmallSheet`]: each sprite is copied once, and a quad's coordinates move with it.

use super::*;
use crate::psys::sprite::Sprite;
use crate::psys::tests::effect;

/// A library with one billboard effect per `(width, height)`, each filled with its own value.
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

/// A quad covering `rect` of the library's sheet.
fn quad([u0, v0, u1, v1]: [f32; 4]) -> [GpuVertex; 6] {
    [(u0, v1), (u1, v1), (u1, v0), (u0, v1), (u1, v0), (u0, v0)].map(|(u, v)| GpuVertex {
        texcoord: [u, v],
        ..bytemuck::Zeroable::zeroed()
    })
}

#[test]
fn a_moved_quad_reads_the_texels_it_read_on_the_library_sheet() {
    let library = library(&[(32, 32), (128, 64), (64, 64)]);
    let (sheet, texels) = SmallSheet::cut(&library, 256).expect("they fit");
    for at in 0..3 {
        let rect = library.get(&at.to_string()).expect("loaded").emitters[0]
            .sheet_rect
            .expect("placed");
        let mut drawn = quad(rect);
        assert!(sheet.move_quad(&mut drawn));
        let [u, v] = drawn[5].texcoord.map(|c| (c * 256.0).round() as usize);
        assert_eq!(
            texels[(v * 256 + u) * 4],
            u8::try_from(at + 1).unwrap(),
            "sprite {at}"
        );
        // A texel on the library sheet is a texel here.
        let width = (drawn[1].texcoord[0] - drawn[0].texcoord[0]) * 256.0;
        let was = (rect[2] - rect[0]) * SHEET_SIZE as f32;
        assert!((width - was).abs() < 0.01, "{width} against {was}");
    }
}

#[test]
fn a_sheet_too_small_for_its_sprites_is_refused() {
    assert!(SmallSheet::cut(&library(&[(128, 128), (128, 128)]), 128).is_none());
}

#[test]
fn a_quad_that_samples_no_cut_sprite_is_left_alone() {
    let (sheet, _) = SmallSheet::cut(&library(&[(32, 32)]), 64).expect("fits");
    let mut drawn = quad([0.5, 0.5, 0.6, 0.6]);
    let before = drawn.map(|v| v.texcoord);
    assert!(!sheet.move_quad(&mut drawn));
    assert_eq!(drawn.map(|v| v.texcoord), before);
}

#[test]
fn released_sprites_leave_the_sheet_and_the_rectangles() {
    let mut library = library(&[(32, 32)]);
    let rect = library.get("0").expect("loaded").emitters[0].sheet_rect;
    library.release_sprites();
    let spec = &library.get("0").expect("loaded").emitters[0];
    assert!(spec.sprite.is_none());
    assert_eq!(spec.sheet_rect, rect);
    assert!(SmallSheet::cut(&library, 64).is_some());
}
