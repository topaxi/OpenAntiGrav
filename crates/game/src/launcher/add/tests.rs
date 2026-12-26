use super::*;
use oag_display::space::SCREEN;
use oag_gameplay::input::Input;
use oag_ui::frontend::Align;
use oag_ui::pointer::Pointer;

fn words() -> super::super::package::Words {
    super::super::package::Words::default()
}

fn first() -> Launcher {
    Launcher::first_screen(PathBuf::from("games"))
}

fn press(launcher: &mut Launcher, button: Button) -> Option<String> {
    let mut input = Input::new();
    input.begin_frame(button.bit());
    launcher.update_add(&mut input, Button::Circle)
}

fn labels(draws: &[Draw]) -> Vec<String> {
    draws
        .iter()
        .filter_map(|d| match d {
            Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// What a screen says below its header: the title, which is drawn as a picture, then its text.
fn said(launcher: &Launcher) -> Vec<String> {
    let mut words = vec![launcher.add_title()];
    words.extend(labels(&launcher.draw_add(&Sheet::default())).split_off(HEADER));
    words
}

/// The texts of the header, which a screen draws first: the program's name and the build.
const HEADER: usize = 2;

/// Where a text ends to the right.
fn end(draw: &Draw) -> Option<f32> {
    let Draw::Text {
        x,
        scale,
        align,
        text,
        ..
    } = draw
    else {
        return None;
    };
    let width = oag_ui::font::measure(&oag_ui::font::Atlas::build(), text) * scale;
    Some(match align {
        Align::Left => x + width,
        Align::Centre => x + width / 2.0,
        Align::Right => *x,
    })
}

/// A click in the middle of the button the screen really draws for `label`: its rect is read from
/// the `Fill`s of `draw_add`, so the hit areas cannot drift from the picture.
fn click_on(launcher: &mut Launcher, label: &str) -> Option<String> {
    let drawn: Vec<[f32; 4]> = launcher
        .draw_add(&Sheet::default())
        .iter()
        .filter_map(|d| match d {
            Draw::Fill { rect, .. } if rect[3] == HEIGHT * launcher.scale() => Some(*rect),
            _ => None,
        })
        .collect();
    let shown: Vec<String> = launcher
        .actions()
        .iter()
        .map(|a| launcher.words().say(a.id()))
        .collect();
    assert_eq!(
        drawn.len(),
        shown.len(),
        "a button is drawn for every action"
    );
    let at = shown
        .iter()
        .position(|w| w == label)
        .expect("a button of that name");
    let [x, y, w, h] = drawn[at];
    launcher.pointer_add(&Pointer {
        at: Some((x + w / 2.0, y + h / 2.0)),
        moved: true,
        clicked: true,
        ..Pointer::default()
    })
}

fn plan(total: u64, free: u64, same_volume: bool) -> Plan {
    Plan {
        names: vec!["g.iso".into()],
        total,
        free: Some(free),
        same_volume,
    }
}

fn asked(plan: Plan) -> Launcher {
    let mut launcher = first();
    launcher.set_checked(Checked::Ask {
        files: vec![PathBuf::from("/x/g.iso")],
        game: "Wipeout Pulse".into(),
        plan,
        notes: Vec::new(),
        teams: Default::default(),
    });
    launcher
}

#[test]
fn the_first_screen_offers_three_buttons_and_each_works_by_keyboard_pad_and_pointer() {
    let launcher = first();
    let words = said(&launcher);
    for label in ["ADD GAME, DLC OR MOD", "OPEN GAMES FOLDER", "QUIT"] {
        assert!(words.iter().any(|w| w == label), "{label} in {words:?}");
    }

    // The pad's cross and the keyboard's Enter are one press.
    let mut k = first();
    press(&mut k, Button::Cross);
    assert!(k.take_pick_request());
    let mut k = first();
    press(&mut k, Button::Down);
    press(&mut k, Button::Start);
    assert_eq!(k.take_folder_request(), Some(PathBuf::from("games")));
    let mut k = first();
    press(&mut k, Button::Up);
    press(&mut k, Button::Cross);
    assert!(k.take_quit(), "up from the first wraps to QUIT");

    // A click or a tap on each.
    let mut p = first();
    click_on(&mut p, "ADD GAME, DLC OR MOD");
    assert!(p.take_pick_request());
    let mut p = first();
    click_on(&mut p, "OPEN GAMES FOLDER");
    assert!(p.take_folder_request().is_some());
    let mut p = first();
    click_on(&mut p, "QUIT");
    assert!(p.take_quit());
}

#[test]
fn escape_quits_from_the_first_screen_and_backs_out_of_every_step() {
    let mut l = first();
    assert!(!l.escape_add(), "nothing to back out of: Escape quits");
    let mut l = asked(plan(10, 100, false));
    assert!(l.escape_add());
    assert!(matches!(l.add.step, Step::Idle));
}

#[test]
fn a_dropped_file_is_taken_for_checking_and_a_refused_one_says_why_and_returns() {
    let dir = oag_testdata::scratch::dir("add-drop");
    let file = dir.join("notes.txt");
    std::fs::write(&file, "hello").unwrap();
    let mut l = first();
    l.dropped(&file);
    let (files, _) = l.take_check_request().expect("the drop is checked");
    assert_eq!(files, std::slice::from_ref(&file));
    assert!(l.take_check_request().is_none(), "once");
    let Verdict::Refused(lines) = verdict(&files, dir.path(), &[], &words(), &Default::default())
    else {
        panic!("a text file is not a game")
    };
    l.set_checked(Checked::Refused(lines));
    let shown = said(&l).join("\n");
    assert!(shown.contains("notes.txt"), "{shown}");
    assert!(
        shown.contains("This file is not a game, DLC or mod OpenAntiGrav can use."),
        "{shown}"
    );
    press(&mut l, Button::Cross);
    assert!(
        said(&l).iter().any(|w| w == "ADD GAME, DLC OR MOD"),
        "OK is back at the first screen"
    );
}

/// HD's update is a folder, and ADD GAME takes files: the folder (alone, or holding the image
/// too), its archives and a Sony update `.pkg` are all refused in words, never half added.
#[test]
fn hds_update_folder_and_files_are_refused_with_the_not_a_game_words() {
    let dir = oag_testdata::scratch::dir("add-hd-update");
    let folder = dir.join("BCES00664");
    std::fs::create_dir_all(folder.join("USRDIR")).unwrap();
    std::fs::write(folder.join("PARAM.SFO"), "x").unwrap();
    let loose = ["data07.psarc", "update-02.50.pkg"].map(|name| dir.join(name));
    for file in &loose {
        std::fs::write(file, "x").unwrap();
    }
    for dropped in [&folder, &dir.path().to_path_buf(), &loose[0], &loose[1]] {
        let Verdict::Refused(lines) = verdict(
            std::slice::from_ref(dropped),
            dir.path(),
            &[],
            &words(),
            &Default::default(),
        ) else {
            panic!("{} is not addable", dropped.display())
        };
        let shown = lines.join("\n");
        assert!(
            shown.contains("This file is not a game, DLC or mod OpenAntiGrav can use."),
            "{}: {shown}",
            dropped.display()
        );
    }
}

#[test]
fn several_drops_in_one_go_are_one_batch() {
    let mut l = first();
    l.dropped(Path::new("/a/base.pkg"));
    l.dropped(Path::new("/a/patch.pkg"));
    assert_eq!(l.take_check_request().unwrap().0.len(), 2);
}

#[test]
fn the_question_says_what_it_costs_and_copy_and_move_each_start_the_copy() {
    let l = asked(plan(26_000_000_000, 100_000_000_000, false));
    let shown = said(&l).join("\n");
    assert!(shown.contains("ADD WIPEOUT PULSE"), "{shown}");
    assert!(
        shown.contains("Space needed: 26.0 GB. Space free: 100.0 GB."),
        "{shown}"
    );
    assert!(shown.contains("COPY, KEEP THE ORIGINAL") && shown.contains("MOVE"));

    for (label, mode) in [
        ("COPY, KEEP THE ORIGINAL", Mode::Copy),
        ("MOVE", Mode::Move),
    ] {
        let mut l = asked(plan(26_000_000_000, 100_000_000_000, false));
        click_on(&mut l, label);
        let CopyRequest {
            files,
            mode: taken,
            game,
            total,
            ..
        } = l.take_copy_request().unwrap();
        assert_eq!(total, 26_000_000_000);
        assert_eq!(
            (files.len(), taken, game.as_str()),
            (1, mode, "Wipeout Pulse")
        );
        assert!(l.take_copy_request().is_none());
    }
}

#[test]
fn without_room_a_copy_is_not_offered_and_a_move_on_the_same_drive_is() {
    let l = asked(plan(26_000_000_000, 1_000_000_000, true));
    let shown = said(&l).join("\n");
    assert!(shown.contains("Not enough free space to copy."), "{shown}");
    assert!(shown.contains("Moving needs no extra space."));
    assert!(!shown.contains("COPY, KEEP THE ORIGINAL"), "{shown}");
    assert!(shown.contains("MOVE"));

    let l = asked(plan(26_000_000_000, 1_000_000_000, false));
    let shown = said(&l).join("\n");
    assert!(
        shown.contains("Not enough free space, even to move."),
        "{shown}"
    );
    assert!(
        !shown.contains("It will no longer be in its old place."),
        "{shown}"
    );
    assert!(
        !shown.contains("COPY, KEEP") && shown.lines().all(|l| l != "MOVE"),
        "{shown}"
    );
    assert!(shown.contains("CANCEL"));
}

#[test]
fn the_copy_shows_progress_and_cancel_asks_it_to_stop() {
    let mut l = asked(plan(10, 100, false));
    click_on(&mut l, "COPY, KEEP THE ORIGINAL");
    l.take_copy_request().unwrap();
    l.set_copy_percent(42);
    let shown = said(&l).join("\n");
    assert!(shown.contains("Copying... 42%"), "{shown}");
    assert!(!l.copy_cancelled());
    click_on(&mut l, "CANCEL");
    assert!(l.copy_cancelled());
    l.finish_add(Added::Cancelled);
    assert_eq!(l.add_title(), "WIPEOUT PULSE", "as while it was copied");
    let shown = said(&l).join("\n");
    assert!(
        shown.contains("Cancelled. Your original file was not changed."),
        "{shown}"
    );
}

#[test]
fn a_finished_add_lists_the_game_and_play_starts_it() {
    let mut l = asked(plan(10, 100, false));
    click_on(&mut l, "COPY, KEEP THE ORIGINAL");
    l.take_copy_request().unwrap();
    let row = Candidate {
        source: "games/g.iso".into(),
        name: "g.iso".into(),
        platform: oag_disc::Platform::Psp,
        serial: None,
        state: State::Playable(oag_pulse::TITLE),
    };
    assert_eq!(
        l.finish_add(Added::Done {
            kind: Kind::Game,
            for_game: None,
            game: "Wipeout Pulse".into(),
            rows: vec![row],
            left_behind: Vec::new(),
            without_update: false,
        }),
        None
    );
    assert_eq!(l.rows().len(), 1);
    assert!(l.notice().is_none());
    let shown = said(&l).join("\n");
    assert!(shown.contains("Wipeout Pulse is ready to play."), "{shown}");
    assert_eq!(click_on(&mut l, "OK"), Some("games/g.iso".into()));
    assert!(!l.add_screen(), "the chooser is the screen now");
}

#[test]
fn a_game_added_without_its_update_says_so_under_the_ready_line() {
    let mut l = asked(plan(10, 100, false));
    click_on(&mut l, "COPY, KEEP THE ORIGINAL");
    l.take_copy_request().unwrap();
    l.finish_add(Added::Done {
        kind: Kind::Game,
        for_game: None,
        game: "Wipeout HD".into(),
        rows: Vec::new(),
        left_behind: Vec::new(),
        without_update: true,
    });
    let shown = said(&l).join("\n");
    assert!(
        shown.contains("Wipeout HD is ready to play.\nThe game was added without its update."),
        "{shown}"
    );
}

#[test]
fn a_move_that_left_the_original_says_the_game_plays_and_names_the_file() {
    let mut l = asked(plan(10, 100, false));
    click_on(&mut l, "COPY, KEEP THE ORIGINAL");
    l.take_copy_request().unwrap();
    l.finish_add(Added::Done {
        kind: Kind::Game,
        for_game: None,
        game: "Wipeout Pulse".into(),
        rows: Vec::new(),
        left_behind: vec!["old/g.iso".into()],
        without_update: false,
    });
    let shown = said(&l).join(" ");
    let shown = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        shown.contains(
            "Wipeout Pulse is ready to play. The original could not be removed: old/g.iso"
        ),
        "{shown}"
    );
}

#[test]
fn a_failed_add_says_the_original_is_unchanged() {
    let mut l = asked(plan(10, 100, false));
    click_on(&mut l, "COPY, KEEP THE ORIGINAL");
    l.take_copy_request().unwrap();
    l.finish_add(Added::Failed("the disk is full".into()));
    assert_eq!(l.add_title(), "WIPEOUT PULSE", "as while it was copied");
    let shown = said(&l).join("\n");
    assert!(
        shown.contains("That did not work: the disk is full. Your original file was not changed."),
        "{shown}"
    );
}

#[test]
fn a_game_with_nothing_in_it_is_refused_in_the_launchers_own_words() {
    use std::io::Write;
    let dir = oag_testdata::scratch::dir("add-vpk");
    let path = dir.join("g.vpk.zip");
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    writer.start_file("sce_sys/param.sfo", options).unwrap();
    writer.write_all(b"not an sfo").unwrap();
    writer.finish().unwrap();
    let Verdict::Refused(lines) = verdict(
        std::slice::from_ref(&path),
        dir.path(),
        &[],
        &words(),
        &Default::default(),
    ) else {
        panic!("a zip with no game in it is not a game")
    };
    assert!(
        !lines.is_empty() && lines.iter().all(|l| l.chars().count() <= 76),
        "{lines:?}"
    );
}

#[test]
fn an_update_package_alone_is_refused_for_want_of_its_game() {
    let dir = oag_testdata::scratch::dir("add-patch");
    let file = dir.join("update.pkg");
    std::fs::write(&file, b"nothing like a package").unwrap();
    let Verdict::Refused(lines) = verdict(&[file], dir.path(), &[], &words(), &Default::default())
    else {
        panic!()
    };
    assert!(!lines.is_empty());
}

#[test]
fn the_pads_back_button_cancels_the_question_and_the_copy() {
    let mut l = asked(plan(10, 100, false));
    let mut input = Input::new();
    input.begin_frame(Button::Circle.bit());
    l.update_add(&mut input, Button::Circle);
    assert!(matches!(l.add.step, Step::Idle));

    let mut l = asked(plan(10, 100, false));
    click_on(&mut l, "COPY, KEEP THE ORIGINAL");
    l.take_copy_request().unwrap();
    let mut input = Input::new();
    input.begin_frame(Button::Circle.bit());
    l.update_add(&mut input, Button::Circle);
    assert!(l.copy_cancelled());
}

#[test]
fn a_start_with_only_refused_files_is_the_first_screen_with_the_reasons_above_its_buttons() {
    let refused = Candidate {
        source: "games/x.iso".into(),
        name: "x.iso".into(),
        platform: oag_disc::Platform::Ps3,
        serial: None,
        state: State::Refused(super::super::package::Refusal::Encrypted),
    };
    let l = Launcher::new(vec![refused]).with_first_screen(PathBuf::from("games"));
    assert!(l.add_screen());
    let shown = said(&l).join("\n");
    assert!(
        shown.contains("x.iso: This PS3 image is encrypted."),
        "{shown}"
    );
    assert!(shown.contains("ADD GAME, DLC OR MOD") && shown.contains("QUIT"));
}

#[test]
fn the_buttons_come_in_order_with_copy_focused_and_move_explained() {
    let l = asked(plan(10, 100, false));
    assert_eq!(l.actions(), [Action::Move, Action::Copy, Action::Cancel]);
    assert_eq!(l.add.focus, 1, "COPY, KEEP THE ORIGINAL first");
    let shown = said(&l);
    let at = |w: &str| shown.iter().position(|s| s == w).unwrap();
    let note = l.note_under(Action::Move, 1.0);
    assert_eq!(
        note.iter()
            .map(|line| line.trim())
            .collect::<Vec<_>>()
            .join(" "),
        "The file moves into OpenAntiGrav's own folder. It will no longer be in its old place."
    );
    assert_eq!(at(&note[0]), at("MOVE") + 1, "the note follows MOVE");
    assert_eq!(at("COPY, KEEP THE ORIGINAL"), at("MOVE") + 1 + note.len());
    // Without room to copy the focus is on CANCEL.
    let l = asked(plan(26_000_000_000, 1_000_000_000, true));
    assert_eq!(l.actions(), [Action::Move, Action::Cancel]);
    assert_eq!(l.add.focus, 1);
}

fn phone() -> Launcher {
    let mut launcher = first();
    launcher.add.phone = true;
    launcher
}

#[test]
fn the_phones_first_screen_has_only_the_add_button_and_no_drop_line() {
    let mut launcher = phone();
    let shown = said(&launcher);
    assert!(
        shown.iter().any(|w| w == "ADD GAME, DLC OR MOD"),
        "{shown:?}"
    );
    for gone in ["OPEN GAMES FOLDER", "QUIT"] {
        assert!(!shown.iter().any(|w| w == gone), "{gone} hidden: {shown:?}");
    }
    assert!(
        !shown.join("\n").to_lowercase().contains("drop"),
        "no drop line on a touch screen: {shown:?}"
    );
    let phone_labels = said(&launcher);
    assert!(phone_labels.len() >= 3, "{phone_labels:?}");
    let sizes: Vec<f32> = launcher
        .draw_add(&Sheet::default())
        .iter()
        .filter_map(|d| match d {
            Draw::Text { scale, .. } => Some(*scale),
            _ => None,
        })
        .skip(HEADER)
        .collect();
    assert!(
        sizes.iter().all(|s| (*s - 1.5).abs() < f32::EPSILON),
        "{sizes:?}"
    );
    let mut by_pad = phone();
    press(&mut by_pad, Button::Cross);
    assert!(by_pad.take_pick_request(), "the pad opens the picker");
    click_on(&mut launcher, "ADD GAME, DLC OR MOD");
    assert!(launcher.take_pick_request(), "a tap opens the picker");
    launcher.set_no_dialog();
    let shown = said(&launcher).join("\n");
    assert!(shown.contains("file picker did not open"), "{shown}");
    assert!(!shown.contains("OPEN GAMES FOLDER"), "{shown}");
}

#[test]
fn a_window_no_file_can_be_dropped_on_offers_no_drop() {
    use std::ptr::NonNull;
    use winit::raw_window_handle::{
        RawDisplayHandle, WaylandDisplayHandle, WindowsDisplayHandle, XlibDisplayHandle,
    };
    let wayland = WaylandDisplayHandle::new(NonNull::dangling());
    assert!(!drops_files(RawDisplayHandle::Wayland(wayland)));
    // XWayland is an X11 display.
    let x11 = XlibDisplayHandle::new(None, 0);
    assert!(drops_files(RawDisplayHandle::Xlib(x11)));
    assert!(drops_files(RawDisplayHandle::Windows(
        WindowsDisplayHandle::new()
    )));

    let mut launcher = first();
    launcher.set_no_drop();
    let shown = said(&launcher).join("\n");
    assert!(!shown.to_lowercase().contains("drop"), "{shown}");
    assert!(shown.contains("OPEN GAMES FOLDER"), "{shown}");
    launcher.set_no_dialog();
    let shown = said(&launcher).join("\n");
    assert!(!shown.to_lowercase().contains("drop"), "{shown}");

    // A chooser that lists a game has no OPEN GAMES FOLDER either.
    let mut chooser = Launcher::new(Vec::new());
    chooser.set_no_drop();
    chooser.set_no_dialog();
    let shown = said(&chooser).join(" ");
    assert!(shown.contains("file picker did not open"), "{shown}");
    assert!(!shown.to_lowercase().contains("drop"), "{shown}");
}

#[test]
fn a_picked_document_is_copied_never_moved() {
    let mut launcher = phone();
    launcher.set_picked_documents(vec![PathBuf::from("cache/picked/g.chd")]);
    assert!(launcher.add.documents);
    launcher.take_check_request().expect("checked like a drop");
    launcher.set_checked(Checked::Ask {
        files: vec![PathBuf::from("cache/picked/g.chd")],
        game: "Wipeout Pulse".into(),
        plan: plan(10, 100, false),
        notes: Vec::new(),
        teams: Default::default(),
    });
    assert_eq!(launcher.actions(), [Action::Copy, Action::Cancel]);
    let shown = said(&launcher).join("\n");
    assert!(!shown.contains("MOVE"), "{shown}");
    assert!(
        shown.contains("Space needed") && shown.contains("Space free"),
        "{shown}"
    );

    // A file picked by the desktop's window still offers it.
    let mut desktop = first();
    desktop.set_picked(vec![PathBuf::from("/x/g.iso")]);
    desktop.set_checked(Checked::Ask {
        files: vec![PathBuf::from("/x/g.iso")],
        game: "Wipeout Pulse".into(),
        plan: plan(10, 100, false),
        notes: Vec::new(),
        teams: Default::default(),
    });
    assert_eq!(
        desktop.actions(),
        [Action::Move, Action::Copy, Action::Cancel]
    );
}

#[test]
fn a_document_that_will_not_open_is_reported_as_a_failure() {
    let mut launcher = phone();
    launcher.set_pick_failed(Trouble::Size);
    let shown = said(&launcher).join(" ");
    let one_line = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        one_line.contains(
            "That did not work: The size of this file is unknown. Your original file was not changed."
        ),
        "{one_line}"
    );
    assert!(!launcher.add.documents);
}

/// Every text of the desktop's first screen and of its question ends inside the screen, in every
/// language, and the note under MOVE ends above the next button.
#[test]
fn the_desktops_screens_fit_the_screen_in_every_language() {
    for language in [None, Some("german"), Some("french"), Some("portuguesebr")] {
        let first = first().with_strings(oag_ui::strings::project_table(language));
        let ask =
            asked(plan(10, 100, false)).with_strings(oag_ui::strings::project_table(language));
        for launcher in [&first, &ask] {
            for draw in launcher.draw_add(&Sheet::default()) {
                if let Some(end) = end(&draw)
                    && let Draw::Text { y, scale, text, .. } = draw
                {
                    assert!(end <= SCREEN.0, "{language:?} {text:?} runs off: {end}");
                    assert!(
                        y + 7.0 * scale <= SCREEN.1,
                        "{language:?} {text:?} is too low"
                    );
                }
            }
        }
        let note = ask.note_under(Action::Move, 1.0);
        let rects = ask.button_rects_at(100.0, 1.0);
        let note_end = rects[0].1[1] + HEIGHT + 3.0 + ROW * note.len() as f32;
        assert!(note.len() > 1 && note_end <= rects[1].1[1] + ROW);
    }
}

/// Every text of a phone's screens, at its larger size, ends inside the 480-unit screen.
#[test]
fn the_phones_screens_fit_the_screen_at_their_larger_size() {
    let fits = |launcher: &Launcher| {
        for draw in launcher.draw_add(&Sheet::default()) {
            if let Some(end) = end(&draw)
                && let Draw::Text { y, scale, text, .. } = draw
            {
                assert!(end <= SCREEN.0, "{text:?} runs off: {end}");
                assert!(y + 7.0 * scale <= SCREEN.1, "{text:?} runs off the bottom");
            }
        }
    };
    let mut launcher = phone();
    fits(&launcher);
    launcher.set_no_dialog();
    fits(&launcher);
    let mut ask = phone();
    ask.set_picked_documents(vec![PathBuf::from("document/g.chd")]);
    ask.take_check_request();
    ask.set_checked(Checked::Ask {
        files: vec![PathBuf::from("document/g.chd")],
        game: "A VERY LONG TITLE OF A WIPEOUT GAME FILE NAME.CHD".into(),
        plan: plan(3_700_000_000, 13_800_000_000, false),
        notes: Vec::new(),
        teams: Default::default(),
    });
    fits(&ask);
    for trouble in [
        Trouble::Open,
        Trouble::Read,
        Trouble::Describe,
        Trouble::Size,
    ] {
        ask.set_pick_failed(trouble);
        fits(&ask);
    }
}

fn row(name: &str) -> Candidate {
    Candidate {
        source: format!("games/{name}"),
        name: name.to_string(),
        platform: oag_disc::Platform::Psp,
        serial: Some("UCUS-98712".to_string()),
        state: State::Playable(oag_pulse::TITLE),
    }
}

fn chooser(cards: bool) -> Launcher {
    let launcher = Launcher::new(vec![row("a.chd"), row("b.chd")]).with_folders(Folders {
        games: PathBuf::from("games"),
        ..Folders::default()
    });
    if cards {
        launcher.with_cards(
            super::super::cards::Words::default(),
            std::collections::BTreeMap::new(),
        )
    } else {
        launcher
    }
}

fn hover(launcher: &mut Launcher, at: (f32, f32), clicked: bool) -> Option<String> {
    launcher.pointer(&Pointer {
        at: Some(at),
        moved: true,
        clicked,
        ..Pointer::default()
    })
}

fn centre(rect: [f32; 4]) -> (f32, f32) {
    (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0)
}

#[test]
fn a_chooser_with_games_offers_the_button_in_the_list_and_in_the_cards() {
    for cards in [false, true] {
        let launcher = chooser(cards);
        let mut out = Vec::new();
        launcher.draw_add_button(&Sheet::default(), &mut out);
        assert!(
            labels(&out).iter().any(|w| w == "ADD GAME, DLC OR MOD"),
            "cards: {cards}"
        );
    }
}

#[test]
fn the_button_sits_under_the_cards_beside_the_footer_and_clear_of_both() {
    let launcher = chooser(true);
    let [x, y, w, h] = launcher.add_button_rect();
    assert!(x + w <= SCREEN.0 && y + h <= SCREEN.1, "on the screen");
    let keys = crate::launcher::hints(&launcher);
    assert!(!keys.is_empty());
    for key in keys {
        assert!(key.rect[0] + key.rect[2] < x, "right of {key:?}");
    }
    for count in 1..=12 {
        for notes in 0..=super::super::cards::MAX_NOTES {
            let cards = super::super::cards::layout(count, notes);
            assert!(
                cards.iter().all(|c| c[1] + c[3] + 12.0 <= y),
                "{count} cards, {notes} notes reach the button"
            );
        }
    }
}

#[test]
fn a_click_on_the_button_opens_the_picker_and_hover_focuses_it() {
    for cards in [false, true] {
        let mut launcher = chooser(cards);
        let at = centre(launcher.add_button_rect());
        let mut moved = Pointer {
            at: Some(at),
            moved: true,
            ..Pointer::default()
        };
        assert!(launcher.pointer(&moved).is_none());
        assert!(
            launcher.add_button_focused(),
            "hover focuses (cards: {cards})"
        );
        assert!(!launcher.take_pick_request());
        moved.clicked = true;
        assert!(
            launcher.pointer(&moved).is_none(),
            "a click never boots a game"
        );
        assert!(launcher.take_pick_request(), "cards: {cards}");
        assert_eq!(launcher.add_page(), Some("launcher-add-picking"));
    }
}

#[test]
fn a_click_on_a_game_boots_it_and_moving_off_the_button_unfocuses_it() {
    let mut launcher = chooser(false);
    let button = centre(launcher.add_button_rect());
    hover(&mut launcher, button, false);
    assert!(launcher.add_button_focused());
    let row = launcher.page_top(true) + 2.0;
    hover(&mut launcher, (200.0, row), false);
    assert!(!launcher.add_button_focused());
    let picked = hover(&mut launcher, (200.0, row), true);
    assert_eq!(picked.as_deref(), Some("games/a.chd"));
}

#[test]
fn keys_and_pad_reach_the_button_past_the_last_game_and_press_it() {
    for cards in [false, true] {
        let mut launcher = chooser(cards);
        let mut input = Input::new();
        let mut press_one = |launcher: &mut Launcher, button: Button| {
            input.begin_frame(0);
            input.begin_frame(button.bit());
            launcher.update(&mut input, Button::Circle)
        };
        if cards {
            // Two cards on one row: down has no card below it.
            press_one(&mut launcher, Button::Down);
        } else {
            press_one(&mut launcher, Button::Down);
            assert!(!launcher.add_button_focused(), "a game is below the first");
            press_one(&mut launcher, Button::Down);
        }
        assert!(launcher.add_button_focused(), "cards: {cards}");
        assert!(
            press_one(&mut launcher, Button::Cross).is_none(),
            "X never boots a game"
        );
        assert!(launcher.take_pick_request(), "cards: {cards}");
        launcher.set_picked(Vec::new());
        press_one(&mut launcher, Button::Up);
        assert!(!launcher.add_button_focused(), "up goes back to the games");
    }
}

#[test]
fn the_button_is_not_offered_where_the_add_screen_or_a_notice_is() {
    assert!(!first().shows_add_button(), "the first screen has its own");
    assert!(!Launcher::not_found(vec!["x".into()]).shows_add_button());
    let mut asking = chooser(false);
    assert!(asking.reach_add_button(), "the chooser offers it");
    let label = asking.add_button_focus().expect("focused");
    asking.dropped(Path::new("x.txt"));
    asking.take_check_request();
    assert_eq!(
        asking.add_button_focus(),
        None,
        "the add flow is the screen"
    );
    assert!(
        !crate::launcher::draw_list(&asking)
            .iter()
            .any(|draw| matches!(draw, Draw::Text { text, .. } if *text == label))
    );
}

#[test]
fn a_drop_on_a_chooser_with_games_is_judged_against_the_folders_it_was_given() {
    let launcher = chooser(false).with_folders(Folders {
        games: PathBuf::from("g"),
        dlc: PathBuf::from("d"),
        dlc_cache: PathBuf::new(),
        mods: PathBuf::from("m"),
        skins: PathBuf::new(),
    });
    assert_eq!(launcher.folders().dlc, PathBuf::from("d"));
    assert_eq!(launcher.games_folder(), Path::new("g"));
    assert!(
        launcher
            .installed_games()
            .iter()
            .all(|g| g == oag_pulse::TITLE.name)
    );
}

#[test]
fn a_chooser_whose_file_window_will_not_open_says_so_where_a_player_reads_it() {
    let mut launcher = chooser(false);
    launcher.set_no_dialog();
    assert_eq!(launcher.add_page(), Some("launcher-add-report"));
    let shown = said(&launcher).join("\n");
    assert!(
        shown.contains("OAG_ADD_NO_DIALOG_DROP") || shown.contains("Drop the file"),
        "{shown}"
    );
    press(&mut launcher, Button::Cross);
    assert_eq!(launcher.add_page(), None, "OK is back at the chooser");
    assert!(launcher.shows_add_button());
}

#[test]
fn the_focused_button_is_what_a_script_reads() {
    let mut launcher = chooser(false);
    assert_eq!(launcher.add_button_focus(), None);
    assert!(launcher.reach_add_button());
    assert_eq!(
        launcher.add_button_focus().as_deref(),
        Some("ADD GAME, DLC OR MOD")
    );
}

/// The copy of a picked document, running, and asking about what it found in it.
fn confirming() -> Launcher {
    let mut l = phone();
    l.set_picked_documents(vec![PathBuf::from("document/m.zip")]);
    l.take_check_request().unwrap();
    l.set_checked(Checked::Ask {
        files: vec![PathBuf::from("document/m.zip")],
        game: "m".into(),
        plan: plan(10, 100, false),
        notes: Vec::new(),
        teams: Default::default(),
    });
    click_on(&mut l, "COPY, KEEP THE ORIGINAL");
    l.take_copy_request().unwrap();
    l.set_confirm("Example Mod".into(), vec!["This is a mod.".into()]);
    l
}

#[test]
fn what_a_picked_document_turned_out_to_be_is_asked_with_a_confirm_and_cancel() {
    let l = confirming();
    assert_eq!(l.add_page(), Some("launcher-add-confirm"));
    assert_eq!(l.actions(), [Action::Confirm, Action::Cancel]);
    let shown = said(&l).join("\n");
    assert!(shown.contains("ADD EXAMPLE MOD"), "{shown}");
    assert!(shown.contains("This is a mod."), "{shown}");
    assert!(shown.contains("OK") && shown.contains("CANCEL"), "{shown}");
}

#[test]
fn confirming_answers_yes_once_and_the_copy_goes_on() {
    let mut l = confirming();
    click_on(&mut l, "OK");
    assert_eq!(l.take_confirm_answer(), Some(true));
    assert_eq!(l.take_confirm_answer(), None);
    assert_eq!(l.add_page(), Some("launcher-add-working"));
    assert!(!l.copy_cancelled());
}

#[test]
fn cancel_back_and_a_lost_window_each_answer_no_and_stop_the_copy() {
    for how in 0..3 {
        let mut l = confirming();
        match how {
            0 => {
                click_on(&mut l, "CANCEL");
            }
            1 => assert!(l.escape_add()),
            _ => l.window_lost(),
        }
        assert_eq!(l.take_confirm_answer(), Some(false), "way {how}");
        assert!(l.copy_cancelled(), "way {how}");
    }
}

#[test]
fn a_question_that_comes_after_cancel_is_not_shown() {
    let mut l = confirming();
    l.escape_add();
    l.take_confirm_answer();
    l.set_confirm("Late".into(), Vec::new());
    assert_eq!(l.add_page(), Some("launcher-add-working"));
}
