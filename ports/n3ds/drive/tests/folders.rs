//! What a card holding several data folders lists, and a folder's card picture round trip.

use n3ds_drive::{art, folders};
use oag_source::art::{Art, Picture};

fn folder(at: &std::path::Path, version: &str, title: &str) {
    std::fs::create_dir_all(at).expect("folder");
    std::fs::write(at.join("version"), version).expect("version");
    std::fs::write(
        at.join("choices.txt"),
        format!("title\t{title}\t{title}\n"),
    )
    .expect("choices");
}

#[test]
fn a_card_lists_its_root_folder_then_those_one_level_under_it() {
    let card = oag_testdata::scratch::dir("card");
    let base = format!("{}/", card.path().display());
    assert!(folders::scan(&base).is_empty());
    let current = oag_console_pack::DATA_VERSION;
    folder(&card.path().join("pure"), current, oag_pure::TITLE.name);
    folder(&card.path().join("old"), "oag-n3ds-data 0", oag_pulse::TITLE.name);
    // Not a data folder: no version.
    std::fs::create_dir_all(card.path().join("learned")).expect("folder");
    let found = folders::scan(&base);
    let paths: Vec<_> = found.iter().map(|f| f.path.clone()).collect();
    assert_eq!(paths, [format!("{base}old/"), format!("{base}pure/")]);
    assert!(found[0].refusal.as_deref().is_some_and(|why| why.contains("Convert your disc")));
    assert_eq!(found[1].refusal, None);
    assert_eq!(found[1].title.map(|t| t.name), Some(oag_pure::TITLE.name));
    folder(card.path(), current, oag_pulse::TITLE.name);
    let found = folders::scan(&base);
    assert_eq!(found[0].path, base);
    assert_eq!(found.len(), 3);
}

fn flat(width: u32, height: u32, shade: u8) -> Picture {
    Picture {
        width,
        height,
        rgba: vec![shade; (width * height * 4) as usize],
    }
}

#[test]
fn a_cards_picture_reads_back_narrowed() {
    let bytes = art::bytes(Art {
        name: "pic1",
        picture: flat(480, 272, 40),
        logo: Some(flat(144, 80, 90)),
    });
    let read = art::read(&bytes).expect("reads");
    assert_eq!(read.name, "pic1");
    assert_eq!((read.picture.width, read.picture.height), (400, 226));
    assert!(read.picture.rgba.iter().all(|&b| b == 40));
    let logo = read.logo.expect("a logo");
    assert_eq!((logo.width, logo.height, logo.rgba[0]), (144, 80, 90));
    assert!(art::read(&bytes[..bytes.len() - 1]).is_none());
}
