//! The cursor and the draw list, with candidates built by hand.
//!
//! [`super::survey`] itself needs real disc images and is exercised by
//! `crates/game/tests/launcher_ground_truth.rs`; everything here is the logic
//! over whatever that returns.

mod cards_screen;
mod look;
mod package_screen;
mod steam_screen;

use super::*;
use oag_display::space::SCREEN;
use oag_ui::frontend::Align;
use oag_ui_screens::shell::launcher::page::{LEFT, RIGHT};
use oag_ui_screens::shell::launcher::{
    Build, NAME_COLUMN, ROW, TITLE_COLUMN, UNAVAILABLE, build_label, hint_entries, row_at,
};

/// Where the list's first row stands at 16:9.
const FIRST_ROW: f32 = 74.0;

fn playable(name: &str) -> Candidate {
    Candidate {
        source: format!("data/images/{name}"),
        name: name.to_string(),
        platform: Platform::Psp,
        serial: Some("UCUS-98712".to_string()),
        state: State::Playable(oag_pulse::TITLE),
    }
}

fn broken(name: &str) -> Candidate {
    Candidate {
        source: format!("data/images/{name}"),
        name: name.to_string(),
        platform: Platform::Ps3,
        serial: Some("BCES-00664".to_string()),
        state: State::Unavailable(why_not()),
    }
}

fn press(input: &mut Input, button: Button) {
    input.begin_frame(button.bit());
}

#[test]
fn the_cursor_starts_on_the_first_playable_row() {
    let launcher = Launcher::new(vec![broken("enc.iso"), playable("a.chd")]);
    assert_eq!(launcher.cursor(), 1);
    assert_eq!(launcher.pick().unwrap(), "data/images/a.chd");
}

#[test]
fn a_row_that_will_not_open_is_stepped_over() {
    let mut launcher = Launcher::new(vec![
        playable("a.chd"),
        broken("enc.iso"),
        playable("b.chd"),
    ]);
    assert_eq!(launcher.cursor(), 0);

    let mut input = Input::new();
    press(&mut input, Button::Down);
    assert!(launcher.update(&mut input, Button::Circle).is_none());
    assert_eq!(launcher.cursor(), 2, "the broken row is not landed on");
}

#[test]
fn the_cursor_wraps_in_both_directions() {
    let mut launcher = Launcher::new(vec![playable("a.chd"), playable("b.chd")]);
    let mut input = Input::new();

    press(&mut input, Button::Up);
    launcher.update(&mut input, Button::Circle);
    assert_eq!(launcher.cursor(), 1);

    // Past the last game is the ADD button; down again is the first game.
    press(&mut input, Button::Down);
    launcher.update(&mut input, Button::Circle);
    assert!(launcher.add_button_focused());
    assert_eq!(launcher.cursor(), 1);
    input.begin_frame(0);
    press(&mut input, Button::Down);
    launcher.update(&mut input, Button::Circle);
    assert!(!launcher.add_button_focused());
    assert_eq!(launcher.cursor(), 0);
}

/// A folder of nothing but encrypted images is a real state, and it must not
/// spin: `step` has nowhere to go and `pick` has nothing to hand back.
#[test]
fn a_list_with_nothing_playable_neither_moves_nor_picks() {
    let mut launcher = Launcher::new(vec![broken("one.iso"), broken("two.iso")]);
    let mut input = Input::new();

    press(&mut input, Button::Down);
    assert!(launcher.update(&mut input, Button::Circle).is_none());
    assert_eq!(launcher.cursor(), 0);
    assert!(!launcher.has_playable());
    assert!(launcher.pick().is_none());
}

#[test]
fn confirming_returns_the_source_under_the_cursor() {
    let mut launcher = Launcher::new(vec![playable("a.chd"), playable("b.chd")]);
    let mut input = Input::new();

    press(&mut input, Button::Down);
    launcher.update(&mut input, Button::Circle);
    press(&mut input, Button::Cross);
    assert_eq!(
        launcher.update(&mut input, Button::Circle).unwrap(),
        "data/images/b.chd"
    );
}

/// START confirms as well as CROSS, the way it does everywhere else in the
/// front end.
#[test]
fn start_confirms_too() {
    let mut launcher = Launcher::new(vec![playable("a.chd")]);
    let mut input = Input::new();

    press(&mut input, Button::Start);
    assert_eq!(
        launcher.update(&mut input, Button::Circle).unwrap(),
        "data/images/a.chd"
    );
}

/// A held key must not walk the list: the press is consumed on the frame it
/// arrives and the next frame sees no edge.
#[test]
fn a_held_button_moves_once() {
    let mut launcher = Launcher::new(vec![
        playable("a.chd"),
        playable("b.chd"),
        playable("c.chd"),
    ]);
    let mut input = Input::new();

    press(&mut input, Button::Down);
    launcher.update(&mut input, Button::Circle);
    assert_eq!(launcher.cursor(), 1);

    // Same mask again: held, not pressed.
    input.begin_frame(Button::Down.bit());
    launcher.update(&mut input, Button::Circle);
    assert_eq!(launcher.cursor(), 1);
}

#[test]
fn a_row_reads_as_its_title_platform_and_serial() {
    let row = playable("pulse-psp-usa.chd");
    assert_eq!(row.title(), "Wipeout Pulse");
    assert_eq!(row.provenance(), "PSP UCUS-98712");

    // Nothing invented for a source that reports nothing.
    let quiet = Candidate {
        platform: Platform::Unknown,
        serial: None,
        ..playable("mine.chd")
    };
    assert_eq!(quiet.provenance(), "unknown");
}

#[test]
fn the_draw_list_has_a_line_for_every_row() {
    let launcher = Launcher::new(vec![playable("a.chd"), broken("enc.iso")]);
    let list = draw_list(&launcher);

    let texts: Vec<&str> = list
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();

    assert!(texts.contains(&"Wipeout Pulse"));
    assert!(texts.contains(&"a.chd"));
    assert!(texts.contains(&"enc.iso"));
    assert!(texts.contains(&UNAVAILABLE));
    assert!(
        texts.iter().any(|line| line.contains("no archives")),
        "the reason a row will not open is on screen: {texts:?}"
    );
}

/// The keys are drawn whether or not anything is wrong.
#[test]
fn the_key_hint_is_always_drawn() {
    for rows in [vec![playable("a.chd")], vec![broken("enc.iso")]] {
        let launcher = Launcher::new(rows);
        let list = draw_list(&launcher);
        assert!(
            list.iter().any(|draw| matches!(
                draw,
                Draw::Text { text, .. } if *text == oag_ui::hints::line_text(&hint_entries(launcher.words()))
            )),
            "no hint drawn"
        );
    }
}

/// **The check that caught a line running off the right edge.** Every string
/// this screen draws is measured in the face it is actually drawn in - the
/// engine's own 5x7 set, since there is no disc here to take one from - against
/// the grid it is drawn in. A sentence too long to fit tells a player less than
/// a shorter one that does.
#[test]
fn every_line_fits_on_screen() {
    let launcher = Launcher::new(vec![
        playable("pulse-psp-usa.chd"),
        broken("hdfury-ps3-eu.iso"),
        playable("hdfury-ps3-eu-dec.iso"),
    ]);
    let atlas = oag_ui::font::Atlas::build();

    for draw in draw_list(&launcher) {
        let Draw::Text {
            x,
            scale,
            align,
            text,
            ..
        } = draw
        else {
            continue;
        };
        let width = oag_ui::font::measure(&atlas, &text) * scale;
        // `x` anchors the edge alignment names, not always the left one - the
        // build at the top right is drawn `Align::Right`, so its `x`
        // is where the text *ends*, and the risk this test exists to catch
        // for that row is running off the left edge instead.
        let (left, right) = match align {
            Align::Left => (x, x + width),
            Align::Centre => (x - width / 2.0, x + width / 2.0),
            Align::Right => (x - width, x),
        };
        assert!(right <= RIGHT, "{text:?} ends at {right}, past {}", RIGHT);
        assert!(left >= 0.0, "{text:?} starts at {left}, off the left edge");
    }
}

/// **The check that caught Omega's title column overlapping the platform
/// column next to it.** `every_line_fits_on_screen` only catches a line
/// running off the *screen's* right edge; a row's title is free to run into
/// its own neighbour column and that test would not see it, which is
/// exactly what `oag_omega::TITLE.name` did against a `TITLE_COLUMN` sized
/// for `oag_hd::TITLE.name`'s ten characters. This measures every row
/// against the columns [`draw_list`] actually places them in.
#[test]
fn title_and_provenance_columns_do_not_overlap_their_neighbour() {
    let launcher = Launcher::new(vec![
        Candidate {
            source: "data/extracted/ps4".to_string(),
            name: "ps4".to_string(),
            platform: Platform::Unknown,
            serial: None,
            state: State::Playable(oag_omega::TITLE),
        },
        playable("hdfury-ps3-eu-dec.iso"),
    ]);
    let atlas = oag_ui::font::Atlas::build();

    for row in launcher.rows() {
        let title_width = oag_ui::font::measure(&atlas, row.title());
        assert!(
            LEFT + title_width <= TITLE_COLUMN,
            "{:?} ends at {}, past the provenance column at {TITLE_COLUMN}",
            row.title(),
            LEFT + title_width
        );

        let provenance = row.provenance();
        let provenance_width = oag_ui::font::measure(&atlas, &provenance);
        assert!(
            TITLE_COLUMN + provenance_width <= NAME_COLUMN,
            "{provenance:?} ends at {}, past the name column at {NAME_COLUMN}",
            TITLE_COLUMN + provenance_width
        );
    }
}

/// Rows and their notes must not overlap, whatever the list holds.
#[test]
fn the_notes_sit_below_the_last_row() {
    let launcher = Launcher::new(vec![
        playable("a.chd"),
        broken("one.iso"),
        broken("two.iso"),
    ]);
    let last_row = FIRST_ROW + (launcher.rows().len() as f32 - 1.0) * ROW;

    let notes: Vec<f32> = draw_list(&launcher)
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { y, text, .. } if text.contains("no archives") => Some(*y),
            _ => None,
        })
        .collect();

    assert_eq!(notes.len(), 2, "one note per unavailable row");
    for y in notes {
        assert!(y > last_row, "a note at {y} overlaps the row at {last_row}");
    }
}

/// Where each row's file name is drawn, in row order - the name, because
/// two images of one title share a title.
fn drawn_row_pens(launcher: &Launcher) -> Vec<(f32, f32)> {
    let list = draw_list(launcher);
    launcher
        .rows()
        .iter()
        .map(|row| {
            list.iter()
                .find_map(|draw| match draw {
                    Draw::Text { x, y, text, .. } if *text == row.name && *x == NAME_COLUMN => {
                        Some((*x, *y))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{} is drawn", row.name))
        })
        .collect()
}

fn click_at(at: (f32, f32)) -> oag_ui::pointer::Pointer {
    oag_ui::pointer::Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Default::default()
    }
}

/// The drift guard: every drawn row is under its own pen, and a click on
/// a playable one picks it while a click on a broken one is nothing.
#[test]
fn a_click_on_a_drawn_row_picks_it_unless_it_will_not_open() {
    let mut launcher = Launcher::new(vec![
        playable("a.chd"),
        broken("enc.iso"),
        playable("b.chd"),
    ]);
    let pens = drawn_row_pens(&launcher);
    for (index, pen) in pens.iter().enumerate() {
        assert_eq!(
            row_at((pen.0 + 2.0, pen.1 - FIRST_ROW + 2.0), 3),
            Some(index)
        );
    }
    assert_eq!(
        launcher.pointer(&click_at((pens[2].0 + 2.0, pens[2].1 + 2.0))),
        Some("data/images/b.chd".to_string())
    );
    assert_eq!(launcher.cursor(), 2);
    assert_eq!(
        launcher.pointer(&click_at((pens[1].0 + 2.0, pens[1].1 + 2.0))),
        None
    );
    assert_eq!(launcher.cursor(), 2, "a broken row is not a target");
    assert_eq!(launcher.pointer(&click_at((pens[0].0, 10.0))), None);
}

#[test]
fn hovering_a_row_moves_the_cursor_and_the_wheel_steps_it() {
    let mut launcher = Launcher::new(vec![playable("a.chd"), playable("b.chd")]);
    // A window taller than the grid: the rows and their targets follow the title up.
    let at_16_9 = drawn_row_pens(&launcher);
    launcher.set_stage(44.0, 0.0, true);
    let pens = drawn_row_pens(&launcher);
    assert!(pens[1].1 < at_16_9[1].1);
    let hover = oag_ui::pointer::Pointer {
        at: Some((pens[1].0 + 2.0, pens[1].1 + 2.0)),
        moved: true,
        ..Default::default()
    };
    assert_eq!(launcher.pointer(&hover), None);
    assert_eq!(launcher.cursor(), 1);
    let wheel = oag_ui::pointer::Pointer {
        scroll: 1,
        ..Default::default()
    };
    assert_eq!(launcher.pointer(&wheel), None);
    assert_eq!(
        launcher.cursor(),
        0,
        "the wheel steps like the d-pad, wrapping"
    );
}

fn encrypted(name: &str) -> Candidate {
    Candidate {
        state: State::Refused(package::Refusal::Encrypted),
        ..broken(name)
    }
}

/// The approved refusal, word for word, as the string table and the direct-boot
/// error both say it.
const REFUSAL: &str = "This PS3 image is encrypted. OpenAntiGrav needs a decrypted image or \
                       extracted game folder from your own disc.";

/// An encrypted image is a row the cursor skips and nothing picks, and it is
/// refused by name: a click or ENTER does nothing but the text is on screen.
#[test]
fn an_encrypted_row_is_refused_by_name_and_never_picked() {
    let mut l = Launcher::new(vec![playable("a.chd"), encrypted("enc.iso")]);
    assert!(!l.rows()[1].is_selectable());
    assert!(!l.rows()[1].is_playable());
    assert_eq!(l.rows()[1].title(), UNAVAILABLE);
    let at = (SCREEN.0 / 2.0, FIRST_ROW + ROW + 4.0);
    let click = oag_ui::pointer::Pointer {
        at: Some(at),
        moved: true,
        clicked: true,
        ..Default::default()
    };
    assert_eq!(
        l.pointer(&click),
        None,
        "a click on a refused row picks nothing"
    );
    assert_eq!(l.cursor(), 0, "the cursor never lands on the refused row");

    let only = Launcher::new(vec![encrypted("enc.iso")]);
    assert_eq!(only.pick(), None);
    let mut input = Input::new();
    press(&mut input, Button::Cross);
    let mut only = only;
    assert_eq!(only.update(&mut input, Button::Circle), None);
}

#[test]
fn the_refusal_text_is_on_screen_and_fits_it() {
    let atlas = oag_ui::font::Atlas::build();
    let launcher = Launcher::new(vec![encrypted("enc.iso")]);
    let mut drawn = Vec::new();
    for draw in draw_list(&launcher) {
        if let Draw::Text { x, text, .. } = draw
            && x == LEFT
        {
            assert!(
                x + oag_ui::font::measure(&atlas, &text) <= RIGHT,
                "{text:?} runs off the screen"
            );
            drawn.push(text);
        }
    }
    let said = drawn
        .iter()
        .skip_while(|line| !line.starts_with("enc.iso:"))
        .map(|line| line.trim_start().trim_start_matches("enc.iso:").trim())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(said.starts_with(REFUSAL), "{said:?}");
}

#[test]
fn the_refusal_text_is_the_string_tables_and_the_direct_boot_errors() {
    let table = oag_ui::strings::project_table(None);
    assert_eq!(table.get("OAG_LAUNCHER_ENCRYPTED"), Some(REFUSAL));
    let error = oag_assets::Error::EncryptedDisc {
        looked_in: "x.iso".into(),
    };
    assert_eq!(error.to_string(), REFUSAL);
}

/// The desktop not-found screen names the folder and fits the screen, even for
/// a home folder far longer than the screen is wide.
#[test]
fn the_desktop_not_found_screen_names_its_folder_and_fits() {
    let atlas = oag_ui::font::Atlas::build();
    let long = format!(
        "C:\\Users\\{}\\AppData\\Roaming\\oag\\images",
        "W".repeat(90)
    );
    for folder in ["/home/kid/.local/share/oag/images", long.as_str()] {
        let launcher = Launcher::not_found(not_found_notice_desktop(folder));
        assert!(launcher.pick().is_none());
        let folder = folder.replace('\\', "/");
        let folder = folder.as_str();
        let mut named = false;
        for draw in draw_list(&launcher) {
            if let Draw::Text {
                x,
                scale,
                align,
                text,
                ..
            } = draw
            {
                let width = oag_ui::font::measure(&atlas, &text) * scale;
                let end = if align == Align::Right { x } else { x + width };
                assert!(end <= RIGHT, "{text:?} runs off the screen");
                named |= text.trim() == folder
                    || (text.trim().starts_with("...") && folder.ends_with(&text.trim()[3..]));
            }
        }
        assert!(named, "the folder is spelled out for {folder}");
    }
}

#[test]
fn hovering_a_file_says_it_will_be_used() {
    let mut l = Launcher::new(vec![broken("x.iso")]);
    let says = |l: &Launcher| {
        draw_list(l)
            .iter()
            .any(|d| matches!(d, Draw::Text { text, .. } if text == "Drop the file to add it."))
    };
    assert!(!says(&l));
    l.set_hovering(true);
    assert!(says(&l));
    l.set_hovering(false);
    assert!(!says(&l));
}

/// A build that is no release says its commit, with the commit's date when it has one; a release
/// says its version, or its commit under the pointer.
#[test]
fn the_corner_names_the_build() {
    for (release, date, hovered, says) in [
        ("", "", false, "abc1234"),
        ("", "2026-12-24", false, "abc1234 2026-12-24"),
        ("", "2026-12-24", true, "abc1234 2026-12-24"),
        ("0.6.0", "2026-12-31", false, "0.6.0"),
        ("0.6.0", "2026-12-31", true, "abc1234"),
        ("0.6.0-rc.1", "", false, "0.6.0-rc.1"),
    ] {
        assert_eq!(
            build_label(
                Build {
                    release,
                    hash: "abc1234",
                    date,
                },
                hovered,
            ),
            says
        );
    }
}

fn of(name: &str, title: &'static oag_title::Title) -> Candidate {
    Candidate {
        state: State::Playable(title),
        ..playable(name)
    }
}

/// The contrails are lent from HD's row when it is mounted, else from the first title that carries
/// them (2048, Omega); Pulse and Pure carry none and are never lenders.
#[test]
fn the_wingtip_contrails_lender_is_a_title_that_carries_them() {
    let rows = vec![
        of("pulse.chd", oag_pulse::TITLE),
        of("2048", oag_2048::TITLE),
        of("hd.iso", oag_hd::TITLE),
    ];
    assert_eq!(wingtip_lender(&rows).unwrap().name, "hd.iso");
    assert_eq!(wingtip_lender(&rows[..2]).unwrap().name, "2048");
    assert!(wingtip_lender(&rows[..1]).is_none());
    assert_eq!(
        wingtip_contrails_from(false, &rows),
        oag_raceplay::WingtipContrails::Off
    );
    assert_eq!(
        wingtip_contrails_from(true, &rows),
        oag_raceplay::WingtipContrails::On {
            lender: Some("data/images/hd.iso".to_string())
        }
    );
}

/// `ENTER OR X START` is the cross and `ESCAPE QUIT` the Escape key, each under the words the
/// footer draws: fails if the hint list and the line drawn stop sharing one layout.
#[test]
fn the_list_footer_names_the_cross_and_escape_where_it_draws_them() {
    use oag_ui::hints::Press;
    let launcher = Launcher::new(vec![playable("a.chd")]);
    let hints = hints(&launcher);
    let presses: Vec<_> = hints.iter().map(|hint| hint.press).collect();
    assert_eq!(presses, [Press::Button(Button::Cross), Press::Escape]);
    let line = oag_ui::hints::line_text(&hint_entries(launcher.words()));
    let scale = draw_list(&launcher)
        .iter()
        .find_map(|draw| match draw {
            Draw::Text { text, scale, .. } if *text == line => Some(*scale),
            _ => None,
        })
        .expect("the footer is drawn");
    let at = |text: &str| oag_ui::font::measure(oag_ui::font::builtin(), text) * scale;
    let start = line.find("ENTER").unwrap();
    assert!((hints[0].rect[0] - (SCREEN.0 - RIGHT + at(&line[..start]))).abs() < 0.01);
    assert!((hints[0].rect[2] - at("ENTER OR X START")).abs() < 0.01);
    let quit = line.find("ESCAPE").unwrap();
    assert!((hints[1].rect[0] - (SCREEN.0 - RIGHT + at(&line[..quit]))).abs() < 0.01);
    let middle = |rect: [f32; 4]| (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
    assert_eq!(
        oag_ui::hints::hit(&hints, middle(hints[1].rect)),
        Some(Press::Escape)
    );
}

/// The chooser with nothing to choose from has no footer, so it has no hints.
#[test]
fn a_chooser_with_no_images_has_no_hints() {
    assert!(hints(&Launcher::not_found(vec!["none".to_string()])).is_empty());
}
