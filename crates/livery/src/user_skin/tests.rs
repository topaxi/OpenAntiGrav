//! What the skin folder gives Ship Select and a race, and what it refuses.

use super::*;

const SKINS: &PlayerSkins = &oag_pulse::race::PLAYER_SKINS;

fn png(side: u32) -> Vec<u8> {
    let pixels = [10u8, 20, 30, 255].repeat((side * side) as usize);
    oag_texture::png::encode_rgba(side, side, &pixels)
}

fn put(root: &Path, team: &str, file: &str, bytes: &[u8]) -> PathBuf {
    let dir = root.join(SKINS.folder).join(team);
    std::fs::create_dir_all(&dir).expect("the team folder");
    let path = dir.join(file);
    std::fs::write(&path, bytes).expect("writing");
    path
}

#[test]
fn a_teams_folder_gives_its_good_pictures_by_name_and_nothing_else() {
    let scratch = oag_testdata::scratch::dir("skin-folder");
    let root = scratch.path().to_path_buf();
    put(&root, "Feisar", "zebra.png", &png(256));
    put(&root, "Feisar", "Apple.PNG", &png(512));
    put(&root, "Feisar", "broken.png", b"junk");
    put(&root, "Feisar", "small.png", &png(128));
    put(&root, "Feisar", "notes.txt", b"not a picture");
    put(
        &root,
        "Feisar",
        &format!("{}.png", "n".repeat(NAME_MAX + 1)),
        &png(256),
    );
    put(&root, "Nobody", "x.png", &png(256));
    // A team's display name and its id, in any case and spacing.
    put(&root, "mirage", "m.png", &png(256));
    put(&root, "ag systems", "a.png", &png(256));
    put(&root, "Goteki 45", "g.png", &png(256));
    let teams = ["Feisar", "Mantis", "AG_Systems", "Goteki"].map(String::from);

    let listing = scan(std::slice::from_ref(&root), SKINS, &teams);

    let names = |team: &str| -> Vec<&str> {
        listing
            .get(team)
            .map(|found| found.iter().map(|skin| skin.name.as_str()).collect())
            .unwrap_or_default()
    };
    assert_eq!(names("Feisar"), ["Apple", "zebra"]);
    assert_eq!(names("Mantis"), ["m"]);
    assert_eq!(names("AG_Systems"), ["a"]);
    assert_eq!(names("Goteki"), ["g"]);
    assert_eq!(listing.len(), 4);
}

#[test]
fn a_team_takes_no_more_than_the_limit() {
    let scratch = oag_testdata::scratch::dir("skin-limit");
    let root = scratch.path().to_path_buf();
    for index in 0..MAX_SKINS + 3 {
        put(&root, "Feisar", &format!("{index:02}.png"), &png(256));
    }

    let listing = scan(std::slice::from_ref(&root), SKINS, &["Feisar".to_string()]);

    assert_eq!(listing["Feisar"].len(), MAX_SKINS);
}

#[test]
fn a_pick_finds_its_file_in_the_first_folder_that_holds_it() {
    let scratch = oag_testdata::scratch::dir("skin-find");
    let first = scratch.join("first");
    let second = scratch.join("second");
    let wanted = put(&first, "Feisar", "Loud.png", &png(256));
    put(&second, "Feisar", "Loud.png", &png(256));
    let roots = [first, second];

    assert_eq!(find(&roots, SKINS, "Feisar", "Loud"), Ok(wanted));
    assert!(find(&roots, SKINS, "Feisar", "Gone").is_err());
    assert!(find(&roots, SKINS, "Qirex", "Loud").is_err());
    // A name is matched against the folder's own files, so it cannot spell a path.
    assert!(find(&roots, SKINS, "Feisar", "../Feisar/Loud").is_err());
}
