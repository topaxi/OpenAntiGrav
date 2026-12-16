//! The workers behind the chooser's add flow: the file window, the judging of the files, the
//! copy, the folder window. Each runs off the frame thread and answers into the
//! [`crate::launcher::Launcher`] the stage polls them from (`launcher::add` holds the state).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use oag_install::{FileSource, Mode, Outcome, Progress, Source, StreamSource};
use oag_mobile::documents::{self, Document, Trouble};
use oag_thread::Task;

use super::LauncherStage;
use crate::launcher::dialog::{self, Picked};
use crate::launcher::{self, Added, Checked, Folders, Kind};

/// What is in flight.
#[derive(Default)]
pub(super) struct Jobs {
    pick: Option<Task<Picked>>,
    check: Option<Task<Checked>>,
    copy: Option<Copy>,
    folder: Option<Task<bool>>,
    /// Reading the mods again after one was added: what the run's menus are built from.
    register: Option<Task<Option<Box<crate::mods::Mods>>>>,
    /// The documents the phone's picker handed over, by the stand-in path the launcher knows each
    /// by (no file exists there): read as streams, never moved.
    documents: HashMap<PathBuf, Document>,
}

struct Copy {
    task: Task<Added>,
    progress: Arc<Progress>,
    total: u64,
}

impl Jobs {
    /// Whether a worker is running.
    pub(super) fn busy(&self) -> bool {
        self.pick.is_some()
            || self.check.is_some()
            || self.copy.is_some()
            || self.folder.is_some()
            || self.register.is_some()
    }

    /// Stops a copy, for a window that is closing.
    pub(super) fn stop(&self) {
        if let Some(copy) = &self.copy {
            copy.progress.cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl LauncherStage {
    /// Takes what the add workers finished and starts what the player asked for.
    pub(super) fn poll_add(&mut self) {
        let launcher = &mut self.launcher;
        let jobs = &mut self.adding;

        if let Some(mut task) = jobs.register.take_if(|t| t.is_finished()) {
            self.reloaded = task.join().and_then(Result::ok).flatten();
        }
        if let Some(mut task) = jobs.folder.take_if(|t| t.is_finished())
            && task.join().and_then(Result::ok) != Some(true)
        {
            launcher.set_no_folder();
        }
        if jobs.folder.is_none()
            && let Some(folder) = launcher.take_folder_request()
        {
            jobs.folder = Some(Task::spawn("open-folder", move || {
                dialog::open_folder(&folder)
            }));
        }

        if let Some(mut task) = jobs.pick.take_if(|t| t.is_finished()) {
            match task.join().and_then(Result::ok) {
                Some(Picked::Files(files)) => launcher.set_picked(files),
                Some(Picked::Documents(picked)) => {
                    let (files, map) = stand_ins(picked);
                    jobs.documents = map;
                    launcher.set_picked_documents(files);
                }
                Some(Picked::Failed(why)) => launcher.set_pick_failed(why),
                Some(Picked::Nothing) | None => launcher.set_picked(Vec::new()),
                Some(Picked::Unavailable) => launcher.set_no_dialog(),
            }
        }
        if jobs.pick.is_none() && launcher.take_pick_request() {
            let title = launcher.words().say("OAG_ADD_BUTTON_ADD");
            jobs.pick = Some(Task::spawn("pick-files", move || {
                dialog::pick_files(&title)
            }));
        }

        if let Some(mut task) = jobs.check.take_if(|t| t.is_finished()) {
            let checked = task
                .join()
                .and_then(Result::ok)
                .unwrap_or_else(|| Checked::Refused(vec!["the check stopped".to_string()]));
            if let Some(source) = launcher.set_checked(checked) {
                self.picked = Some(source);
            }
        }
        let launcher = &mut self.launcher;
        if jobs.check.is_none()
            && let Some(files) = launcher.take_check_request()
        {
            let folders = launcher.folders().clone();
            let installed = launcher.installed_games();
            let words = launcher.words();
            let documents = jobs.documents.clone();
            jobs.check = Some(Task::spawn("check-files", move || {
                check(&files, &folders, &installed, &words, &documents)
            }));
        }

        if let Some(copy) = &jobs.copy {
            if launcher.copy_cancelled() {
                copy.progress.cancel.store(true, Ordering::Relaxed);
            }
            let done = copy.progress.done.load(Ordering::Relaxed);
            launcher
                .set_copy_percent((done.saturating_mul(100) / copy.total.max(1)).min(100) as u8);
            if copy.task.is_finished() {
                let mut copy = jobs.copy.take().expect("a copy was running");
                documents::keep_awake(false);
                documents::release();
                let added = copy
                    .task
                    .join()
                    .and_then(Result::ok)
                    .unwrap_or_else(|| Added::Failed("the copy stopped".to_string()));
                if matches!(
                    added,
                    Added::Done {
                        kind: Kind::Mod,
                        ..
                    }
                ) {
                    jobs.register = Some(Task::spawn("reload-mods", reload_mods));
                }
                if let Some(source) = launcher.finish_add(added) {
                    self.picked = Some(source);
                }
            }
            return;
        }
        if let Some((files, mode, game, total)) = launcher.take_copy_request() {
            let folders = launcher.folders().clone();
            let installed = launcher.installed_games();
            let words = launcher.words();
            documents::keep_awake(true);
            let progress = Arc::new(Progress::default());
            let shared = progress.clone();
            let documents = jobs.documents.clone();
            let task = Task::spawn("add-game", move || {
                let adding = Adding {
                    folders: &folders,
                    installed: &installed,
                    words: &words,
                    documents: &documents,
                };
                copy(&files, mode, &shared, &game, &adding)
            });
            jobs.copy = Some(Copy {
                task,
                progress,
                total,
            });
        }
        if launcher.take_quit() {
            self.quit = true;
        }
    }
}

/// Judges the files and, for a game, prices the add.
fn check(
    files: &[PathBuf],
    folders: &Folders,
    installed: &[String],
    words: &launcher::package::Words,
    documents: &HashMap<PathBuf, Document>,
) -> Checked {
    let target = folders.games.as_path();
    if files.iter().all(|f| documents.contains_key(f)) {
        return check_documents(files, target, words, documents);
    }
    let inside = |f: &PathBuf, folder: &std::path::Path| {
        f.parent()
            .and_then(|p| std::fs::canonicalize(p).ok())
            .zip(std::fs::canonicalize(folder).ok())
            .is_some_and(|(a, b)| a == b)
    };
    if files.iter().all(|f| inside(f, target)) {
        let rows = launcher::survey(files)
            .into_iter()
            .filter(|row| listed(std::path::Path::new(&row.source)))
            .collect();
        return Checked::Already(rows);
    }
    let verdict = launcher::verdict(files, target, installed, words);
    let folder = match verdict.kind() {
        Some(Kind::Dlc) => Some(&folders.dlc),
        Some(Kind::Mod) => Some(&folders.mods),
        Some(Kind::Game) | None => None,
    };
    if folder.is_some_and(|folder| files.iter().all(|f| inside(f, folder))) {
        return Checked::Placed;
    }
    if let launcher::Verdict::Refused(lines) = verdict {
        return Checked::Refused(lines);
    }
    let sources: Vec<FileSource> = match files.iter().map(FileSource::new).collect() {
        Ok(sources) => sources,
        Err(error) => return Checked::Refused(vec![error.to_string()]),
    };
    let refs: Vec<&dyn Source> = sources.iter().map(|s| s as &dyn Source).collect();
    Checked::Ask {
        files: files.to_vec(),
        game: verdict.name().to_string(),
        plan: oag_install::plan(&refs, target),
        notes: verdict.notes(words),
    }
}

/// The stand-in paths the launcher knows picked documents by: a document's own name under a folder
/// that does not exist, a second one of the same name given ` (2)`.
fn stand_ins(picked: Vec<Document>) -> (Vec<PathBuf>, HashMap<PathBuf, Document>) {
    let mut files = Vec::new();
    let mut map = HashMap::new();
    for document in picked {
        let name = document.name.replace(['/', '\\'], "-");
        let mut path = PathBuf::from("document").join(&name);
        let mut n = 1;
        while map.contains_key(&path) {
            n += 1;
            path = PathBuf::from("document").join(format!("{name} ({n})"));
        }
        files.push(path.clone());
        map.insert(path, document);
    }
    (files, map)
}

/// A document is a stream: only its name and size are known before the copy, so the question
/// carries those, and whether it is a game is judged on the staged copy (`copy`'s `accept`).
fn check_documents(
    files: &[PathBuf],
    target: &std::path::Path,
    words: &launcher::package::Words,
    documents: &HashMap<PathBuf, Document>,
) -> Checked {
    let docs: Vec<&Document> = files.iter().filter_map(|f| documents.get(f)).collect();
    let names: Vec<String> = docs.iter().map(|d| d.name.clone()).collect();
    if let Some(lines) = launcher::name_verdict(&names, words) {
        return Checked::Refused(lines);
    }
    let sources = sources_for(files, documents, words);
    let refs: Vec<&dyn Source> = sources.iter().map(|s| s.as_ref()).collect();
    let game = names
        .first()
        .map(|n| {
            n.rsplit_once('.')
                .map_or(n.as_str(), |(stem, _)| stem)
                .to_string()
        })
        .unwrap_or_default();
    let is_mod = names
        .iter()
        .all(|n| n.to_ascii_lowercase().ends_with(".oagmod"));
    Checked::Ask {
        files: files.to_vec(),
        game,
        plan: oag_install::plan(&refs, target),
        notes: if is_mod {
            vec![words.say("OAG_ADD_KIND_MOD")]
        } else {
            Vec::new()
        },
    }
}

/// `trouble` as the error whose text ends up in the player's failure line.
fn spoken(trouble: Trouble, words: &launcher::package::Words) -> std::io::Error {
    std::io::Error::other(launcher::trouble_reason(trouble, words))
}

/// A document's stream, its failures in the player's words and the system's in the log.
struct Spoken<R> {
    reader: R,
    words: launcher::package::Words,
}

impl<R: std::io::Read> std::io::Read for Spoken<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.reader.read(buf).map_err(|why| {
            log::warn!("a picked document stopped before its end: {why}");
            spoken(Trouble::Read, &self.words)
        })
    }
}

/// A source for each path: a picked document is read as a stream, anything else is a file.
fn sources_for(
    files: &[PathBuf],
    documents: &HashMap<PathBuf, Document>,
    words: &launcher::package::Words,
) -> Vec<Box<dyn Source>> {
    files
        .iter()
        .filter_map(|f| {
            if let Some(document) = documents.get(f) {
                let (uri, words) = (document.uri.clone(), words.clone());
                Some(Box::new(StreamSource::new(
                    document.name.clone(),
                    document.len,
                    move || {
                        let reader = documents::open_reader(&uri)
                            .map_err(|trouble| spoken(trouble, &words))?;
                        Ok(Box::new(Spoken {
                            reader,
                            words: words.clone(),
                        }) as Box<dyn std::io::Read + Send>)
                    },
                )) as Box<dyn Source>)
            } else {
                FileSource::new(f)
                    .ok()
                    .map(|s| Box::new(s) as Box<dyn Source>)
            }
        })
        .collect()
}

/// A file the chooser lists as a row: a disc image, a Vita package, an Omega game package.
fn listed(path: &std::path::Path) -> bool {
    (oag_source::source::is_container(path) && oag_source::source::is_listed(path))
        || oag_source::source::is_listed_ps4_package(path)
}

/// Why a mod found in a picked document is not added: a document is read only after its copy, so
/// the question could not say it was a mod, and a mod runs code. Named with the project's own
/// ending, `.oagmod`, the question has said so already.
fn unannounced_mod(
    verdict: &launcher::Verdict,
    staged: &[PathBuf],
    from_document: bool,
    words: &launcher::package::Words,
) -> Option<String> {
    let launcher::Verdict::Mod { name, .. } = verdict else {
        return None;
    };
    let announced = staged.iter().all(|f| {
        f.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("oagmod"))
    });
    (from_document && !announced).then(|| {
        words
            .say("OAG_ADD_MOD_RENAME")
            .replace("{name}", name)
            .trim_end_matches('.')
            .to_string()
    })
}

/// What the copy worker judges and places by.
struct Adding<'a> {
    folders: &'a Folders,
    installed: &'a [String],
    words: &'a launcher::package::Words,
    documents: &'a HashMap<PathBuf, Document>,
}

fn copy(files: &[PathBuf], mode: Mode, progress: &Progress, game: &str, adding: &Adding) -> Added {
    let Adding {
        folders,
        installed,
        words,
        documents,
    } = adding;
    let sources = sources_for(files, documents, words);
    if sources.len() != files.len() {
        return Added::Failed("a file cannot be read".to_string());
    }
    let refs: Vec<&dyn Source> = sources.iter().map(|s| s.as_ref()).collect();
    // What it turned out to be, once the copy is read: a picked document was asked about by file
    // name, and which folder it goes in is only known now.
    let judged = std::cell::RefCell::new(None);
    let from_document = files.iter().any(|f| documents.contains_key(f));
    let judge = |staged: &[PathBuf]| {
        let verdict = launcher::verdict(staged, &folders.games, installed, words);
        if let Some(why) = unannounced_mod(&verdict, staged, from_document, words) {
            return Err(why);
        }
        let folder = match verdict.kind() {
            Some(Kind::Game) => folders.games.clone(),
            Some(Kind::Dlc) => folders.dlc.clone(),
            Some(Kind::Mod) => folders.mods.clone(),
            // The sentence this goes into ends with its own full stop.
            None => {
                let launcher::Verdict::Refused(lines) = &verdict else {
                    unreachable!("a verdict with no kind is a refusal")
                };
                return Err(lines.join(" ").trim().trim_end_matches('.').to_string());
            }
        };
        *judged.borrow_mut() = Some(verdict);
        Ok(folder)
    };
    match oag_install::add_into(&refs, &folders.games, mode, progress, &judge) {
        Outcome::Added { files, left_behind } => {
            let verdict = judged.into_inner();
            // What the player is told was added, which is not always where it went.
            let kind = match &verdict {
                Some(launcher::Verdict::Dlc { .. }) => Kind::Dlc,
                Some(launcher::Verdict::Mod { .. }) => Kind::Mod,
                _ => Kind::Game,
            };
            let (rows, for_game) = match &verdict {
                Some(launcher::Verdict::Dlc { game, .. }) => (Vec::new(), Some(*game)),
                Some(launcher::Verdict::Mod { .. }) => (Vec::new(), None),
                _ => {
                    let paths: Vec<PathBuf> = files.into_iter().filter(|f| listed(f)).collect();
                    (launcher::survey(&paths), None)
                }
            };
            Added::Done {
                kind,
                game: verdict
                    .as_ref()
                    .map(|v| v.name().to_string())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| game.to_string()),
                rows,
                for_game,
                left_behind,
            }
        }
        Outcome::Cancelled => Added::Cancelled,
        Outcome::Failed(why) => Added::Failed(why),
    }
}

/// The mods read again, so one just added is in the menus the run builds and its fallback entries
/// are part of the archives every title opens (as at the start of the run, and as a switch on the
/// MODS page mounts them).
fn reload_mods() -> Option<Box<crate::mods::Mods>> {
    match crate::mods::Mods::load_for_profile() {
        Ok(mods) => {
            mods.for_loads().register();
            Some(Box::new(mods))
        }
        Err(why) => {
            log::warn!("mods: the added mod is not in this run's menus: {why:#}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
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
        let words = launcher::package::Words::default();
        let Checked::Ask { game, plan, .. } = check(
            &files,
            &Folders {
                games: to.to_path_buf(),
                ..Folders::default()
            },
            &[],
            &words,
            &map,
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
        let words = launcher::package::Words::default();
        let Checked::Refused(lines) = check(
            &files,
            &Folders {
                games: to.to_path_buf(),
                ..Folders::default()
            },
            &[],
            &words,
            &map,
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
            mods: root.join("mods"),
        }
    }

    /// Checks, asks for a copy and adds `file`, as the chooser's workers do.
    fn add_file(file: &std::path::Path, folders: &Folders) -> Added {
        let words = launcher::package::Words::default();
        let files = vec![file.to_path_buf()];
        let Checked::Ask { game, .. } = check(&files, folders, &[], &words, &HashMap::new()) else {
            panic!("{} is asked about", file.display())
        };
        let documents = HashMap::new();
        let adding = Adding {
            folders,
            installed: &[],
            words: &words,
            documents: &documents,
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

    #[test]
    fn a_mod_in_a_picked_document_is_added_only_when_named_as_a_mod() {
        let words = launcher::package::Words::default();
        let module = launcher::Verdict::Mod {
            name: "Example Mod".to_string(),
            texture_pack: false,
            code: true,
        };
        let zip = [PathBuf::from("staging/x.zip")];
        let oagmod = [PathBuf::from("staging/x.OAGMOD")];
        let why = unannounced_mod(&module, &zip, true, &words).expect("a zip document is refused");
        assert!(why.contains("Example Mod") && !why.ends_with('.'), "{why}");
        assert!(unannounced_mod(&module, &oagmod, true, &words).is_none());
        assert!(
            unannounced_mod(&module, &zip, false, &words).is_none(),
            "a file on a desktop was announced in the question"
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
            &launcher::package::Words::default(),
            &HashMap::new(),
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
        let words = launcher::package::Words::default();
        let checked = check(&[text], &folders, &[], &words, &HashMap::new());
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
        let words = launcher::package::Words::default();
        let documents = HashMap::new();
        let adding = Adding {
            folders: &folders,
            installed: &[],
            words: &words,
            documents: &documents,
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
}
