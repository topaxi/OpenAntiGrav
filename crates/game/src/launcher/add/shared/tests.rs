use std::path::PathBuf;

use oag_disc::Platform;
use oag_gameplay::input::{Button, Input};
use oag_install::Plan;
use oag_ui_screens::shell::launcher::State;
use oag_ui_screens::shell::launcher::package::Refusal;

use crate::launcher::add::Checked;
use crate::launcher::{Candidate, Launcher};

fn press(launcher: &mut Launcher, button: Button) {
    let mut input = Input::new();
    input.begin_frame(button.bit());
    launcher.update(&mut input, Button::Circle);
}

fn row(source: &str, name: &str, state: State) -> Candidate {
    Candidate {
        source: source.into(),
        name: name.into(),
        platform: Platform::Psp,
        serial: Some("UCES-00001".into()),
        state,
    }
}

/// A phone whose picker answered with `name`, asked what to do with it.
fn asked(name: &str, free: u64) -> Launcher {
    let mut launcher = Launcher::first_screen(PathBuf::from("games"));
    launcher.set_phone(true);
    launcher.set_picked_documents(vec![PathBuf::from("document").join(name)]);
    let (files, teams) = launcher.take_check_request().expect("checked");
    launcher.set_checked(Checked::Ask {
        files,
        game: "Pulse".into(),
        plan: Plan {
            names: vec![name.into()],
            total: 10,
            free: Some(free),
            same_volume: true,
        },
        notes: Vec::new(),
        teams,
    });
    launcher
}

#[test]
fn a_game_document_can_be_used_where_it_is_even_without_room_to_copy() {
    for free in [100, 1] {
        let mut launcher = asked("pulse.chd", free);
        let labels: Vec<String> = launcher.all_buttons().into_iter().map(|b| b.0).collect();
        assert_eq!(labels[0], "USE WITHOUT COPYING", "{labels:?}");
        let focused = if free == 1 {
            "USE WITHOUT COPYING"
        } else {
            "COPY, KEEP THE ORIGINAL"
        };
        assert_eq!(launcher.focused_button().0, focused, "{labels:?}");
        let said = launcher
            .draw_add(&oag_hud::sprite::Sheet::default())
            .iter()
            .any(|d| matches!(d, oag_ui::frontend::Draw::Text { text, .. } if text.contains("Free some space")));
        assert!(!said, "no room is needed to use it in place");
        let [x, y, w, h] = launcher.button_at("USE WITHOUT COPYING").unwrap();
        launcher.pointer(&oag_ui::pointer::Pointer {
            at: Some((x + w / 2.0, y + h / 2.0)),
            clicked: true,
            moved: true,
            ..Default::default()
        });
        assert_eq!(
            launcher.take_in_place_request(),
            Some(vec![PathBuf::from("document/pulse.chd")])
        );
        assert!(launcher.take_copy_request().is_none());
    }
}

#[test]
fn a_zip_and_a_desktops_file_are_only_copied() {
    let zip = asked("mod.zip", 100);
    assert!(zip.button_at("USE WITHOUT COPYING").is_none());
    let mut desktop = asked("pulse.chd", 100);
    desktop.set_phone(false);
    assert!(desktop.button_at("USE WITHOUT COPYING").is_none());
}

#[test]
fn a_phones_add_button_offers_files_or_a_folder() {
    let mut launcher = Launcher::new(vec![row(
        "a.chd",
        "a.chd",
        State::Playable(oag_pulse::TITLE),
    )]);
    launcher.set_phone(true);
    assert!(launcher.reach_add_button());
    press(&mut launcher, Button::Cross);
    assert!(!launcher.take_pick_request(), "the choice comes first");
    assert_eq!(launcher.add_page(), Some("launcher-add-choose"));
    press(&mut launcher, Button::Down);
    press(&mut launcher, Button::Cross);
    assert!(launcher.take_games_folder_request());
    assert!(!launcher.take_games_folder_request(), "once");
}

#[test]
fn a_gone_game_is_picked_and_taken_off_the_list() {
    let gone = row("doc:content://x", "old.chd", State::Refused(Refusal::Gone));
    let kept = row("a.chd", "a.chd", State::Playable(oag_pulse::TITLE));
    let mut launcher = Launcher::new(vec![gone, kept]);
    launcher.set_cursor(0);
    press(&mut launcher, Button::Cross);
    launcher.open_gone();
    assert_eq!(launcher.add_page(), Some("launcher-add-gone"));
    press(&mut launcher, Button::Cross);
    let key = launcher
        .take_forget_request()
        .expect("REMOVE has the focus");
    assert_eq!(key, "doc:content://x");
    launcher.forget_row(&key);
    assert_eq!(launcher.rows().len(), 1);
    assert_eq!(launcher.chooser.pick().as_deref(), Some("a.chd"));
    assert_eq!(launcher.add_page(), None, "a game is left");

    launcher.forget_row("a.chd");
    assert_eq!(
        launcher.add_page(),
        Some("launcher-add"),
        "no cards left: the first screen"
    );
}

#[test]
fn using_a_file_in_place_ends_in_the_games_report_or_the_reason() {
    let mut launcher = asked("pulse.chd", 100);
    launcher.finish_in_place(
        vec![row(
            "/oag-mounted/doc/g/pulse.chd",
            "pulse.chd",
            State::Playable(oag_pulse::TITLE),
        )],
        Vec::new(),
    );
    assert_eq!(launcher.add_page(), Some("launcher-add-report"));
    assert_eq!(launcher.add_title(), "Wipeout Pulse is ready to play.");
    let mut launcher = asked("pulse.chd", 100);
    launcher.finish_in_place(Vec::new(), vec!["no".into()]);
    assert_eq!(launcher.add_page(), Some("launcher-add-report"));
    assert!(launcher.rows().is_empty());
}

/// The chooser opens on a gone game even as the only row, so it can be removed.
#[test]
fn a_lone_gone_game_still_opens_the_chooser() {
    let gone = row("doc:content://x", "old.chd", State::Refused(Refusal::Gone));
    assert!(oag_ui_screens::shell::launcher::shows_chooser(
        std::slice::from_ref(&gone),
        false
    ));
    assert!(Launcher::new(vec![gone]).has_selectable());
}

const NO_NEW: &str = "NO NEW GAMES FOUND IN THIS FOLDER.";
const FOLDER_PULSE: &str = "/oag-mounted/doc/g/pulse.chd";

#[test]
fn a_folder_added_twice_lists_its_game_once() {
    let mut launcher = Launcher::first_screen(PathBuf::from("games"));
    for _ in 0..2 {
        launcher.finish_games_folder(vec![row(
            FOLDER_PULSE,
            "pulse.chd",
            State::Playable(oag_pulse::TITLE),
        )]);
    }
    assert_eq!(launcher.rows().len(), 1);
    assert_eq!(launcher.add_title(), NO_NEW);
}

#[test]
fn a_folder_with_no_game_we_read_says_so_and_a_cancelled_picker_says_nothing() {
    let mut launcher = Launcher::first_screen(PathBuf::from("games"));
    launcher.set_phone(true);
    launcher.finish_games_folder(Vec::new());
    assert_eq!(launcher.add_page(), Some("launcher-add-report"));
    assert_eq!(launcher.add_title(), NO_NEW);
    launcher.cancel_games_folder();
    assert_eq!(launcher.add_page(), Some("launcher-add"));
}

#[test]
fn a_game_already_copied_gets_no_second_row_from_a_folder_or_a_file() {
    let own = row(
        "/games/pulse.chd",
        "pulse.chd",
        State::Playable(oag_pulse::TITLE),
    );
    let shared = row(FOLDER_PULSE, "pulse.chd", State::Playable(oag_pulse::TITLE));
    let mut launcher = Launcher::new(vec![own]);
    launcher.finish_games_folder(vec![shared.clone()]);
    assert_eq!(launcher.rows().len(), 1);
    assert_eq!(launcher.add_title(), NO_NEW);
    launcher.finish_in_place(vec![shared], Vec::new());
    assert_eq!(launcher.rows().len(), 1);
    assert_eq!(launcher.add_title(), "Wipeout Pulse is ready to play.");
}
