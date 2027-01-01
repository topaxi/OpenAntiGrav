//! The RACE page's locks over a folder the converter wrote: what the 3DS reads them from.

use n3ds_drive::disc_offer;
use n3ds_drive::locks::Locks;
use oag_raceplay::front::{Item, Offer};
use oag_records::Store;
use oag_title::Title;

fn ids(items: &[Item]) -> Vec<String> {
    items.iter().map(|item| item.id.clone()).collect()
}

/// Converts one circuit a fresh profile has not opened, and returns what the folder's page
/// offers such a profile, beside what the disc's does.
fn converted(name: &str, title: &'static Title) -> Option<(Vec<String>, Vec<String>)> {
    let image = oag_testdata::image(name)?;
    let source = image.to_str().expect("a path").to_string();
    let full = Offer::parse(&disc_offer::choices(&source, None).expect("choices")).expect("offer");
    let (locks, unread) = Locks::read(&source, title);
    assert_eq!(unread, None);
    let fresh = locks.offer(&full, &Store::default(), "VENOM");
    let opened = |offer: &Offer| -> Vec<String> {
        offer
            .circuits
            .open(oag_race::Mode::SingleRace)
            .map(|item| item.id.clone())
            .collect()
    };
    let open = opened(&fresh);
    let locked = ids(&full.circuits.race)
        .into_iter()
        .find(|id| !open.contains(id))
        .expect("a locked circuit");

    let out = oag_testdata::scratch::dir("converted-locks");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_convert"))
        .arg(&source)
        .arg(out.path())
        .args([&locked, "Assegai", "VENOM"])
        .status()
        .expect("the converter starts");
    assert!(status.success(), "{status}");

    let written = std::fs::read_to_string(out.path().join("choices.txt")).expect("choices.txt");
    let held = Offer::parse(&written).expect("the folder's offer");
    assert!(ids(&held.circuits.race).contains(&locked));
    let disc = out.path().join("disc");
    let (locks, unread) = Locks::read(disc.to_str().expect("a path"), title);
    assert_eq!(unread, None, "a converted folder must hold the campaign");
    let shown = locks.offer(&held, &Store::default(), "VENOM");
    Some((opened(&shown), open))
}

/// Red if the converter stops packing the open circuits, or the reads the locks need.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_converted_pulse_folder_offers_the_three_open_circuits() {
    if let Some((shown, open)) = converted("pulse-psp-eu.chd", oag_pulse::TITLE) {
        assert_eq!(shown.len(), 3);
        assert_eq!(shown, open);
    }
}

#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_converted_pure_folder_offers_the_four_open_circuits() {
    if let Some((shown, open)) = converted("pure-psp-eu.chd", oag_pure::TITLE) {
        assert_eq!(shown.len(), 4);
        assert_eq!(shown, open);
    }
}
