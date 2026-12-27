//! What holds for the look of every launcher screen at once: its colours are the theme's, its
//! text fits, and its title is there (`docs/ui/launcher.md`, "The look").

use std::collections::BTreeMap;
use std::path::PathBuf;

use oag_disc::Platform;
use oag_display::space::SCREEN;
use oag_hud::sprite::Sheet;
use oag_install::Plan;
use oag_texture::replacer::Image;
use oag_ui::frontend::{Align, Draw};
use oag_ui::language::StringTable;
use oag_ui_screens::shell::launcher::art::{self, Art};
use oag_ui_screens::shell::launcher::package::Refusal;
use oag_ui_screens::shell::launcher::theme::{Rgba, Theme, rgb};
use oag_ui_screens::shell::launcher::{Candidate, Chooser, State, cards, steam};

use crate::launcher::add::{Added, Checked, Kind, SkinGame, Unteamed};
use crate::launcher::{Launcher, draw, not_found_notice_desktop};

/// Pixels a grid unit in these tests' sheet: the fewest at which text is set at the size the
/// desktop and a phone show it at.
const PIXELS: f32 = 2.0;

/// Colours no launcher drawing would hold by itself, each field its own.
const LOUD: Theme = Theme {
    background: rgb(0x01f101),
    text: rgb(0xf10102),
    quiet_text: rgb(0xf10203),
    error: rgb(0xf10304),
    disabled: rgb(0xf10405),
    line: rgb(0x0101f6),
    track: rgb(0x0102f7),
    button: rgb(0x0103f8),
    button_text: rgb(0xf10509),
    focus: rgb(0x0104fa),
    focus_text: rgb(0xf1060b),
    tints: [rgb(0xf1f10c), rgb(0xf1f20d), rgb(0xf1f30e), rgb(0xf1f40f)],
    print: rgb(0x01f110),
    picture_back: rgb(0x01f211),
    picture_dim: rgb(0x01f312),
    shade: [0.01, 0.95, 0.07, 0.75],
    shade_text: rgb(0xf10713),
};

fn colours(theme: &Theme) -> Vec<Rgba> {
    // Every field by name, so a new one has to be listed.
    let Theme {
        background,
        text,
        quiet_text,
        error,
        disabled,
        line,
        track,
        button,
        button_text,
        focus,
        focus_text,
        tints,
        print,
        picture_back,
        picture_dim,
        shade,
        shade_text,
    } = *theme;
    let mut all = vec![
        background,
        text,
        quiet_text,
        error,
        disabled,
        line,
        track,
        button,
        button_text,
        focus,
        focus_text,
        print,
        picture_back,
        picture_dim,
        shade,
        shade_text,
    ];
    all.extend(tints);
    all
}

const LIBRARY: [(&str, &oag_title::Title, Platform); 5] = [
    ("pure.chd", oag_pure::TITLE, Platform::Psp),
    ("pulse.chd", oag_pulse::TITLE, Platform::Psp),
    ("pulse-usa.chd", oag_pulse::TITLE, Platform::Psp),
    ("pulse-ps2.chd", oag_pulse::TITLE, Platform::Ps2),
    ("hd.iso", oag_hd::TITLE, Platform::Ps3),
];

fn library() -> Vec<Candidate> {
    LIBRARY
        .iter()
        .map(|&(name, title, platform)| Candidate {
            source: name.into(),
            name: name.into(),
            platform,
            serial: Some(format!("UCES-{:05}", name.len())),
            state: State::Playable(title),
        })
        .collect()
}

fn refused(name: &str, refusal: Refusal) -> Candidate {
    Candidate {
        source: name.into(),
        name: name.into(),
        platform: Platform::Unknown,
        serial: None,
        state: State::Refused(refusal),
    }
}

/// The library's pictures with the title's lettering, as the art worker packs them.
fn sheet() -> Sheet {
    let picture = |width, height| Image {
        width,
        height,
        rgba: vec![200; (width * height * 4) as usize],
    };
    let art = LIBRARY.iter().map(|(name, _, platform)| Art {
        source: (*name).into(),
        name: "pic1",
        picture: picture(480, 272),
        logo: (*platform == Platform::Ps3).then(|| picture(320, 176)),
    });
    art::build(art, LIBRARY.len(), true, PIXELS).sheet
}

/// `launcher` once it has settled in a window with `extra` rows above and below the grid and
/// `side` columns beside it.
fn settled(mut launcher: Launcher, (extra, side): (f32, f32)) -> Launcher {
    let chooser = std::mem::replace(&mut launcher.chooser, Chooser::new(Vec::new()));
    launcher.chooser = chooser.with_art_pixels(PIXELS);
    for (name, _, _) in LIBRARY {
        launcher.set_picture(name, "pic1");
    }
    launcher.set_stage(extra, side, true);
    for _ in 0..120 {
        launcher.tick_clock();
    }
    launcher
}

fn plan(free: u64) -> Plan {
    Plan {
        names: vec!["g.iso".into()],
        total: 26_000_000_000,
        free: Some(free),
        same_volume: true,
    }
}

fn ask(free: u64, notes: Vec<String>) -> Checked {
    Checked::Ask {
        files: vec![PathBuf::from("/x/g.iso")],
        game: "Wipeout Omega Collection".into(),
        plan: plan(free),
        notes,
        teams: Default::default(),
    }
}

fn skin(games: usize) -> Checked {
    let teams = [
        "AG Systems",
        "Auricom",
        "EG-X",
        "FEISAR",
        "Goteki 45",
        "Harimau",
        "Icaras",
        "Mirage",
        "Piranha",
        "Qirex",
        "Triakis",
        "Assegai",
    ];
    let game = |name| SkinGame {
        name,
        folder: "f",
        teams: teams.map(|t| (t.to_string(), t.to_string())).to_vec(),
    };
    Checked::Teams {
        files: Vec::new(),
        pictures: vec![Unteamed {
            file: "night-run.png".into(),
            name: "night-run".into(),
            games: ["Wipeout Pulse", "Wipeout Pure"].map(game)[..games].to_vec(),
        }],
    }
}

/// A file name longer than any title holds.
const LONG: &str = "Wipeout_Pulse_(Europe)_(En,Fr,De,Es,It)_[UCES-00465]_backup_copy.iso";

/// The add flow's screens, on a phone or not, each with its name.
fn add_screens(table: &StringTable, phone: bool) -> Vec<(&'static str, Launcher)> {
    let first = || {
        let mut launcher =
            Launcher::first_screen(PathBuf::from("games")).with_strings(table.clone());
        launcher.set_phone(phone);
        launcher
    };
    let checked = |checked| {
        let mut launcher = first();
        if phone {
            // A phone's file is always a picked document, so MOVE is not offered.
            launcher.set_picked_documents(vec![PathBuf::from("document/g.iso")]);
            launcher.take_check_request();
        }
        launcher.set_checked(checked);
        launcher
    };
    let working = || {
        let mut launcher = checked(ask(100_000_000_000, Vec::new()));
        let mut input = oag_gameplay::input::Input::new();
        input.begin_frame(oag_gameplay::input::Button::Cross.bit());
        launcher.update(&mut input, oag_gameplay::input::Button::Circle);
        launcher.take_copy_request().expect("COPY has the focus");
        launcher.set_copy_percent(42);
        launcher
    };
    let ended = |added| {
        let mut launcher = working();
        launcher.finish_add(added);
        launcher
    };
    let done = |kind, game: &str| Added::Done {
        kind,
        game: game.into(),
        rows: Vec::new(),
        for_game: Some("Wipeout Pulse"),
        left_behind: Vec::new(),
        without_update: matches!(kind, Kind::Game),
    };
    let mut confirm = working();
    confirm.set_confirm(
        "Neon Trails".into(),
        vec![table_says(table, "OAG_ADD_KIND_MOD_CODE")],
    );
    let mut checking = first();
    checking.dropped(std::path::Path::new("x.iso"));
    checking.take_check_request();
    let mut no_window = first();
    no_window.set_no_dialog();
    let mut hovering = first();
    hovering.set_hovering(true);
    let not_a_game = |name: &str| {
        Checked::Refused(vec![
            format!("{name}:"),
            table_says(table, "OAG_ADD_NOT_A_GAME"),
        ])
    };
    let mut screens = vec![
        ("no game", first()),
        ("no file window", no_window),
        ("a file over the window", hovering),
        ("checking", checking),
        ("move or copy", checked(ask(100_000_000_000, Vec::new()))),
        ("no room", checked(ask(1_000_000_000, Vec::new()))),
        ("copying", working()),
        ("a mod", confirm),
        ("which game", checked(skin(2))),
        ("which team", checked(skin(1))),
        ("refused", checked(not_a_game("notes.txt"))),
        ("refused, a long name", checked(not_a_game(LONG))),
        ("already there", checked(Checked::Placed)),
        ("cancelled", ended(Added::Cancelled)),
        ("failed", ended(Added::Failed("the disk is full".into()))),
        ("game added", ended(done(Kind::Game, "Wipeout Pulse"))),
        ("DLC added", ended(done(Kind::Dlc, "pack.zip"))),
        ("mod added", ended(done(Kind::Mod, "Neon Trails"))),
        ("skins added", ended(done(Kind::Skins, "12"))),
    ];
    if phone {
        screens.push(("files or a folder", picked_add(table)));
        screens.push(("a gone game", picked_gone(table)));
        screens.push(("a folder with nothing new", {
            let mut launcher = Launcher::new(library()).with_strings(table.clone());
            launcher.set_phone(true);
            launcher.finish_games_folder(Vec::new());
            launcher
        }));
    }
    if !phone {
        let broken = Launcher::new(vec![refused("x.iso", Refusal::Encrypted)])
            .with_strings(table.clone())
            .with_first_screen(PathBuf::from("games"));
        screens.push(("only broken files", broken));
    }
    screens
}

fn table_says(table: &StringTable, id: &str) -> String {
    table.get(id).unwrap_or(id).to_string()
}

/// Confirm on a phone's chooser, the cursor on `what` it lands on.
fn confirm(launcher: &mut Launcher) {
    let mut input = oag_gameplay::input::Input::new();
    input.begin_frame(oag_gameplay::input::Button::Cross.bit());
    launcher.update(&mut input, oag_gameplay::input::Button::Circle);
}

/// A phone's chooser after ADD: files or a folder.
fn picked_add(table: &StringTable) -> Launcher {
    let mut launcher = Launcher::new(library()).with_strings(table.clone());
    launcher.set_phone(true);
    assert!(launcher.reach_add_button());
    confirm(&mut launcher);
    assert!(!launcher.take_pick_request(), "the choice comes first");
    launcher
}

/// The screen of a gone game the player picked.
fn picked_gone(table: &StringTable) -> Launcher {
    let mut rows = library();
    rows.insert(0, gone_row());
    let mut launcher = Launcher::new(rows).with_strings(table.clone());
    launcher.set_phone(true);
    launcher.set_cursor(0);
    confirm(&mut launcher);
    launcher.open_gone();
    launcher
}

fn gone_row() -> Candidate {
    Candidate {
        source: "doc:content://gone".into(),
        name: "wipeout-pulse.chd".into(),
        ..refused("x", Refusal::Gone)
    }
}

/// The library with one game read where it is, one from the release, and one gone.
fn shared_library() -> Vec<Candidate> {
    let mut rows = library();
    rows[1].source = "/oag-mounted/doc/ab/pulse.chd".into();
    rows[0].source = "/oag-mounted/release/release/pulse.chd".into();
    rows.push(gone_row());
    rows
}

/// The screens that choose between games, each with its name.
fn choosers(table: &StringTable) -> Vec<(&'static str, Launcher)> {
    let list = |rows| Launcher::new(rows).with_strings(table.clone());
    let classic = |rows| {
        list(rows)
            .with_cards(cards::Words::from_table(table), BTreeMap::new())
            .with_steam(
                steam::Words::from_table(table),
                ["wipeout-pulse-psp".to_string()].into(),
            )
    };
    let route = |rows| classic(rows).with_route(true);
    let with_broken = || {
        let mut rows = library();
        rows.push(refused("2048.vpk", Refusal::Locked));
        rows.push(refused("wipeout-hd.iso", Refusal::Encrypted));
        rows
    };
    let on_button = |mut launcher: Launcher| {
        assert!(launcher.reach_add_button());
        launcher
    };
    let preparing = |mut launcher: Launcher| {
        let at = launcher.rows().len() - 1;
        launcher.set_cursor(at);
        launcher.chooser.update(
            &mut {
                let mut input = oag_gameplay::input::Input::new();
                input.begin_frame(oag_gameplay::input::Button::Cross.bit());
                input
            },
            oag_gameplay::input::Button::Circle,
        );
        launcher
            .take_index_request()
            .expect("the row needs preparing");
        launcher.set_index_percent(42);
        launcher
    };
    let mut unprepared = library();
    unprepared.push(Candidate {
        state: State::NeedsIndex {
            bytes: 3_000_000_000,
            failed: None,
        },
        ..refused("2048.vpk", Refusal::Locked)
    });
    let mut dragged = route(library());
    dragged.set_hovering(true);
    let mut steamed = route(library());
    let id = steamed.rows().iter().find_map(steam::title_id).unwrap();
    steamed.set_steam_report(&id, &steam::Report::SteamRunning);
    let mut unbootable = route(library());
    unbootable.mark_failed("hd.iso");
    vec![
        ("the list", list(with_broken())),
        ("the list's button", on_button(list(library()))),
        ("the list, preparing", preparing(list(unprepared))),
        (
            "no disc image",
            Launcher::not_found(not_found_notice_desktop(
                "/home/kid/.local/share/oag/images",
            )),
        ),
        ("the cards", route(library())),
        ("the cards' button", on_button(route(library()))),
        ("the cards, some broken", route(with_broken())),
        ("the cards, a file over them", dragged),
        ("the cards, Steam running", steamed),
        ("the cards, one that will not start", unbootable),
        ("the classic cards", classic(with_broken())),
        ("the classic cards' button", on_button(classic(library()))),
        (
            "the cards, one not copied and one gone",
            route(shared_library()),
        ),
        (
            "the classic cards, one not copied",
            classic(shared_library()),
        ),
        ("the list, one not copied", list(shared_library())),
    ]
}

fn languages() -> [(&'static str, StringTable); 4] {
    [
        ("english", None),
        ("german", Some("german")),
        ("french", Some("french")),
        ("portuguese", Some("portuguesebr")),
    ]
    .map(|(name, language)| (name, oag_ui::strings::project_table(language)))
}

/// Every colour is a field of the theme. The games' own pictures and the disc glyph of the
/// classic cards are drawn as they are, in white.
#[test]
fn every_colour_is_the_themes() {
    let sheet = sheet();
    let known = colours(&LOUD);
    let pictures: Vec<_> = LIBRARY
        .iter()
        .flat_map(|(name, _, _)| {
            [
                cards::picture_key(name, "pic1"),
                cards::logo_key(name, "pic1"),
            ]
        })
        .chain([cards::DISC_KEY.to_string()])
        .filter_map(|key| sheet.get(&key))
        .collect();
    let of_a_picture = |uv: [f32; 4]| {
        pictures.iter().any(|p| {
            uv[0] >= p.x as f32 - 0.5
                && uv[1] >= p.y as f32 - 0.5
                && uv[0] + uv[2] <= (p.x + p.width) as f32 + 0.5
                && uv[1] + uv[3] <= (p.y + p.height) as f32 + 0.5
        })
    };
    let (_, table) = &languages()[0];
    let mut seen = vec![false; known.len()];
    let mut screens = add_screens(table, false);
    screens.extend(choosers(table));
    for (name, launcher) in screens {
        let mut launcher = settled(launcher, (0.0, 0.0));
        launcher.set_theme(LOUD);
        let mut check = |launcher: &Launcher, when: &str| {
            for item in draw(launcher, &sheet) {
                let (used, uv) = match &item {
                    Draw::Text { color, border, .. } => {
                        assert!(border.is_none(), "{name}: {item:?}");
                        (vec![*color], None)
                    }
                    Draw::Fill { color, .. } => (vec![*color], None),
                    Draw::GradientFill { left, right, .. } => (vec![*left, *right], None),
                    Draw::GradientSprite {
                        left, right, uv, ..
                    } => (vec![*left, *right], Some(*uv)),
                    Draw::Sprite { color, uv, .. } | Draw::RotatedSprite { color, uv, .. } => {
                        (vec![*color], Some(*uv))
                    }
                    other => panic!("{name}: a colour this test does not read: {other:?}"),
                };
                for color in used {
                    match known.iter().position(|k| k[..3] == color[..3]) {
                        Some(field) => seen[field] = true,
                        None => assert!(
                            color[..3] == [1.0; 3] && uv.is_some_and(of_a_picture),
                            "{name}, {when}: a colour of its own: {item:?}"
                        ),
                    }
                }
            }
        };
        check(&launcher, "at rest");
        // On its way: the title turns, the focus travels.
        let mut input = oag_gameplay::input::Input::new();
        input.begin_frame(oag_gameplay::input::Button::Right.bit());
        launcher.update(&mut input, oag_gameplay::input::Button::Circle);
        for _ in 0..4 {
            launcher.tick_clock();
            check(&launcher, "on its way");
        }
    }
    let unused: Vec<_> = (0..known.len()).filter(|&i| !seen[i]).collect();
    assert!(unused.is_empty(), "theme fields nothing draws: {unused:?}");
}

/// A window's rows above and below the grid and columns beside it.
fn bands(width: f32, height: f32) -> (f32, f32) {
    let scale = (width / SCREEN.0).min(height / SCREEN.1);
    (
        (height / scale - SCREEN.1) / 2.0,
        (width / scale - SCREEN.0) / 2.0,
    )
}

/// Where each text of `draws` lies.
fn boxes(draws: &[Draw]) -> Vec<(String, [f32; 4])> {
    let font = oag_ui::font::builtin();
    draws
        .iter()
        .filter_map(|item| match item {
            // A text that wraps inside its card has no one line to measure.
            Draw::Text {
                x,
                y,
                scale,
                align,
                text,
                wrap_width: None,
                ..
            } if !text.trim().is_empty() => {
                let indent = text.len() - text.trim_start().len();
                let wide = oag_ui::font::measure(font, text) * scale;
                let left = match align {
                    Align::Left => *x,
                    Align::Centre => x - wide / 2.0,
                    Align::Right => x - wide,
                };
                let blank = oag_ui::font::measure(font, &text[..indent]) * scale;
                Some((
                    text.clone(),
                    [left + blank, *y, wide - blank - scale, 7.0 * scale],
                ))
            }
            _ => None,
        })
        .collect()
}

/// Text ends inside the grid's width and the window's height, and no text lies on another, in
/// the four languages on every shape of window.
#[test]
fn every_text_fits_in_every_language_and_window() {
    let sheet = sheet();
    let mut faults = Vec::new();
    for (language, table) in languages() {
        for (shape, width, height, phone) in [
            ("16:9", 1280.0, 720.0, false),
            ("16:10", 1280.0, 800.0, false),
            ("4:3", 1024.0, 768.0, false),
            ("21:9", 3440.0, 1440.0, false),
            ("a phone", 2340.0, 1080.0, true),
        ] {
            let (extra, side) = bands(width, height);
            let mut screens = add_screens(&table, phone);
            screens.extend(choosers(&table));
            for (name, launcher) in screens {
                let launcher = settled(launcher, (extra, side));
                let draws = draw(&launcher, &sheet);
                let texts = boxes(&draws);
                assert!(!texts.is_empty(), "{name} says nothing");
                for (i, (text, [x, y, w, h])) in texts.iter().enumerate() {
                    if *x < 0.0 || x + w > SCREEN.0 || *y < -extra || y + h > SCREEN.1 + extra {
                        faults.push(format!(
                            "{language}, {shape}, {name}: {text:?} runs off at {x},{y} {w}x{h}"
                        ));
                    }
                    for (other, [ox, oy, ow, oh]) in &texts[..i] {
                        // The drop note is a band over whatever is there.
                        let note = text == &launcher.words().say("OAG_ADD_DROP_NOTE");
                        if !note && *x < ox + ow && *ox < x + w && *y < oy + oh && *oy < y + h {
                            faults.push(format!(
                                "{language}, {shape}, {name}: {text:?} lies on {other:?}"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Every screen of the add flow but the wait for a check has text under its title, and each has
/// a title.
#[test]
fn every_screen_of_the_add_flow_has_a_title() {
    for (language, table) in languages() {
        for phone in [false, true] {
            for (name, launcher) in add_screens(&table, phone) {
                let title = launcher.add_title();
                assert!(!title.is_empty(), "{language}: {name} has no title");
                assert!(
                    !title.contains("OAG_") && !title.ends_with(':'),
                    "{language}: {name} is called {title:?}"
                );
            }
        }
    }
}

/// A name longer than a title holds is cut before its extension, and told in full below.
#[test]
fn a_long_file_name_is_cut_in_the_title_and_told_in_full_below() {
    let (_, table) = &languages()[0];
    let screen = |wanted: &str| {
        let screens = add_screens(table, false);
        let found = screens.into_iter().find(|(name, _)| *name == wanted);
        settled(found.expect("the screen").1, (0.0, 0.0))
    };
    let said = |launcher: &Launcher| {
        let texts = boxes(&draw(launcher, &Sheet::default()));
        let lines: Vec<_> = texts.iter().map(|(text, _)| text.trim()).collect();
        // A name longer than a line is broken anywhere.
        lines.concat()
    };
    let long = screen("refused, a long name");
    let title = long.add_title();
    assert_eq!(title, "Wipeout_Pulse_(Europe)_(En,Fr,...iso");
    assert!(said(&long).contains(LONG), "{}", said(&long));
    let font = oag_ui::font::builtin();
    for sign in LONG.chars() {
        assert!(font.cell(sign).is_some(), "the text's font has no {sign:?}");
    }

    let short = screen("refused");
    assert_eq!(short.add_title(), "notes.txt");
    assert!(!said(&short).contains("notes.txt"), "{}", said(&short));
}

#[test]
fn a_gone_games_card_names_its_file_and_not_the_first_word_of_a_refusal() {
    let launcher = Launcher::new(shared_library())
        .with_cards(
            cards::Words::from_table(&StringTable::default()),
            BTreeMap::new(),
        )
        .with_route(true);
    let view = launcher.route_screen().expect("the route draws").0;
    let gone = view
        .cards
        .iter()
        .find(|card| card.file_title)
        .expect("a gone card");
    assert_eq!(gone.title, "wipeout-pulse");
}
