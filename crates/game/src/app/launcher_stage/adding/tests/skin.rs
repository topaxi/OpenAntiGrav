//! A player skin added through ADD GAME, read back by the scan Ship Select runs.

use std::path::{Path, PathBuf};

use super::*;

const SKINS: &oag_title::player_skin::PlayerSkins = &oag_pulse::race::PLAYER_SKINS;

fn png() -> Vec<u8> {
    let pixels = [10u8, 20, 30, 255].repeat(256 * 256);
    oag_texture::png::encode_rgba(256, 256, &pixels)
}

fn png_naming(team: &str) -> Vec<u8> {
    let info = oag_livery::user_skin::info::example("Mine", team);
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

fn refused(files: &[PathBuf], folders: &Folders) -> String {
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let checked = check(files, folders, &[], &words, &HashMap::new());
    let Checked::Refused(lines) = checked else {
        panic!("{files:?} is refused: {checked:?}")
    };
    assert!(!folders.skins.exists(), "nothing is written for a refusal");
    lines.join(" ")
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
    let info = oag_livery::user_skin::info::example("Beside", "Qirex");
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
    zip_of(&zip, &[("Feisar/Dawn.png", png())]);
    added(&zip, &folders);
    assert_eq!(listed(&folders, "Feisar"), ["Dawn"]);
    assert_eq!(names(&folders.skins.join("wipeout-pulse")), ["pack.zip"]);
    let again = folders.skins.join("wipeout-pulse/pack.zip");
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let checked = check(&[again], &folders, &[], &words, &HashMap::new());
    assert!(matches!(checked, Checked::Placed), "{checked:?}");
}

#[test]
fn a_picture_or_zip_naming_no_team_is_refused_with_the_folder_to_use() {
    let root = oag_testdata::scratch::dir("adding-skin-refused");
    let folders = folders(root.path());
    let nameless = file(root.path(), "holiday.png", &png());
    let zip = root.join("loose.zip");
    zip_of(&zip, &[("holiday.png", png())]);
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    for path in [nameless, zip] {
        let shown = refused(std::slice::from_ref(&path), &folders);
        let name = path.file_name().unwrap().to_string_lossy();
        assert!(shown.starts_with(&format!("{name}:")), "{shown}");
        let sentence = words.say("OAG_ADD_SKIN_NO_TEAM");
        let start = sentence.split("{folder}").next().unwrap();
        assert!(shown.contains(start), "{shown}");
        assert!(shown.contains("wipeout-pulse"), "{shown}");
    }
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
    } = check(&[one, two], &folders, &[], &words, &HashMap::new())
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
