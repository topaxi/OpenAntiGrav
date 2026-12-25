use super::*;
use crate::user_skin::info_at;

fn picture() -> Vec<u8> {
    let pixels = [10u8, 20, 30, 255].repeat(256 * 256);
    oag_texture::png::encode_rgba(256, 256, &pixels)
}

#[test]
fn a_packed_picture_says_what_the_file_beside_it_said() {
    let scratch = oag_testdata::scratch::dir("skin-pack");
    let path = scratch.join("Night Run.png");
    std::fs::write(&path, picture()).expect("writing");
    let beside = info_file(&path);
    std::fs::write(
        &beside,
        info::example("Night Run", "Feisar", "wipeout-pulse"),
    )
    .expect("writing");
    let before = info_at(&path);

    pack(&path).expect("packing");
    std::fs::remove_file(&beside).expect("removing");

    assert_eq!(before.name.as_deref(), Some("Night Run"));
    assert_eq!(info_at(&path), before);
    assert_eq!(
        crate::user_skin::load(&path).expect("still a skin").side(),
        256
    );
}

#[test]
fn a_field_that_would_be_dropped_is_not_packed() {
    let scratch = oag_testdata::scratch::dir("skin-pack-bad");
    let path = scratch.join("Bad.png");
    let png = picture();
    std::fs::write(&path, &png).expect("writing");
    std::fs::write(info_file(&path), "speed = 9\n").expect("writing");

    assert!(pack(&path).is_err());
    assert_eq!(std::fs::read(&path).expect("reading"), png);
}
