//! [`oag_assets::Archives::stored_in_image`] against the bytes `read_name` gives.

use std::io::{Read as _, Seek as _, SeekFrom};

use oag_assets::Archives;

/// The Pulse menu's song, read straight out of the raw image at the range the archives name,
/// is the entry. A compressed image names no range.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_menu_song_lies_where_the_archives_say() {
    let song = r"Data\Music\FEMusic\frontend1.at3";
    let Some(image) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let mut archives =
        Archives::open(&image.to_string_lossy(), oag_pulse::TITLE).expect("the image opens");
    let extent = archives.stored_in_image(song);
    if image.extension().is_none_or(|e| e != "iso") {
        assert_eq!(extent, None);
        return;
    }
    let (at, len) = extent.expect("a stored entry of a raw image has a range");
    let mut file = std::fs::File::open(&image).expect("the image reads");
    file.seek(SeekFrom::Start(at)).expect("seeks");
    let mut read = vec![0; usize::try_from(len).expect("fits")];
    file.read_exact(&mut read)
        .expect("the range is in the image");
    assert_eq!(read, archives.read_name(song).expect("the entry reads"));
}
