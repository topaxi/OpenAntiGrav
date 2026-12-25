use super::*;
use crate::launcher::Launcher;
use crate::launcher::{draw, draw_list, survey};
use oag_disc::Platform;
use oag_disc::vpk::IndexError;
use oag_gameplay::input::{Button, Input};
use oag_ui::pointer::Pointer;
use oag_ui_screens::shell::launcher::package::{IndexFailure, Refusal};
use oag_ui_screens::shell::launcher::{Candidate, State, shows_chooser};
use std::path::PathBuf;

fn row(name: &str, state: State) -> Candidate {
    Candidate {
        source: format!("data/images/{name}"),
        name: name.to_string(),
        platform: Platform::Vita,
        serial: Some("PCSA-00015".to_string()),
        state,
    }
}

fn compressed(name: &str) -> Candidate {
    row(
        name,
        State::NeedsIndex {
            bytes: 1_649_746_763,
            failed: None,
        },
    )
}

/// The most characters a line of the 480-unit screen holds.
const LINE: usize = 74;

const REFUSALS: [&str; 7] = [
    "damaged", "password", "method", "locked", "unknown", "files", "boot",
];

fn refusals() -> Vec<Refusal> {
    let id = "PCSA-00015".to_string();
    vec![
        Refusal::Damaged,
        Refusal::Password,
        Refusal::Method,
        Refusal::Locked,
        Refusal::Unknown(id.clone()),
        Refusal::NoFiles(id),
        Refusal::Boot,
    ]
}

fn press(input: &mut Input, button: Button) {
    input.begin_frame(button.bit());
}

/// A file that cannot be booted is never booted: the one-row run that used to
/// end the process gets the chooser.
#[test]
fn a_lone_row_that_cannot_be_booted_shows_the_chooser() {
    for refusal in refusals() {
        assert!(shows_chooser(
            &[row("a.vpk", State::Refused(refusal))],
            false
        ));
    }
    assert!(shows_chooser(&[compressed("a.vpk")], false));
    assert!(shows_chooser(
        &[row("a.iso", State::Refused(Refusal::Encrypted))],
        false
    ));
    assert!(shows_chooser(
        &[row("a.iso", State::Unavailable("no".into()))],
        false
    ));
    assert!(!shows_chooser(
        &[row("a.chd", State::Playable(oag_pulse::TITLE))],
        false
    ));
    assert!(!shows_chooser(&[], false));
}

/// Every refusal says what is wrong and what to do, in every language this
/// project writes, within the 480-unit screen.
#[test]
fn every_refusal_says_two_lines_that_fit() {
    for language in [None, Some("german"), Some("french"), Some("portuguesebr")] {
        let launcher =
            Launcher::new(Vec::new()).with_strings(oag_ui::strings::project_table(language));
        let mut rows: Vec<Candidate> = refusals()
            .into_iter()
            .map(|r| row("Wipeout-2048-USA-PCSA00015.vpk", State::Refused(r)))
            .collect();
        for failed in [None, Some(IndexFailure::NoSpace), Some(IndexFailure::Other)] {
            rows.push(row(
                "Wipeout-2048-USA-PCSA00015.vpk",
                State::NeedsIndex {
                    bytes: 1_649_746_763,
                    failed,
                },
            ));
        }
        for (index, candidate) in rows.iter().enumerate() {
            let lines = launcher.package_lines(candidate);
            let what = REFUSALS.get(index).unwrap_or(&"index");
            assert_eq!(lines.len(), 2, "{language:?} {what}");
            for line in &lines {
                assert!(!line.contains("OAG_"), "{language:?} {what}: {line}");
                assert!(!line.contains('{'), "{language:?} {what}: {line}");
                assert!(line.chars().count() <= LINE, "{language:?} {what}: {line}");
            }
        }
    }
}

/// A refused row is listed, dim and not selectable, and confirming does nothing:
/// the chooser keeps running.
#[test]
fn a_refused_row_is_never_picked() {
    for refusal in refusals() {
        let mut launcher = Launcher::new(vec![row("a.vpk", State::Refused(refusal.clone()))]);
        let mut input = Input::new();
        press(&mut input, Button::Cross);
        assert_eq!(
            launcher.update(&mut input, Button::Circle),
            None,
            "{refusal:?}"
        );
        assert!(launcher.take_index_request().is_none());
        let texts: Vec<String> = draw_list(&launcher)
            .into_iter()
            .filter_map(|d| match d {
                Draw::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert!(
            texts.contains(&launcher.package_lines(&launcher.rows()[0])[0]),
            "{refusal:?}: {texts:?}"
        );
    }
}

#[test]
fn confirming_a_compressed_row_starts_one_pass_that_back_cancels() {
    let mut launcher = Launcher::new(vec![compressed("a.vpk")]);
    let mut input = Input::new();
    press(&mut input, Button::Cross);
    assert_eq!(launcher.update(&mut input, Button::Circle), None);
    assert_eq!(
        launcher.take_index_request().as_deref(),
        Some("data/images/a.vpk")
    );
    assert!(launcher.take_index_request().is_none());
    launcher.set_index_percent(45);
    assert!(launcher.package_lines(&launcher.rows()[0])[0].contains("45%"));

    let mut input = Input::new();
    press(&mut input, Button::Circle);
    launcher.update(&mut input, Button::Circle);
    assert!(launcher.index_cancelled());
    assert_eq!(launcher.finish_index(Err(IndexError::Cancelled)), None);
    assert!(launcher.indexing().is_none());
    assert!(launcher.rows()[0].is_selectable());
}

#[test]
fn the_cancel_target_takes_a_click_in_both_views() {
    for cards in [false, true] {
        let mut launcher = Launcher::new(vec![compressed("a.vpk")]);
        if cards {
            launcher = launcher.with_cards(
                oag_ui_screens::shell::launcher::cards::Words::default(),
                Default::default(),
            );
        }
        let mut input = Input::new();
        press(&mut input, Button::Cross);
        launcher.update(&mut input, Button::Circle);
        launcher.take_index_request().expect("a pass was asked for");
        let [x, y, w, h] = launcher.cancel_target().expect("a cancel target");
        assert!(!draw(&launcher, &oag_hud::sprite::Sheet::default()).is_empty());
        launcher.pointer(&Pointer {
            at: Some((x + w / 2.0, y + h / 2.0)),
            clicked: true,
            ..Pointer::default()
        });
        assert!(launcher.index_cancelled(), "cards: {cards}");
    }
}

#[test]
fn how_a_pass_ends_is_what_the_row_says() {
    let ended = |error: IndexError| {
        let mut launcher = Launcher::new(vec![compressed("a.vpk")]);
        let mut input = Input::new();
        press(&mut input, Button::Cross);
        launcher.update(&mut input, Button::Circle);
        launcher.take_index_request();
        assert_eq!(launcher.finish_index(Err(error)), None);
        launcher.rows()[0].state.clone()
    };
    assert!(matches!(
        ended(IndexError::NoSpace {
            dir: PathBuf::from("/c"),
        }),
        State::NeedsIndex {
            failed: Some(IndexFailure::NoSpace),
            ..
        }
    ));
    assert!(matches!(
        ended(IndexError::Damaged("x".into())),
        State::Refused(Refusal::Damaged)
    ));
}

#[test]
fn a_source_that_will_not_boot_is_marked_and_stays() {
    let mut launcher = Launcher::new(vec![row("a.vpk", State::Playable(oag_pulse::TITLE))]);
    launcher.mark_failed("data/images/a.vpk");
    assert!(matches!(
        launcher.rows()[0].state,
        State::Refused(Refusal::Boot)
    ));
}

/// A stored ZIP of `(name, data)`, enough of one for the chooser to read.
fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let local = out.len() as u32;
        let size = (data.len() as u32).to_le_bytes();
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&[0; 14]);
        out.extend_from_slice(&size);
        out.extend_from_slice(&size);
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0; 2]);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&[0; 16]);
        central.extend_from_slice(&size);
        central.extend_from_slice(&size);
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&local.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let at = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&at.to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    out
}

/// A `param.sfo` naming `id`.
fn sfo(id: &str) -> Vec<u8> {
    let value = format!("{id}\0");
    let mut out = b"\0PSF".to_vec();
    for word in [0x101u32, 36, 45, 1] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0x0204u16.to_le_bytes());
    for word in [value.len() as u32, 16, 0] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(b"TITLE_ID\0");
    out.extend_from_slice(value.as_bytes());
    out
}

fn surveyed(name: &str, entries: &[(&str, &[u8])]) -> (oag_testdata::scratch::TempDir, Candidate) {
    let dir = oag_testdata::scratch::dir(&format!("launcher-vpk-{name}"));
    let path = dir.join(format!("{name}.vpk"));
    std::fs::write(&path, stored_zip(entries)).unwrap();
    let row = survey(&[path]).remove(0);
    (dir, row)
}

/// The shape of a USA dump copied off still encrypted: `param.sfo` plain,
/// `sce_pfs/` present, the archive's first bytes noise.
#[test]
fn a_pfs_encrypted_usa_dump_is_named_and_never_asks_for_psp_archives() {
    let param = sfo("PCSA00015");
    let noise = [0x4b, 0x1b, 0xe9, 0xdd, 0xa5, 0x43, 0xc7, 0x14];
    let (_dir, row) = surveyed(
        "pfs",
        &[
            ("sce_sys/param.sfo", &param),
            ("sce_pfs/files.db", b"SCENGPFS"),
            ("PSP2/data.psarc", &noise),
        ],
    );
    assert!(
        matches!(row.state, State::Refused(Refusal::Locked)),
        "{:?}",
        row.state
    );
    assert_eq!(row.serial.as_deref(), Some("PCSA-00015"));
    assert!(crate::launcher::needs_screen(&row.source));
    let error = oag_source::title::open_source(&row.source, Vec::new(), Vec::new())
        .unwrap_err()
        .to_string();
    assert!(error.contains("PFS-encrypted"), "{error}");
    assert!(!error.contains("PSP_GAME"), "{error}");
}

#[test]
fn a_vita_game_nobody_knows_is_named_by_its_id() {
    let param = sfo("PCSE00999");
    let (_dir, row) = surveyed(
        "unknown",
        &[("sce_sys/param.sfo", &param), ("data/other.bin", b"x")],
    );
    assert!(
        matches!(&row.state, State::Refused(Refusal::Unknown(id)) if id == "PCSE-00999"),
        "{:?}",
        row.state
    );
    let error = oag_source::title::open_source(&row.source, Vec::new(), Vec::new())
        .unwrap_err()
        .to_string();
    assert!(error.contains("PCSE-00999) is not one we know"), "{error}");
    assert!(!error.contains("PSP_GAME"), "{error}");
}

#[test]
fn a_known_id_with_no_game_files_says_so() {
    let param = sfo("PCSF00007");
    let (_dir, row) = surveyed("empty", &[("sce_sys/param.sfo", &param)]);
    assert!(
        matches!(&row.state, State::Refused(Refusal::NoFiles(id)) if id == "PCSF-00007"),
        "{:?}",
        row.state
    );
}

#[test]
fn clicking_a_compressed_card_starts_its_pass() {
    let mut launcher = Launcher::new(vec![compressed("a.vpk")]).with_cards(
        oag_ui_screens::shell::launcher::cards::Words::default(),
        Default::default(),
    );
    let [x, y, w, h] = oag_ui_screens::shell::launcher::cards::layout(1, 2)[0];
    launcher.pointer(&Pointer {
        at: Some((x + w / 2.0, y + h / 2.0)),
        clicked: true,
        ..Pointer::default()
    });
    assert!(launcher.take_index_request().is_some());
}
