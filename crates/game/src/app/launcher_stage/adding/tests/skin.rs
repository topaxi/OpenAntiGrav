//! A player skin added through ADD GAME, read back by the scan Ship Select runs.

use std::path::{Path, PathBuf};

use super::*;
use crate::launcher::Launcher;
use oag_ui::pointer::Pointer;

const SKINS: &oag_title::player_skin::PlayerSkins = &oag_pulse::race::PLAYER_SKINS;

fn png() -> Vec<u8> {
    let pixels = [10u8, 20, 30, 255].repeat(256 * 256);
    oag_texture::png::encode_rgba(256, 256, &pixels)
}

fn png_naming(team: &str) -> Vec<u8> {
    let info = oag_livery::user_skin::info::example("Mine", team, "wipeout-pulse");
    oag_texture::png::with_text_chunk(&png(), oag_livery::user_skin::info::KEYWORD, &info)
        .expect("a whole PNG")
}

/// The team's skins the scan lists under the folder ADD GAME wrote to.
fn listed(folders: &Folders, team: &str) -> Vec<String> {
    let teams = [team.to_string()];
    oag_livery::user_skin::scan(std::slice::from_ref(&folders.skins), SKINS, &teams)
        .remove(team)
        .unwrap_or_default()
        .into_iter()
        .map(|skin| skin.name)
        .collect()
}

fn file(root: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn added(path: &Path, folders: &Folders) {
    let outcome = add_file(path, folders);
    let Added::Done { kind, .. } = outcome else {
        panic!("{} is added: {outcome:?}", path.display())
    };
    assert_eq!(kind, Kind::Skin);
}

#[test]
fn a_picture_naming_its_team_goes_in_that_teams_folder_and_ship_select_lists_it() {
    let root = oag_testdata::scratch::dir("adding-skin-picture");
    let folders = folders(root.path());
    let picture = file(root.path(), "Dusk.png", &png_naming("Feisar"));
    added(&picture, &folders);
    assert_eq!(listed(&folders, "Feisar"), ["Dusk"]);
    assert!(
        folders
            .skins
            .join("wipeout-pulse/Feisar/Dusk.png")
            .is_file()
    );
    assert_eq!(names(&folders.games), Vec::<String>::new());
}

#[test]
fn the_info_file_beside_a_picture_goes_with_it_and_a_taken_name_keeps_them_paired() {
    let root = oag_testdata::scratch::dir("adding-skin-beside");
    let folders = folders(root.path());
    let name = "n".repeat(oag_livery::user_skin::NAME_MAX);
    let picture = file(root.path(), &format!("{name}.png"), &png());
    let info = oag_livery::user_skin::info::example("Beside", "Qirex", "wipeout-pulse");
    std::fs::write(picture.with_extension("toml"), info).unwrap();
    added(&picture, &folders);
    added(&picture, &folders);
    let second = format!("{} (2)", "n".repeat(oag_livery::user_skin::NAME_MAX - 4));
    assert_eq!(listed(&folders, "Qirex"), [second.clone(), name.clone()]);
    let team = folders.skins.join("wipeout-pulse/Qirex");
    assert_eq!(
        names(&team),
        [
            format!("{second}.png"),
            format!("{second}.toml"),
            format!("{name}.png"),
            format!("{name}.toml"),
        ]
    );
}

#[test]
fn a_zip_of_team_folders_goes_in_whole_and_ship_select_lists_what_is_inside() {
    let root = oag_testdata::scratch::dir("adding-skin-zip");
    let folders = folders(root.path());
    let zip = root.join("pack.zip");
    zip_of(&zip, &[("Goteki/Dawn.png", png())]);
    added(&zip, &folders);
    assert_eq!(listed(&folders, "Goteki"), ["Dawn"]);
    assert_eq!(names(&folders.skins.join("wipeout-pulse")), ["pack.zip"]);
    let again = folders.skins.join("wipeout-pulse/pack.zip");
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let checked = check(
        &[again],
        &folders,
        &[],
        &words,
        &HashMap::new(),
        Choices::new(),
    );
    assert!(matches!(checked, Checked::Placed), "{checked:?}");
}

/// A launcher whose ADD GAME checked `files`, as the stage's worker does.
fn asking(files: &[PathBuf], folders: &Folders) -> Launcher {
    let mut launcher = Launcher::first_screen(folders.games.clone());
    launcher.set_picked(files.to_vec());
    run_check(&mut launcher, folders);
    launcher
}

fn run_check(launcher: &mut Launcher, folders: &Folders) {
    let (files, teams) = launcher.take_check_request().expect("files to check");
    let words = launcher.words().clone();
    let checked = check(&files, folders, &[], &words, &HashMap::new(), teams);
    launcher.set_checked(checked);
}

/// Presses the button under `label`, with the pointer.
fn click(launcher: &mut Launcher, label: &str) {
    let rect = launcher.button_at(label).expect(label);
    launcher.pointer_add(&Pointer {
        at: Some((rect[0] + 2.0, rect[1] + 2.0)),
        clicked: true,
        ..Pointer::default()
    });
}

/// Names the game, then the team: Pulse and Pure both take a picture that names none.
fn click_pulse_team(launcher: &mut Launcher, team: &str) {
    click(launcher, "Wipeout Pulse");
    click(launcher, team);
}

/// Copies what the question is about, to its done line.
fn answered_copy(launcher: &mut Launcher, folders: &Folders, mode: Mode) -> Added {
    answered_copy_among(launcher, folders, mode, &[])
}

/// [`answered_copy`], with `installed` the games the chooser lists.
fn answered_copy_among(
    launcher: &mut Launcher,
    folders: &Folders,
    mode: Mode,
    installed: &[String],
) -> Added {
    assert_eq!(launcher.add_page(), Some("launcher-add-ask"));
    click(
        launcher,
        &launcher.words().say(if mode == Mode::Move {
            "OAG_ADD_BUTTON_MOVE"
        } else {
            "OAG_ADD_BUTTON_COPY"
        }),
    );
    let request = launcher.take_copy_request().expect("a copy");
    let words = launcher.words().clone();
    let documents = HashMap::new();
    let adding = Adding {
        folders,
        installed,
        words: &words,
        documents: &documents,
        confirm: &never_asked,
        choose: &never_chosen,
        teams: &request.teams,
    };
    copy(
        &request.files,
        request.mode,
        &Progress::default(),
        &request.game,
        &adding,
    )
}

#[test]
fn a_picture_or_zip_naming_no_team_is_asked_about_and_goes_to_the_team_picked() {
    let root = oag_testdata::scratch::dir("adding-skin-teamless");
    let zip = root.join("loose.zip");
    zip_of(&zip, &[("holiday.png", png())]);
    for (n, path) in [file(root.path(), "holiday.png", &png()), zip]
        .into_iter()
        .enumerate()
    {
        let folders = folders(&root.join(n.to_string()));
        let mut launcher = asking(std::slice::from_ref(&path), &folders);
        assert_eq!(launcher.add_page(), Some("launcher-add-team"));
        assert!(launcher.button_at("Wipeout Pure").is_some());
        click(&mut launcher, "Wipeout Pulse");
        assert!(launcher.button_at("Mirage").is_some());
        assert!(launcher.button_at("AG Systems").is_some());
        click(&mut launcher, "Goteki 45");
        run_check(&mut launcher, &folders);
        let outcome = answered_copy(&mut launcher, &folders, Mode::Copy);
        assert!(
            matches!(
                outcome,
                Added::Done {
                    kind: Kind::Skin,
                    ..
                }
            ),
            "{outcome:?}"
        );
        assert_eq!(listed(&folders, "Goteki"), ["holiday"]);
    }
}

#[test]
fn back_on_a_later_picture_adds_the_ones_already_answered_and_leaves_the_rest() {
    let root = oag_testdata::scratch::dir("adding-skin-back");
    let folders = folders(root.path());
    let first = file(root.path(), "a.png", &png());
    let second = file(root.path(), "b.png", &png());
    std::fs::write(second.with_extension("toml"), "name = \"Later\"\n").unwrap();
    let mut launcher = asking(&[first.clone(), second.clone()], &folders);
    click_pulse_team(&mut launcher, "Feisar");
    assert!(launcher.escape_add());
    run_check(&mut launcher, &folders);
    let outcome = answered_copy(&mut launcher, &folders, Mode::Move);
    let Added::Done { kind, game, .. } = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!((kind, game.as_str()), (Kind::Skin, "a"));
    assert_eq!(listed(&folders, "Feisar"), ["a"]);
    assert!(!first.exists(), "moved");
    assert!(second.exists() && second.with_extension("toml").exists());

    let mut alone = asking(std::slice::from_ref(&second), &folders);
    assert!(alone.escape_add());
    assert_eq!(alone.add_page(), Some("launcher-add"));
    assert!(alone.take_check_request().is_none());
}

#[test]
fn teams_of_their_own_are_listed_each_and_a_taken_name_is_numbered() {
    let root = oag_testdata::scratch::dir("adding-skin-teams-picked");
    let folders = folders(root.path());
    let first = file(root.path(), "a.png", &png());
    let named = file(root.path(), "b.png", &png_naming("Qirex"));
    let taken = folders.skins.join("wipeout-pulse/Feisar");
    std::fs::create_dir_all(&taken).unwrap();
    std::fs::write(taken.join("a.png"), png()).unwrap();
    let mut launcher = asking(&[first, named], &folders);
    click_pulse_team(&mut launcher, "Feisar");
    run_check(&mut launcher, &folders);
    let outcome = answered_copy(&mut launcher, &folders, Mode::Copy);
    let Added::Done { kind, game, .. } = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!((kind, game.as_str()), (Kind::Skins, "2"));
    assert_eq!(listed(&folders, "Feisar"), ["a", "a (2)"]);
    assert_eq!(listed(&folders, "Qirex"), ["b"]);
}

#[test]
fn a_picked_document_naming_no_team_is_asked_about_after_the_copy() {
    let root = oag_testdata::scratch::dir("adding-skin-document");
    let folders = folders(root.path());
    let bytes = png();
    let document = |name: &str| {
        let bytes = bytes.clone();
        Box::new(StreamSource::new(name, bytes.len() as u64, move || {
            Ok(Box::new(std::io::Cursor::new(bytes.clone())) as Box<dyn std::io::Read + Send>)
        })) as Box<dyn Source>
    };
    let sources = [document("a.png"), document("b.png")];
    let files = [
        PathBuf::from("document/a.png"),
        PathBuf::from("document/b.png"),
    ];
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let documents = HashMap::new();
    let one = |pictures: Vec<Unteamed>| {
        assert_eq!(pictures.len(), 2);
        vec![Choice {
            folder: "wipeout-pulse",
            team: "Qirex".to_string(),
            label: "Qirex".to_string(),
        }]
    };
    let adding = Adding {
        folders: &folders,
        installed: &[],
        words: &words,
        documents: &documents,
        confirm: &never_asked,
        choose: &one,
        teams: &Choices::new(),
    };
    let progress = Progress::default();
    let outcome = add_sources(&sources, &files, true, Mode::Copy, &progress, "a", &adding);
    let Added::Done { kind, .. } = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!(kind, Kind::Skin);
    assert_eq!(listed(&folders, "Qirex"), ["a"]);
    assert_eq!(names(&folders.skins.join("wipeout-pulse")), ["Qirex"]);
}

#[test]
fn pictures_of_two_teams_are_all_added_and_each_is_listed_for_its_team() {
    let root = oag_testdata::scratch::dir("adding-skin-teams");
    let folders = folders(root.path());
    let one = file(root.path(), "one.png", &png_naming("Feisar"));
    let two = file(root.path(), "two.png", &png_naming("Qirex"));
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let Checked::Ask {
        files, game, notes, ..
    } = check(
        &[one, two],
        &folders,
        &[],
        &words,
        &HashMap::new(),
        Choices::new(),
    )
    else {
        panic!("two teams' pictures are asked about")
    };
    assert_eq!(notes, [words.say("OAG_ADD_KIND_SKINS")]);
    let documents = HashMap::new();
    let adding = Adding {
        folders: &folders,
        installed: &[],
        words: &words,
        documents: &documents,
        confirm: &never_asked,
        choose: &never_chosen,
        teams: &Choices::new(),
    };
    let added = copy(&files, Mode::Copy, &Progress::default(), &game, &adding);
    let Added::Done {
        kind: Kind::Skins,
        game,
        ..
    } = added
    else {
        panic!("both are added: {added:?}")
    };
    assert_eq!(game, "2");
    assert_eq!(listed(&folders, "Feisar"), ["one"]);
    assert_eq!(listed(&folders, "Qirex"), ["two"]);
}

#[test]
fn a_mod_with_pictures_in_it_is_still_a_mod() {
    let root = oag_testdata::scratch::dir("adding-skin-mod");
    let folders = folders(root.path());
    let module = root.join("download.zip");
    zip_of(
        &module,
        &[
            ("oag-mod.toml", MANIFEST.as_bytes().to_vec()),
            ("Feisar/Dawn.png", png()),
        ],
    );
    let Added::Done { kind, .. } = add_file(&module, &folders) else {
        panic!("a mod is added")
    };
    assert_eq!(kind, Kind::Mod);
}

#[test]
fn a_picture_lying_beside_the_team_folders_is_moved_into_the_one_picked() {
    let root = oag_testdata::scratch::dir("adding-skin-loose");
    let folders = folders(root.path());
    let beside = folders.skins.join("wipeout-pulse");
    std::fs::create_dir_all(&beside).unwrap();
    let loose = file(&beside, "holiday.png", &png());
    let mut launcher = asking(std::slice::from_ref(&loose), &folders);
    click_pulse_team(&mut launcher, "Feisar");
    run_check(&mut launcher, &folders);
    let outcome = answered_copy(&mut launcher, &folders, Mode::Move);
    assert!(matches!(outcome, Added::Done { .. }), "{outcome:?}");
    assert_eq!(listed(&folders, "Feisar"), ["holiday"]);
}

#[test]
fn a_zip_and_a_picture_picked_together_are_both_listed_whichever_comes_first() {
    let root = oag_testdata::scratch::dir("adding-skin-order");
    let zip = root.join("pack.zip");
    zip_of(&zip, &[("Goteki/Dawn.png", png())]);
    let picture = file(root.path(), "Dusk.png", &png_naming("Feisar"));
    let orders = [[zip.clone(), picture.clone()], [picture, zip]];
    for (n, files) in orders.into_iter().enumerate() {
        let folders = folders(&root.join(n.to_string()));
        let mut launcher = asking(&files, &folders);
        let outcome = answered_copy(&mut launcher, &folders, Mode::Copy);
        assert!(matches!(outcome, Added::Done { .. }), "{outcome:?}");
        assert_eq!(listed(&folders, "Goteki"), ["Dawn"], "order {n}");
        assert_eq!(listed(&folders, "Feisar"), ["Dusk"], "order {n}");
    }
}

/// A picture whose info names `team` and no game.
fn png_of_no_game(team: &str) -> Vec<u8> {
    let info =
        format!("toml-schema = {{ location = \"x\" }}\nname = \"Mine\"\nteam = \"{team}\"\n");
    oag_texture::png::with_text_chunk(&png(), oag_livery::user_skin::info::KEYWORD, &info)
        .expect("a whole PNG")
}

fn lies_in(folders: &Folders, game: &str, team: &str) -> Vec<String> {
    names(&folders.skins.join(game).join(team))
}

#[test]
fn a_picture_naming_a_team_both_games_have_asks_which_game_and_nothing_else() {
    let root = oag_testdata::scratch::dir("adding-skin-which-game");
    let folders = folders(root.path());
    let path = file(root.path(), "holiday.png", &png_of_no_game("Feisar"));
    let mut launcher = asking(std::slice::from_ref(&path), &folders);
    assert_eq!(launcher.add_page(), Some("launcher-add-team"));
    assert!(launcher.button_at("Wipeout Pulse").is_some());
    click(&mut launcher, "Wipeout Pure");
    run_check(&mut launcher, &folders);
    answered_copy(&mut launcher, &folders, Mode::Copy);
    assert_eq!(lies_in(&folders, "wipeout-pure", "Feisar"), ["holiday.png"]);
    assert!(!folders.skins.join("wipeout-pulse").exists());
}

#[test]
fn the_game_the_info_names_the_team_or_the_games_present_leave_nothing_to_ask() {
    let root = oag_testdata::scratch::dir("adding-skin-game-known");
    let pure = [String::from("Wipeout Pure")];
    let named = oag_livery::user_skin::info::example("Mine", "Feisar", "wipeout-pure");
    let named =
        oag_texture::png::with_text_chunk(&png(), oag_livery::user_skin::info::KEYWORD, &named)
            .expect("a whole PNG");
    for (n, (bytes, installed, game, team)) in [
        (named, &[][..], "wipeout-pure", "Feisar"),
        (png_of_no_game("Tigron"), &[][..], "wipeout-pure", "Tigron"),
        (png_of_no_game("Mirage"), &[][..], "wipeout-pulse", "Mantis"),
        (
            png_of_no_game("Feisar"),
            &pure[..],
            "wipeout-pure",
            "Feisar",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let folders = folders(&root.join(n.to_string()));
        let path = file(root.path(), &format!("{n}.png"), &bytes);
        let words = oag_ui_screens::shell::launcher::package::Words::default();
        let checked = check(
            std::slice::from_ref(&path),
            &folders,
            installed,
            &words,
            &HashMap::new(),
            Choices::new(),
        );
        let mut launcher = Launcher::first_screen(folders.games.clone());
        launcher.set_picked(vec![path.clone()]);
        assert!(launcher.take_check_request().is_some());
        launcher.set_checked(checked);
        assert_eq!(launcher.add_page(), Some("launcher-add-ask"), "case {n}");
        answered_copy_among(&mut launcher, &folders, Mode::Copy, installed);
        assert_eq!(
            lies_in(&folders, game, team),
            [format!("{n}.png")],
            "case {n}"
        );
    }
}

#[test]
fn the_team_buttons_offer_a_downloadable_team_whose_pack_is_installed() {
    let root = oag_testdata::scratch::dir("adding-skin-downloadable");
    let folders = folders(root.path());
    std::fs::create_dir_all(&folders.dlc).unwrap();
    let path = file(root.path(), "holiday.png", &png());
    let offered = |folders: &Folders| {
        let mut launcher = asking(std::slice::from_ref(&path), folders);
        click(&mut launcher, "Wipeout Pure");
        ["Feisar", "Tigron", "Vanuber"].map(|team| launcher.button_at(team).is_some())
    };
    assert_eq!(offered(&folders), [true, false, false]);
    crate::launcher::add::recognise::tests::pure_pack(
        &folders.dlc.join("pack.zip"),
        crate::launcher::add::recognise::tests::wad_holding(r"Data\Ships\Tigron\Ship.vex", b"x"),
    );
    assert_eq!(offered(&folders), [true, true, false]);
}

#[test]
fn every_team_button_is_on_the_page_with_every_pack_installed() {
    let root = oag_testdata::scratch::dir("adding-skin-all-teams");
    let folders = folders(root.path());
    std::fs::create_dir_all(&folders.dlc).unwrap();
    let skins = oag_source::title::ALL
        .iter()
        .filter_map(|title| title.race.player_skins)
        .find(|skins| !skins.downloadable_teams.is_empty())
        .unwrap();
    for (n, team) in skins.downloadable_teams.iter().enumerate() {
        crate::launcher::add::recognise::tests::pure_pack(
            &folders.dlc.join(format!("{n}.zip")),
            crate::launcher::add::recognise::tests::wad_holding(
                &format!(r"Data\Ships\{team}\Ship.vex"),
                b"x",
            ),
        );
    }
    let path = file(root.path(), "holiday.png", &png());
    for phone in [false, true] {
        let mut launcher = asking(std::slice::from_ref(&path), &folders);
        launcher.set_phone(phone);
        click(&mut launcher, "Wipeout Pure");
        let buttons = launcher.all_buttons();
        assert_eq!(buttons.len(), 18, "{buttons:?}");
        press(&mut launcher, oag_gameplay::input::Button::Down);
        let focused = launcher.focused_button();
        assert_eq!(focused.1[0], buttons[0].1[0], "Down keeps the column");
        assert!(focused.1[1] > buttons[0].1[1], "{focused:?}");
        press(&mut launcher, oag_gameplay::input::Button::Up);
        assert_eq!(launcher.focused_button(), buttons[0]);
        for (label, [x, y, w, h]) in &buttons {
            assert!(
                *x >= 0.0 && x + w <= 480.0 && *y >= 0.0 && y + h <= 272.0,
                "phone {phone}: {label} at {x},{y} {w}x{h}"
            );
        }
    }
}

fn press(launcher: &mut Launcher, button: oag_gameplay::input::Button) {
    let mut input = oag_gameplay::input::Input::new();
    input.begin_frame(button.bit());
    launcher.update_add(&mut input, oag_gameplay::input::Button::Circle);
}
