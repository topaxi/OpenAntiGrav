//! A saved speed plan file is taken whole and by what wrote it, and nothing else.

use std::path::PathBuf;

use n3ds_drive::plans::{key, load, path, save};

fn folder() -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir("n3ds-plans")
}

fn data(track: &str) -> u64 {
    key(&[track.as_bytes().to_vec()])
}

fn saved(folder: &std::path::Path) -> (PathBuf, Vec<u8>) {
    let file = path(
        folder,
        ["16_Track", "VENOM", "Assegai", "single_race", "On"],
    );
    let plans: Vec<u8> = (0..=200).collect();
    save(&file, data("a"), &plans).expect("saving");
    (file, plans)
}

#[test]
fn a_saved_plan_comes_back_and_replaces_the_one_before() {
    let folder = folder();
    let (file, plans) = saved(folder.path());
    assert_eq!(load(&file, data("a")), Some(plans));
    save(&file, data("b"), b"next").expect("over a file that is there");
    assert_eq!(load(&file, data("b")), Some(b"next".to_vec()));
    assert!(!file.with_extension("tmp").exists());
}

#[test]
fn a_cut_or_damaged_file_is_not_taken() {
    let folder = folder();
    let (file, _) = saved(folder.path());
    let whole = std::fs::read(&file).expect("the file");
    for cut in 0..whole.len() {
        std::fs::write(&file, &whole[..cut]).expect("cutting");
        assert_eq!(load(&file, data("a")), None, "{cut} bytes");
    }
    for at in [0, 8, 16, 20, whole.len() - 1] {
        let mut damaged = whole.clone();
        damaged[at] ^= 1;
        std::fs::write(&file, damaged).expect("damaging");
        assert_eq!(load(&file, data("a")), None, "byte {at}");
    }
}

#[test]
fn another_versions_or_another_circuits_file_is_not_taken() {
    let folder = folder();
    let (file, _) = saved(folder.path());
    assert_eq!(load(&file, data("b")), None, "other game data");
    let mut older = std::fs::read(&file).expect("the file");
    older[7] = b'0';
    std::fs::write(&file, older).expect("an older header");
    assert_eq!(load(&file, data("a")), None, "another file version");
}

#[test]
fn an_oversized_file_is_not_read() {
    let folder = folder();
    let file = path(
        folder.path(),
        ["16_Track", "VENOM", "Assegai", "single_race", "On"],
    );
    // Whole and under the right key, so only its size refuses it.
    save(&file, data("a"), &vec![0; 8 << 20]).expect("a large file");
    assert_eq!(load(&file, data("a")), None);
}

#[test]
fn a_choice_cannot_name_a_file_outside_the_folder() {
    let file = path(
        std::path::Path::new("learned"),
        ["../..", "a/b", "c:d", "e", "f"],
    );
    assert_eq!(file, std::path::Path::new("learned/_____-a_b-c_d-e-f.bin"));
}

#[test]
fn no_card_is_an_error_and_leaves_nothing() {
    let folder = folder();
    let blocked = folder.path().join("blocked");
    std::fs::write(&blocked, b"a file where the folder would be").expect("the blocker");
    let file = path(
        &blocked,
        ["16_Track", "VENOM", "Assegai", "single_race", "On"],
    );
    assert!(save(&file, data("a"), b"plans").is_err());

    // A write that fails past the folder.
    let file = path(
        folder.path(),
        ["16_Track", "VENOM", "Assegai", "single_race", "On"],
    );
    std::fs::create_dir(file.with_extension("tmp")).expect("the blocker");
    assert!(save(&file, data("a"), b"plans").is_err());
    assert!(!file.exists());
}

/// Two modes learn different plans, so they never share a file.
#[test]
fn a_mode_has_its_own_plan_file() {
    let name =
        |mode, weapons| n3ds_drive::plans::parts("16_Track", "VENOM", "Assegai", mode, weapons);
    let single = name(oag_race::Mode::SingleRace, "On");
    assert_ne!(single, name(oag_race::Mode::Head2Head, "On"));
    assert_ne!(single, name(oag_race::Mode::Eliminator, "On"));
    assert_ne!(single, name(oag_race::Mode::SingleRace, "Off"));
    assert_eq!(
        name(oag_race::Mode::Head2Head, "On"),
        name(oag_race::Mode::Head2Head, "Off")
    );
}
