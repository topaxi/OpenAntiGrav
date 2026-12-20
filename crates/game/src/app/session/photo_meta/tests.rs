//! What photo mode puts in its file, with no GPU and no disc.

use super::*;

const SIZE: (u32, u32) = (640, 360);

/// A picture like a race frame in kind: gradients under a repeated texture with hard edges,
/// with an alpha that is not coverage.
fn textured() -> Vec<u8> {
    let (width, height) = SIZE;
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let tile = u8::from((x / 16 + y / 16) % 2 == 0) * 40;
            let grain = ((x * 7 + y * 13) % 11) as u8;
            pixels.extend([
                (x * 200 / width) as u8 + tile,
                (y * 200 / height) as u8 + grain,
                tile + grain,
                7,
            ]);
        }
    }
    pixels
}

fn opaque() -> Vec<u8> {
    let mut pixels = textured();
    oag_mesh_render::capture::make_opaque(&mut pixels);
    pixels
}

fn written(name: &str, pending: Option<Pending>) -> Vec<u8> {
    let dir = oag_testdata::scratch::dir(name);
    let path = dir.join("shot.png");
    write_photo_file(&path, pending, SIZE, &textured()).expect("writes");
    std::fs::read(&path).expect("reads back")
}

#[test]
fn a_photo_is_smaller_than_the_fast_level_and_keeps_its_pixels_and_chunks() {
    let header = oag_replay::Header::new("pulse", "t", "time_trial", "venom", "d", 5);
    let mut recorder = oag_replay::Recorder::new(header, 7);
    for tick in 0..300_u64 {
        recorder.record(&Default::default(), || tick);
    }
    let record = ShotRecord::new(recorder.finish(), 200, 0xABCD);
    let mut meta = Meta {
        format: shot_meta::FORMAT,
        ..Meta::default()
    };
    meta.shot.source = "photo mode".to_string();
    let png = written(
        "photo-level",
        Some(Pending {
            meta: Box::new(meta.clone()),
            record: Some(Box::new(record.clone())),
        }),
    );

    meta.shot.width = SIZE.0;
    meta.shot.height = SIZE.1;
    let fast = shot_meta::encode(
        SIZE.0,
        SIZE.1,
        &textured(),
        &meta,
        Some(&record),
        Level::Fast,
    );
    assert!(
        png.len() < fast.len(),
        "{} bytes against {} at the fast level",
        png.len(),
        fast.len()
    );
    let image = oag_texture::replacer::decode_png(&png).expect("decodes");
    assert_eq!((image.width, image.height), SIZE);
    assert_eq!(image.rgba, opaque());
    let found = shot_meta::read(&png).expect("reads");
    assert_eq!(found.meta, Some(meta));
    assert_eq!(found.record, Some(record));
}

#[test]
fn a_photo_with_no_description_is_smaller_than_the_fast_level_too() {
    let png = written("photo-level-bare", None);
    let fast = oag_texture::png::encode_rgba(SIZE.0, SIZE.1, &opaque());
    assert!(
        png.len() < fast.len(),
        "{} bytes against {} at the fast level",
        png.len(),
        fast.len()
    );
    let image = oag_texture::replacer::decode_png(&png).expect("decodes");
    assert_eq!(image.rgba, opaque());
}
