//! The workers behind the chooser's add flow: the file window, the judging of the files, the
//! copy, the folder window. Each runs off the frame thread and answers into the
//! [`crate::launcher::Launcher`] the stage polls them from (`launcher::add` holds the state).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use oag_install::{FileSource, Mode, Outcome, Progress, Source};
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
    /// Picked documents are open (the phone's picker): released once nothing reads them.
    documents: bool,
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
                Some(Picked::Documents(files)) => {
                    jobs.documents = true;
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
            jobs.check = Some(Task::spawn("check-files", move || {
                check(&files, &target, &words)
            }));
        }

        if jobs.documents && !jobs.busy() && !launcher.add_holds_files() {
            oag_mobile::documents::release(&dialog::picked_links());
            jobs.documents = false;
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
                oag_mobile::documents::keep_awake(false);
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
            oag_mobile::documents::keep_awake(true);
            let progress = Arc::new(Progress::default());
            let shared = progress.clone();
            let task = Task::spawn("add-game", move || {
                copy(&files, &target, mode, &shared, &words, &game)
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
fn check(files: &[PathBuf], target: &std::path::Path, words: &launcher::package::Words) -> Checked {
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
) -> Added {
    let sources: Vec<FileSource> = match files.iter().map(FileSource::new).collect() {
        Ok(sources) => sources,
        Err(error) => return Added::Failed(error.to_string()),
    };
    let refs: Vec<&dyn Source> = sources.iter().map(|s| s as &dyn Source).collect();
    let accept = |staged: &[PathBuf]| match launcher::verdict(staged, target, words) {
        launcher::Verdict::Game { .. } => Ok(()),
        launcher::Verdict::Refused(lines) => Err(lines.join(" ").trim().to_string()),
    };
    match oag_install::add(&refs, target, mode, progress, &accept) {
        Outcome::Added { files, left_behind } => {
            let paths: Vec<PathBuf> = files.into_iter().filter(|f| listed(f)).collect();
            Added::Done {
                game: game.to_string(),
                rows: launcher::survey(&paths),
                left_behind,
            }
        }
        Outcome::Cancelled => Added::Cancelled,
        Outcome::Failed(why) => Added::Failed(why),
    }
}
