//! [`oag_music::stored_in_image`] against the entry the desktop decodes.

use std::io::{Read as _, Seek as _, SeekFrom};

use oag_assets::Archives;

/// Pulse declares no track list: every song [`oag_music::listing`] finds lies in the raw image
/// at the range a player that streams it is given.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn every_listed_pulse_song_lies_where_it_is_said_to() {
    let Some(image) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    if image.extension().is_none_or(|e| e != "iso") {
        return;
    }
    let mut archives =
        Archives::open(&image.to_string_lossy(), oag_pulse::TITLE).expect("the image opens");
    let songs = oag_music::listing(oag_pulse::TITLE, &mut archives).expect("a listing");
    assert!(songs.len() >= 8, "{} songs", songs.len());
    let mut file = std::fs::File::open(&image).expect("the image reads");
    for song in songs {
        let (at, len) = oag_music::stored_in_image(oag_pulse::TITLE, &mut archives, song.at)
            .expect("a stored entry of a raw image has a range");
        file.seek(SeekFrom::Start(at)).expect("seeks");
        let mut read = vec![0; usize::try_from(len).expect("fits")];
        file.read_exact(&mut read)
            .expect("the range is in the image");
        let entry = archives
            .data
            .as_wad_mut("a name hash")
            .and_then(|wad| wad.read_hash(song.at))
            .expect("the entry reads");
        assert!(read == entry, "song {:08x}", song.at);
    }
}

/// A console lists with [`oag_music::riff_listing`], which links no reader but ATRAC3+'s: it
/// has to give the desktop's entries, by the found route (Pulse) and the declared one (Pure).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_console_listing_is_the_desktops_for_pulse_and_pure() {
    for (name, title) in [
        ("pulse-psp-usa.chd", oag_pulse::TITLE),
        ("pure-psp-usa.chd", oag_pure::TITLE),
    ] {
        let Some(image) = oag_testdata::image(name) else {
            continue;
        };
        let mut archives = Archives::open(&image.to_string_lossy(), title).expect("it opens");
        let desktop = oag_music::listing(title, &mut archives).expect("a listing");
        let console = oag_music::riff_listing(title, &mut archives).expect("a listing");
        assert!(desktop.len() >= 16, "{name}: {} songs", desktop.len());
        let key = |songs: &[oag_music::Entry]| {
            songs
                .iter()
                .map(|song| (song.at, song.seconds.to_bits()))
                .collect::<Vec<_>>()
        };
        assert_eq!(key(&desktop), key(&console), "{name}");
    }
}
