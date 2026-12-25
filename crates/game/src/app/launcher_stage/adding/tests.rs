use super::*;

fn document(name: &str, len: u64) -> Document {
    Document {
        uri: format!("content://docs/{name}"),
        name: name.to_string(),
        len,
    }
}

#[test]
fn two_documents_of_one_name_get_two_stand_in_paths() {
    let (files, map) = stand_ins(vec![
        document("game.chd", 1),
        document("game.chd", 2),
        document("a/b.iso", 3),
    ]);
    assert_eq!(files.len(), 3);
    assert_eq!(map.len(), 3, "no stand-in shared: {files:?}");
    assert_eq!(files[1], PathBuf::from("document/game.chd (2)"));
    assert_eq!(files[2], PathBuf::from("document/a-b.iso"));
    assert_eq!(map[&files[1]].len, 2);
}

#[test]
fn a_document_is_asked_about_by_name_and_size_and_is_never_a_move() {
    let (files, map) = stand_ins(vec![document("Pulse (EU).chd", 209_641_140)]);
    let to = oag_testdata::scratch::dir("adding-document");
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let Checked::Ask { game, plan, .. } = check(
        &files,
        &Folders {
            games: to.to_path_buf(),
            ..Folders::default()
        },
        &[],
        &words,
        &map,
        Choices::new(),
    ) else {
        panic!("a .chd document is asked about")
    };
    assert_eq!(game, "Pulse (EU)");
    assert_eq!(plan.total, 209_641_140);
    assert!(!plan.same_volume, "a stream cannot be renamed");
    assert_eq!(plan.needed(Mode::Move), plan.total);
    assert!(plan.free.is_some(), "the free space is the games folder's");
}

#[test]
fn a_document_that_is_not_a_kind_of_game_file_is_refused_before_any_copy() {
    let (files, map) = stand_ins(vec![document("holiday.jpg", 5)]);
    let to = oag_testdata::scratch::dir("adding-document-refused");
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let Checked::Refused(lines) = check(
        &files,
        &Folders {
            games: to.to_path_buf(),
            ..Folders::default()
        },
        &[],
        &words,
        &map,
        Choices::new(),
    ) else {
        panic!("a picture is not a game")
    };
    assert!(lines.join(" ").contains("holiday.jpg"), "{lines:?}");
}

fn zip_of(path: &std::path::Path, members: &[(&str, Vec<u8>)]) {
    use std::io::Write as _;
    let mut writer = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in members {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap();
}

/// A one-entry WAD in the layout of `docs/formats/wad.md`.
fn wad() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&oag_formats::wad::hash_name("only").to_le_bytes());
    out.extend_from_slice(&64u32.to_le_bytes());
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&4u32.to_le_bytes());
    out.resize(64, 0);
    out.extend_from_slice(b"text");
    out
}

const MANIFEST: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.example"
name = "Example Mod"
version = "1.2.3"
authors = ["A. Modder"]
license = "CC-BY-4.0"
description = "A mod for the tests."
"#;

fn folders(root: &std::path::Path) -> Folders {
    Folders {
        games: root.join("images"),
        dlc: root.join("dlc"),
        dlc_cache: root.join("dlc-cache"),
        mods: root.join("mods"),
        skins: root.join("skins"),
    }
}

/// Checks, asks for a copy and adds `file`, as the chooser's workers do.
fn add_file(file: &std::path::Path, folders: &Folders) -> Added {
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let files = vec![file.to_path_buf()];
    let Checked::Ask { game, files, .. } = check(
        &files,
        folders,
        &[],
        &words,
        &HashMap::new(),
        Choices::new(),
    ) else {
        panic!("{} is asked about", file.display())
    };
    let documents = HashMap::new();
    let adding = Adding {
        folders,
        installed: &[],
        words: &words,
        documents: &documents,
        confirm: &never_asked,
        choose: &never_chosen,
        teams: &Choices::new(),
    };
    copy(&files, Mode::Copy, &Progress::default(), &game, &adding)
}

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|read| {
            read.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn never_chosen(_: Vec<Unteamed>) -> Vec<Choice> {
    panic!("no team is asked for")
}

fn never_asked(_: String, _: Vec<String>) -> bool {
    panic!("a file on a desktop was named in the question already")
}

/// A zipped mod as a picked document is: bytes with a name, no path.
fn document_of(name: &str, members: &[(&str, Vec<u8>)], root: &std::path::Path) -> Box<dyn Source> {
    let staged = root.join("made").join(name);
    std::fs::create_dir_all(staged.parent().unwrap()).unwrap();
    zip_of(&staged, members);
    let bytes = std::fs::read(&staged).unwrap();
    let len = bytes.len() as u64;
    Box::new(StreamSource::new(name, len, move || {
        Ok(Box::new(std::io::Cursor::new(bytes.clone())) as Box<dyn std::io::Read + Send>)
    }))
}

/// Adds a picked document, answering the question with `answer` and noting what it was asked.
fn add_document(
    source: Box<dyn Source>,
    folders: &Folders,
    progress: &Progress,
    answer: impl Fn(&Progress) -> bool,
) -> (Added, Vec<(String, Vec<String>)>) {
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let documents = HashMap::new();
    let asked = std::cell::RefCell::new(Vec::new());
    let confirm = |game: String, notes: Vec<String>| {
        asked.borrow_mut().push((game, notes));
        answer(progress)
    };
    let adding = Adding {
        folders,
        installed: &[],
        words: &words,
        documents: &documents,
        confirm: &confirm,
        choose: &never_chosen,
        teams: &Choices::new(),
    };
    let files = [PathBuf::from("document/x.zip")];
    let added = add_sources(&[source], &files, true, Mode::Copy, progress, "x", &adding);
    (added, asked.into_inner())
}

#[test]
fn a_mod_in_a_picked_zip_is_named_and_goes_in_only_when_the_player_says_so() {
    let root = oag_testdata::scratch::dir("adding-doc-mod");
    let folders = folders(root.path());
    let make = || {
        document_of(
            "download.zip",
            &[("oag-mod.toml", MANIFEST.as_bytes().to_vec())],
            root.path(),
        )
    };
    let (added, asked) = add_document(make(), &folders, &Progress::default(), |_| true);
    let Added::Done { kind, game, .. } = added else {
        panic!("a confirmed mod is added: {added:?}")
    };
    assert_eq!((kind, game.as_str()), (Kind::Mod, "Example Mod"));
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, "Example Mod");
    assert!(
        asked[0].1.join(" ").contains("mod"),
        "the question says it is a mod: {:?}",
        asked[0].1
    );
    assert_eq!(names(&folders.mods), ["download.zip"]);
    assert_eq!(names(&folders.games), Vec::<String>::new(), "no staging");

    let other = oag_testdata::scratch::dir("adding-doc-mod-no");
    let other_folders = self::folders(other.path());
    let folders = other_folders;
    let (added, asked) = add_document(make(), &folders, &Progress::default(), |_| false);
    assert!(matches!(added, Added::Cancelled), "{added:?}");
    assert_eq!(asked.len(), 1);
    for folder in [&folders.games, &folders.dlc, &folders.mods] {
        assert_eq!(names(folder), Vec::<String>::new(), "{}", folder.display());
    }
}

#[test]
fn a_dlc_pack_in_a_picked_zip_is_named_in_the_question_too() {
    let root = oag_testdata::scratch::dir("adding-doc-dlc");
    let folders = folders(root.path());
    let pack = document_of("Pack.zip", &[("UCES00465/PACK9.edat", wad())], root.path());
    let (added, asked) = add_document(pack, &folders, &Progress::default(), |_| true);
    assert!(
        matches!(
            added,
            Added::Done {
                kind: Kind::Dlc,
                ..
            }
        ),
        "{added:?}"
    );
    assert_eq!(asked.len(), 1, "asked once");
    assert!(asked[0].1.join(" ").contains("DLC"), "{:?}", asked[0].1);
    assert_eq!(names(&folders.dlc), ["Pack.zip"]);
}

#[test]
fn a_stopped_wait_for_the_player_leaves_nothing_in_either_staging_folder() {
    let root = oag_testdata::scratch::dir("adding-doc-stop");
    let folders = folders(root.path());
    let make = document_of(
        "download.zip",
        &[("oag-mod.toml", MANIFEST.as_bytes().to_vec())],
        root.path(),
    );
    // The player never answers: the stage is closed (`Jobs::stop`) while the worker waits.
    let (asks, _) = mpsc::channel();
    let (_keep, answers) = mpsc::channel::<Answer>();
    let progress = Progress::default();
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let documents = HashMap::new();
    let waited = std::sync::atomic::AtomicBool::new(false);
    let confirm = |game: String, notes: Vec<String>| {
        waited.store(true, Ordering::Relaxed);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(250));
                progress.cancel.store(true, Ordering::Relaxed);
            });
            matches!(
                ask_player(
                    &asks,
                    &answers,
                    &progress,
                    Question::Confirm { game, notes }
                ),
                Some(Answer::Yes(true))
            )
        })
    };
    let adding = Adding {
        folders: &folders,
        installed: &[],
        words: &words,
        documents: &documents,
        confirm: &confirm,
        choose: &never_chosen,
        teams: &Choices::new(),
    };
    let files = [PathBuf::from("document/x.zip")];
    let added = add_sources(&[make], &files, true, Mode::Copy, &progress, "x", &adding);
    assert!(waited.load(Ordering::Relaxed));
    assert!(matches!(added, Added::Cancelled), "{added:?}");
    for folder in [&folders.games, &folders.dlc, &folders.mods] {
        assert_eq!(names(folder), Vec::<String>::new(), "{}", folder.display());
    }
}

#[test]
fn a_closed_channel_is_a_no() {
    let (asks, _seen) = mpsc::channel();
    let (answers, answered) = mpsc::channel::<Answer>();
    drop(answers);
    let question = Question::Confirm {
        game: "x".to_string(),
        notes: Vec::new(),
    };
    assert!(ask_player(&asks, &answered, &Progress::default(), question).is_none());
}

#[test]
fn a_dlc_pack_on_a_desktop_is_staged_in_its_own_folder_and_priced_there() {
    let root = oag_testdata::scratch::dir("adding-desk-dest");
    let folders = folders(root.path());
    let pack = root.join("Some Pack (DLC).zip");
    zip_of(&pack, &[("UCES00465/PACK9.edat", wad())]);
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let Checked::Ask { plan, .. } = check(
        std::slice::from_ref(&pack),
        &folders,
        &[],
        &words,
        &HashMap::new(),
        Choices::new(),
    ) else {
        panic!("asked")
    };
    assert!(
        plan.same_volume,
        "judged against the DLC folder, which is made"
    );
    assert!(
        !folders.games.exists(),
        "the games folder is not where a pack is staged"
    );
}

#[test]
fn a_dlc_pack_lands_in_the_dlc_folder_and_the_engines_own_scan_lists_it() {
    let root = oag_testdata::scratch::dir("adding-dlc");
    let folders = folders(root.path());
    let pack = root.join("Some Pack (DLC).zip");
    zip_of(&pack, &[("UCES00465/PACK9.edat", wad())]);
    let Added::Done { kind, for_game, .. } = add_file(&pack, &folders) else {
        panic!("a pack is added")
    };
    assert_eq!(kind, Kind::Dlc);
    assert_eq!(for_game, Some(oag_pulse::TITLE.name));
    assert_eq!(names(&folders.dlc), ["Some Pack (DLC).zip"]);
    assert_eq!(
        names(&folders.games),
        Vec::<String>::new(),
        "no staging left"
    );
    assert!(pack.exists(), "a copy keeps the original");
    let cache = root.join("cache");
    let scan = oag_source::dlc::packs_from_defaults(std::slice::from_ref(&folders.dlc), &cache);
    assert_eq!(
        scan.pulse.len(),
        1,
        "the scan finds the pack: {:?}",
        scan.problems
    );
    let again = check(
        &[folders.dlc.join("Some Pack (DLC).zip")],
        &folders,
        &[],
        &oag_ui_screens::shell::launcher::package::Words::default(),
        &HashMap::new(),
        Choices::new(),
    );
    assert!(matches!(again, Checked::Placed), "{again:?}");
}

#[test]
fn a_mod_lands_in_the_mods_folder_and_the_engines_own_search_lists_it() {
    let root = oag_testdata::scratch::dir("adding-mod");
    let folders = folders(root.path());
    let module = root.join("download.oagmod.zip");
    zip_of(&module, &[("oag-mod.toml", MANIFEST.as_bytes().to_vec())]);
    let Added::Done { kind, game, .. } = add_file(&module, &folders) else {
        panic!("a mod is added")
    };
    assert_eq!((kind, game.as_str()), (Kind::Mod, "Example Mod"));
    assert_eq!(names(&folders.mods), ["download.oagmod.zip"]);
    let found = oag_mod::search(std::slice::from_ref(&folders.mods));
    assert_eq!(found.len(), 1);
    let opened = oag_mod::Mod::open(&found[0].path).unwrap();
    assert_eq!(opened.manifest.id, "test.example");
}

#[test]
fn a_file_that_is_nothing_usable_is_refused_before_anything_is_written() {
    let root = oag_testdata::scratch::dir("adding-none");
    let folders = folders(root.path());
    let text = root.join("notes.txt");
    std::fs::write(&text, "hello").unwrap();
    let words = oag_ui_screens::shell::launcher::package::Words::default();
    let checked = check(
        &[text],
        &folders,
        &[],
        &words,
        &HashMap::new(),
        Choices::new(),
    );
    assert!(matches!(checked, Checked::Refused(_)), "{checked:?}");
    for folder in [&folders.games, &folders.dlc, &folders.mods] {
        assert!(!folder.exists(), "{} was made", folder.display());
    }
}

#[test]
fn a_cancelled_add_of_a_pack_leaves_nothing_in_any_folder() {
    let root = oag_testdata::scratch::dir("adding-cancel");
    let folders = folders(root.path());
    let pack = root.join("Some Pack (DLC).zip");
    zip_of(&pack, &[("UCES00465/PACK9.edat", wad())]);
    let words = oag_ui_screens::shell::launcher::package::Words::default();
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
    let progress = Progress::default();
    progress.cancel.store(true, Ordering::Relaxed);
    let added = copy(
        std::slice::from_ref(&pack),
        Mode::Copy,
        &progress,
        "x",
        &adding,
    );
    assert!(matches!(added, Added::Cancelled), "{added:?}");
    assert!(pack.exists(), "a cancelled add keeps the original");
    assert_eq!(names(&folders.dlc), Vec::<String>::new());
    assert_eq!(
        names(&folders.games),
        Vec::<String>::new(),
        "staging removed"
    );
}

mod skin;
mod update;

#[test]
fn a_bare_textures_zip_is_named_for_its_games_and_never_after_the_downloads_folder() {
    let dir = oag_testdata::scratch::dir("adding-two-packs");
    let folders = folders(dir.path());
    let mut asked = Vec::new();
    for (folder, ini) in [
        (
            "Downloads",
            "[games]\nUCUS98712 = textures.ini\nUCUS98612 = textures.ini\n",
        ),
        ("Theirs", "[options]\nversion = 1\n"),
        ("Others", "[options]\nversion = 1\n"),
    ] {
        let from = dir.join(folder);
        std::fs::create_dir_all(&from).unwrap();
        let file = from.join("textures.zip");
        zip_of(&file, &[("textures.ini", ini.as_bytes().to_vec())]);
        let Added::Done { game, .. } = add_file(&file, &folders) else {
            panic!("{folder} is added")
        };
        asked.push(game);
    }
    let mut listed: Vec<String> = oag_mod::search(std::slice::from_ref(&folders.mods))
        .iter()
        .map(|found| {
            oag_mod::Mod::open(&found.path)
                .expect("a listed pack opens")
                .manifest
                .name
        })
        .collect();
    listed.sort();
    assert_eq!(
        asked,
        ["Pulse and Pure textures", "TEXTURES", "TEXTURES (2)"]
    );
    assert_eq!(listed, asked);
}
