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

    assert_eq!(find(&roots, SKINS, "Feisar", "Loud", None), Ok(wanted));
    assert!(find(&roots, SKINS, "Feisar", "Gone", None).is_err());
    assert!(find(&roots, SKINS, "Qirex", "Loud", None).is_err());
    // A name is matched against the folder's own files, so it cannot spell a path.
    assert!(find(&roots, SKINS, "Feisar", "../Feisar/Loud", None).is_err());
}

fn names(listing: &Listing) -> Vec<&str> {
    listing
        .get("Feisar")
        .map(|found| found.iter().map(|skin| skin.name.as_str()).collect())
        .unwrap_or_default()
}

/// A picture half way through being saved keeps its row, at the stamp it last read well at; a
/// deleted one goes, and a saved one gets a new stamp.
#[test]
fn a_picture_being_saved_keeps_its_row_until_it_reads_again() {
    let scratch = oag_testdata::scratch::dir("skin-saving");
    let root = scratch.path().to_path_buf();
    let path = put(&root, "Feisar", "Loud.png", &png(256));
    let roots = std::slice::from_ref(&root);
    let teams = ["Feisar".to_string()];
    let first = scan(roots, SKINS, &teams);

    std::fs::write(&path, &png(256)[..40]).expect("half a file");
    let half = keep_last_good(scan(roots, SKINS, &teams), &first);
    assert_eq!(half, first);

    std::fs::write(&path, png(512)).expect("the save ending");
    let saved = keep_last_good(scan(roots, SKINS, &teams), &half);
    assert_eq!(names(&saved), ["Loud"]);
    assert_ne!(saved["Feisar"][0].stamp, first["Feisar"][0].stamp);

    std::fs::remove_file(&path).expect("removing");
    let gone = keep_last_good(scan(roots, SKINS, &teams), &saved);
    assert!(gone.is_empty(), "{gone:?}");
}

#[test]
fn a_broken_file_paints_as_it_last_read() {
    let scratch = oag_testdata::scratch::dir("skin-last-good");
    let path = put(scratch.path(), "Feisar", "Loud.png", &png(256));
    let good = load_or_last(&path).expect("a good picture");

    std::fs::write(&path, b"half").expect("breaking it");

    assert_eq!(load_or_last(&path), Ok(good));
    assert!(load(&path).is_err());
    let never = put(scratch.path(), "Feisar", "Never.png", b"half");
    assert!(load_or_last(&never).is_err());
}

fn zipped(path: &Path, members: &[(&str, &[u8])]) {
    use std::io::Write as _;
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).expect("the zip"));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in members {
        zip.start_file(*name, options).expect("a member");
        zip.write_all(bytes).expect("writing");
    }
    zip.finish().expect("closing");
}

#[test]
fn a_zip_is_read_where_it_lies() {
    let scratch = oag_testdata::scratch::dir("skin-zip");
    let root = scratch.path().to_path_buf();
    let title = root.join(SKINS.folder);
    let picture = png(256);
    let info = info::example("Night Run", "Qirex", "wipeout-pulse");
    zipped(
        &title.join("pack.zip"),
        &[
            ("Pack/Feisar/Folder.png", &picture),
            ("Pack/Feisar/Folder.toml", b"author = \"A N Other\"\n"),
            ("Pack/named.png", &picture),
            ("Pack/named.toml", info.as_bytes()),
            ("Pack/nobody.png", &picture),
            ("Pack/inner.zip", b"not looked into"),
        ],
    );
    zipped(
        &title.join("Feisar").join("team.zip"),
        &[
            ("Own.png", picture.as_slice()),
            ("../Out.png", &picture),
            ("Big.png", &vec![0; 16 * 1024 * 1024 + 1]),
        ],
    );
    let loose = put(&root, "Feisar", "Folder.png", &png(256));
    let teams = ["Feisar", "Qirex"].map(String::from);

    let listing = scan(std::slice::from_ref(&root), SKINS, &teams);

    assert_eq!(names(&listing), ["Folder", "Own"]);
    assert_eq!(listing["Feisar"][0].path, loose, "a loose file first");
    assert_eq!(listing["Qirex"][0].label(), "Night Run");
    assert_eq!(listing.len(), 2);
    let own = &listing["Feisar"][1];
    assert_eq!(load(&own.path).expect("out of the zip").side(), 256);
    std::fs::remove_file(&loose).expect("removing");
    let listing = scan(std::slice::from_ref(&root), SKINS, &teams);
    assert_eq!(
        listing["Feisar"][0].info.author.as_deref(),
        Some("A N Other")
    );
    assert_eq!(
        find(std::slice::from_ref(&root), SKINS, "Feisar", "Folder", None),
        Ok(listing["Feisar"][0].path.clone())
    );
}

#[test]
fn the_info_beside_a_picture_beats_the_info_inside_it() {
    let scratch = oag_testdata::scratch::dir("skin-info-order");
    let root = scratch.path().to_path_buf();
    let inside = oag_texture::png::with_text_chunk(
        &png(256),
        info::KEYWORD,
        "author = \"inside\"\nname = \"Inside\"\n",
    )
    .expect("a whole picture");
    let path = put(&root, "Feisar", "Both.png", &inside);

    assert_eq!(info_at(&path).author.as_deref(), Some("inside"));
    std::fs::write(info_file(&path), "author = \"beside\"\n").expect("writing");
    let beside = info_at(&path);

    assert_eq!(beside.author.as_deref(), Some("beside"));
    assert_eq!(beside.name, None, "one whole file, never a mix");
}

#[test]
fn a_zip_being_saved_keeps_its_rows() {
    let scratch = oag_testdata::scratch::dir("skin-zip-saving");
    let root = scratch.path().to_path_buf();
    let zip = root.join(SKINS.folder).join("Feisar").join("pack.zip");
    let picture = png(256);
    zipped(
        &zip,
        &[("Zipped.png", &picture), ("__MACOSX/._Zipped.png", b"junk")],
    );
    let teams = ["Feisar".to_string()];
    let before = scan(std::slice::from_ref(&root), SKINS, &teams);
    assert_eq!(names(&before), ["Zipped"], "nothing of what macOS adds");
    let whole = std::fs::read(&zip).expect("reading");
    std::fs::write(&zip, &whole[..whole.len() / 2]).expect("half a save");

    let during = keep_last_good(scan(std::slice::from_ref(&root), SKINS, &teams), &before);
    assert_eq!(names(&during), ["Zipped"]);
    std::fs::remove_file(&zip).expect("removing");
    let after = keep_last_good(scan(std::slice::from_ref(&root), SKINS, &teams), &during);
    assert_eq!(names(&after), Vec::<&str>::new());
}
