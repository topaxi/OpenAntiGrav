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
use crate::launcher::{self, Added, Checked};

/// What is in flight.
#[derive(Default)]
pub(super) struct Jobs {
    pick: Option<Task<Picked>>,
    check: Option<Task<Checked>>,
    copy: Option<Copy>,
    folder: Option<Task<bool>>,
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
        self.pick.is_some() || self.check.is_some() || self.copy.is_some() || self.folder.is_some()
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
            let target = launcher.games_folder().to_path_buf();
            let words = launcher.words();
            let documents = jobs.documents.clone();
            jobs.check = Some(Task::spawn("check-files", move || {
                check(&files, &target, &words, &documents)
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
                if let Some(source) = launcher.finish_add(added) {
                    self.picked = Some(source);
                }
            }
            return;
        }
        if let Some((files, mode, game, total)) = launcher.take_copy_request() {
            let target = launcher.games_folder().to_path_buf();
            let words = launcher.words();
            documents::keep_awake(true);
            let progress = Arc::new(Progress::default());
            let shared = progress.clone();
            let documents = jobs.documents.clone();
            let task = Task::spawn("add-game", move || {
                copy(&files, &target, mode, &shared, &words, &game, &documents)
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
    target: &std::path::Path,
    words: &launcher::package::Words,
    documents: &HashMap<PathBuf, Document>,
) -> Checked {
    if files.iter().all(|f| documents.contains_key(f)) {
        return check_documents(files, target, words, documents);
    }
    let inside = |f: &PathBuf| {
        f.parent()
            .and_then(|p| std::fs::canonicalize(p).ok())
            .zip(std::fs::canonicalize(target).ok())
            .is_some_and(|(a, b)| a == b)
    };
    if files.iter().all(inside) {
        let rows = launcher::survey(files)
            .into_iter()
            .filter(|row| listed(std::path::Path::new(&row.source)))
            .collect();
        return Checked::Already(rows);
    }
    match launcher::verdict(files, target, words) {
        launcher::Verdict::Refused(lines) => Checked::Refused(lines),
        launcher::Verdict::Game { name } => {
            let sources: Vec<FileSource> = match files.iter().map(FileSource::new).collect() {
                Ok(sources) => sources,
                Err(error) => return Checked::Refused(vec![error.to_string()]),
            };
            let refs: Vec<&dyn Source> = sources.iter().map(|s| s as &dyn Source).collect();
            Checked::Ask {
                files: files.to_vec(),
                game: name,
                plan: oag_install::plan(&refs, target),
            }
        }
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
    Checked::Ask {
        files: files.to_vec(),
        game,
        plan: oag_install::plan(&refs, target),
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

fn copy(
    files: &[PathBuf],
    target: &std::path::Path,
    mode: Mode,
    progress: &Progress,
    words: &launcher::package::Words,
    game: &str,
    documents: &HashMap<PathBuf, Document>,
) -> Added {
    let sources = sources_for(files, documents, words);
    if sources.len() != files.len() {
        return Added::Failed("a file cannot be read".to_string());
    }
    let refs: Vec<&dyn Source> = sources.iter().map(|s| s.as_ref()).collect();
    // The title's own name, once the copy is read: a picked document was asked about by file name.
    let named = std::cell::RefCell::new(None);
    let accept = |staged: &[PathBuf]| match launcher::verdict(staged, target, words) {
        launcher::Verdict::Game { name } => {
            *named.borrow_mut() = Some(name);
            Ok(())
        }
        // The sentence this goes into ends with its own full stop.
        launcher::Verdict::Refused(lines) => {
            Err(lines.join(" ").trim().trim_end_matches('.').to_string())
        }
    };
    match oag_install::add(&refs, target, mode, progress, &accept) {
        Outcome::Added { files, left_behind } => {
            let paths: Vec<PathBuf> = files.into_iter().filter(|f| listed(f)).collect();
            Added::Done {
                game: named.into_inner().unwrap_or_else(|| game.to_string()),
                rows: launcher::survey(&paths),
                left_behind,
            }
        }
        Outcome::Cancelled => Added::Cancelled,
        Outcome::Failed(why) => Added::Failed(why),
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
        let Checked::Ask { game, plan, .. } = check(&files, to.path(), &words, &map) else {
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
        let Checked::Refused(lines) = check(&files, to.path(), &words, &map) else {
            panic!("a picture is not a game")
        };
        assert!(lines.join(" ").contains("holiday.jpg"), "{lines:?}");
    }
}
