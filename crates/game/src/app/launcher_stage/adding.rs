//! The workers behind the chooser's add flow: the file window, the judging of the files, the
//! copy, the folder window. Each runs off the frame thread and answers into the
//! [`crate::launcher::Launcher`] the stage polls them from (`launcher::add` holds the state).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc;

use oag_install::{FileSource, Folder, Job, Mode, Outcome, Progress, Source, StreamSource};
use oag_mobile::documents::{self, Document, Trouble};
use oag_thread::Task;

use super::LauncherStage;
use crate::launcher::dialog::{self, Picked};
use crate::launcher::{
    self, Added, Checked, Choice, Choices, CopyRequest, Folders, Kind, Unteamed,
};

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
    /// Keeping and reading the files the player uses where they are.
    in_place: Option<Task<(Vec<oag_ui_screens::shell::launcher::Candidate>, Vec<String>)>>,
    /// The folder picker, then reading what is in the folder.
    games_folder: Option<Task<Option<Vec<oag_ui_screens::shell::launcher::Candidate>>>>,
}

struct Copy {
    task: Task<Added>,
    progress: Arc<Progress>,
    total: u64,
    /// What the worker asks the player, once the staged file is read and is a mod or DLC.
    asks: mpsc::Receiver<Question>,
    /// The player's answer, which the worker waits for.
    answers: mpsc::Sender<Answer>,
}

/// What a copy worker puts to the player: the name and the notes the desktop's question carries.
enum Question {
    /// Whether what the copy turned out to be goes in.
    Confirm { game: String, notes: Vec<String> },
    /// Which teams the skins that name none are for.
    Teams(Vec<Unteamed>),
}

/// What the player said to a [`Question`].
enum Answer {
    Yes(bool),
    /// The teams named, in the order asked: short when the player backed out.
    Teams(Vec<Choice>),
}

/// How often a worker waiting for the player looks at the cancel flag.
const WAIT_STEP: std::time::Duration = std::time::Duration::from_millis(100);

/// The worker's side of the question: sends it, then waits for the answer. A cancel, a gone stage
/// or a closed channel is a no. The frame thread never waits here.
fn ask_player(
    asks: &mpsc::Sender<Question>,
    answers: &mpsc::Receiver<Answer>,
    progress: &Progress,
    question: Question,
) -> Option<Answer> {
    asks.send(question).ok()?;
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            return None;
        }
        match answers.recv_timeout(WAIT_STEP) {
            Ok(answer) => return Some(answer),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    }
}

impl Jobs {
    /// Whether a worker is running.
    pub(super) fn busy(&self) -> bool {
        self.pick.is_some()
            || self.check.is_some()
            || self.copy.is_some()
            || self.folder.is_some()
            || self.register.is_some()
            || self.in_place.is_some()
            || self.games_folder.is_some()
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
        self.poll_shared();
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
            && let Some((files, teams)) = launcher.take_check_request()
        {
            let folders = launcher.folders().clone();
            let installed = launcher.installed_games();
            let words = launcher.words().clone();
            let documents = jobs.documents.clone();
            jobs.check = Some(Task::spawn("check-files", move || {
                check(&files, &folders, &installed, &words, &documents, teams)
            }));
        }

        if let Some(copy) = &jobs.copy {
            if launcher.copy_cancelled() {
                copy.progress.cancel.store(true, Ordering::Relaxed);
            }
            match copy.asks.try_recv() {
                Ok(Question::Confirm { game, notes }) => launcher.set_confirm(game, notes),
                Ok(Question::Teams(pictures)) => launcher.set_team_question(pictures),
                Err(_) => {}
            }
            if let Some(answer) = launcher.take_confirm_answer() {
                let _ = copy.answers.send(Answer::Yes(answer));
            }
            if let Some(teams) = launcher.take_team_answer() {
                let _ = copy.answers.send(Answer::Teams(teams));
            }
            let done = copy.progress.done.load(Ordering::Relaxed);
            let total = copy.progress.total.load(Ordering::Relaxed).max(copy.total);
            launcher.set_copy_percent((done.saturating_mul(100) / total.max(1)).min(100) as u8);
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
        if let Some(CopyRequest {
            files,
            mode,
            game,
            total,
            teams,
        }) = launcher.take_copy_request()
        {
            let folders = launcher.folders().clone();
            let installed = launcher.installed_games();
            let words = launcher.words().clone();
            documents::keep_awake(true);
            let progress = Arc::new(Progress::default());
            let shared = progress.clone();
            let documents = jobs.documents.clone();
            let (ask, asks) = mpsc::channel();
            let (answers, answered) = mpsc::channel();
            let task = Task::spawn("add-game", move || {
                let confirm = |game: String, notes: Vec<String>| {
                    let question = Question::Confirm { game, notes };
                    let answer = ask_player(&ask, &answered, &shared, question);
                    matches!(answer, Some(Answer::Yes(true)))
                };
                let choose = |pictures: Vec<Unteamed>| {
                    let question = Question::Teams(pictures);
                    match ask_player(&ask, &answered, &shared, question) {
                        Some(Answer::Teams(teams)) => teams,
                        _ => Vec::new(),
                    }
                };
                let adding = Adding {
                    folders: &folders,
                    installed: &installed,
                    words: &words,
                    documents: &documents,
                    confirm: &confirm,
                    choose: &choose,
                    teams: &teams,
                };
                copy(&files, mode, &shared, &game, &adding)
            });
            jobs.copy = Some(Copy {
                task,
                progress,
                total,
                asks,
                answers,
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
    words: &oag_ui_screens::shell::launcher::package::Words,
    documents: &HashMap<PathBuf, Document>,
    teams: Choices,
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
    let verdict = launcher::verdict(files, target, installed, words, &teams);
    if let launcher::Verdict::Unteamed(mut pictures) = verdict {
        // One already in a team's folder is listed where it lies.
        let listed = pictures.iter().all(|picture| {
            under(&picture.file, &folders.skins)
                && picture.file.parent().is_some_and(|dir| {
                    let folder = dir.file_name().unwrap_or_default();
                    picture.games.iter().any(|game| {
                        game.teams
                            .iter()
                            .any(|(id, _)| folder.eq_ignore_ascii_case(id))
                    })
                })
        });
        return if listed {
            Checked::Placed
        } else {
            launcher::offer_downloadable(&mut pictures, folders);
            Checked::Teams {
                files: files.to_vec(),
                pictures,
            }
        };
    }
    let folder = extra_folder(verdict.kind(), folders);
    // Anywhere under the skins folder is read where it lies.
    // One the player just named a team for has still to go to that team's folder.
    let placed = if verdict.kind() == Some(Kind::Skin) {
        files
            .iter()
            .all(|f| under(f, &folders.skins) && !teams.contains_key(f))
    } else {
        folder.is_some_and(|folder| files.iter().all(|f| inside(f, folder)))
    };
    if placed {
        return Checked::Placed;
    }
    if let launcher::Verdict::Refused(lines) = verdict {
        return Checked::Refused(lines);
    }
    // A skin's info file goes with its picture.
    let files = if verdict.kind() == Some(Kind::Skin) {
        launcher::with_info(files)
    } else {
        files.to_vec()
    };
    let sources: Vec<FileSource> = match files.iter().map(FileSource::new).collect() {
        Ok(sources) => sources,
        Err(error) => return Checked::Refused(vec![error.to_string()]),
    };
    let refs: Vec<&dyn Source> = sources.iter().map(|s| s as &dyn Source).collect();
    let mut plan = oag_install::plan(&refs, folder.unwrap_or(target));
    let mut notes = verdict.notes(words);
    if verdict.kind() == Some(Kind::Game) {
        for update in launcher::updates_beside(&files, target) {
            let line = words.say("OAG_ADD_WITH_UPDATE");
            if plan.include(&update.path, target) && !notes.contains(&line) {
                notes.push(line);
            }
        }
    }
    Checked::Ask {
        files,
        game: verdict.name().to_string(),
        plan,
        notes,
        teams,
    }
}

/// Whether `file` lies anywhere under `folder`.
fn under(file: &std::path::Path, folder: &std::path::Path) -> bool {
    std::fs::canonicalize(file)
        .ok()
        .zip(std::fs::canonicalize(folder).ok())
        .is_some_and(|(file, folder)| file.starts_with(folder))
}

/// Where a DLC pack, a mod or a skin is staged, which is not the games folder.
fn extra_folder(kind: Option<Kind>, folders: &Folders) -> Option<&std::path::Path> {
    match kind {
        Some(Kind::Dlc) => Some(&folders.dlc),
        Some(Kind::Mod) => Some(&folders.mods),
        Some(Kind::Skin | Kind::Skins) => Some(&folders.skins),
        Some(Kind::Game) | None => None,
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
    words: &oag_ui_screens::shell::launcher::package::Words,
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
        notes: Vec::new(),
        teams: Choices::new(),
    }
}

/// `trouble` as the error whose text ends up in the player's failure line.
fn spoken(
    trouble: Trouble,
    words: &oag_ui_screens::shell::launcher::package::Words,
) -> std::io::Error {
    std::io::Error::other(launcher::trouble_reason(trouble, words))
}

/// A document's stream, its failures in the player's words and the system's in the log.
struct Spoken<R> {
    reader: R,
    words: oag_ui_screens::shell::launcher::package::Words,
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
    words: &oag_ui_screens::shell::launcher::package::Words,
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

/// What the copy worker judges and places by.
struct Adding<'a> {
    folders: &'a Folders,
    installed: &'a [String],
    words: &'a oag_ui_screens::shell::launcher::package::Words,
    documents: &'a HashMap<PathBuf, Document>,
    /// Asks the player whether a staged mod or DLC pack, found in a picked document, goes in
    /// (what it is could not be said before the copy). Called on the worker; it waits.
    confirm: &'a dyn Fn(String, Vec<String>) -> bool,
    /// Asks the player which teams skins naming none are for.
    choose: &'a dyn Fn(Vec<Unteamed>) -> Vec<Choice>,
    /// The teams picked before the copy.
    teams: &'a Choices,
}

fn copy(files: &[PathBuf], mode: Mode, progress: &Progress, game: &str, adding: &Adding) -> Added {
    let sources = sources_for(files, adding.documents, adding.words);
    if sources.len() != files.len() {
        return Added::Failed("a file cannot be read".to_string());
    }
    let from_document = files.iter().any(|f| adding.documents.contains_key(f));
    add_sources(&sources, files, from_document, mode, progress, game, adding)
}

/// Moves each skin the player named a team for into that team's folder, when the copy put it
/// beside the folders.
fn put_in_teams(placed: &mut [PathBuf], chosen: &[Option<Choice>], skins: &std::path::Path) {
    for (i, choice) in chosen.iter().enumerate() {
        let Some(choice) = choice else {
            continue;
        };
        let team = skins.join(choice.folder).join(&choice.team);
        let Some(picture) = placed
            .get(i)
            .filter(|p| p.parent() != Some(&*team))
            .cloned()
        else {
            continue;
        };
        if let Some((moved, info)) = launcher::into_team(&picture, &team) {
            placed[i] = moved;
            if let Some(info) = info {
                let before = picture.with_extension("toml");
                if let Some(at) = placed.iter().position(|p| *p == before) {
                    placed[at] = info;
                }
            }
        }
    }
}

/// [`copy`] over sources already opened: a test supplies a document's bytes here.
fn add_sources(
    sources: &[Box<dyn Source>],
    files: &[PathBuf],
    from_document: bool,
    mode: Mode,
    progress: &Progress,
    game: &str,
    adding: &Adding,
) -> Added {
    let Adding {
        folders,
        installed,
        words,
        confirm,
        choose,
        teams,
        ..
    } = adding;
    let refs: Vec<&dyn Source> = sources.iter().map(|s| s.as_ref()).collect();
    // What it turned out to be, once the copy is read: a picked document was asked about by file
    // name, and which folder it goes in is only known now.
    let judged = std::cell::RefCell::new(None);
    // The team of each source, by its place in the list; a source left out of the answers is a
    // skin the player backed out of.
    let chosen = std::cell::RefCell::new(
        files
            .iter()
            .map(|file| teams.get(file).cloned())
            .collect::<Vec<_>>(),
    );
    let dropped = std::cell::RefCell::new(Vec::new());
    let judge = |staged: &[PathBuf]| {
        let at = |file: &PathBuf| staged.iter().position(|each| each == file);
        let known: Choices = staged
            .iter()
            .zip(chosen.borrow().iter())
            .filter_map(|(file, choice)| Some((file.clone(), choice.clone()?)))
            .collect();
        let mut verdict = launcher::verdict(staged, &folders.games, installed, words, &known);
        let mut asked = false;
        if let launcher::Verdict::Unteamed(pictures) = &verdict {
            asked = true;
            let mut asked_of = pictures.clone();
            launcher::offer_downloadable(&mut asked_of, folders);
            let answers = choose(asked_of);
            let mut known = known;
            let mut left_out = Vec::new();
            for (n, picture) in pictures.iter().enumerate() {
                match answers.get(n) {
                    Some(choice) => {
                        known.insert(picture.file.clone(), choice.clone());
                        if let Some(i) = at(&picture.file) {
                            chosen.borrow_mut()[i] = Some(choice.clone());
                        }
                    }
                    None => left_out.extend(at(&picture.file)),
                }
            }
            let kept: Vec<PathBuf> = staged
                .iter()
                .enumerate()
                .filter(|(i, _)| !left_out.contains(i))
                .map(|(_, file)| file.clone())
                .collect();
            if kept.is_empty() {
                progress.cancel.store(true, Ordering::Relaxed);
                return Err(String::new());
            }
            verdict = launcher::verdict(&kept, &folders.games, installed, words, &known);
            *dropped.borrow_mut() = left_out;
        }
        if from_document
            && !asked
            && matches!(verdict.kind(), Some(Kind::Dlc | Kind::Mod | Kind::Skin))
        {
            let sure = confirm(verdict.name().to_string(), verdict.notes(words));
            if !sure {
                progress.cancel.store(true, Ordering::Relaxed);
                return Err(String::new());
            }
        }
        let folder = match verdict.kind() {
            Some(Kind::Game) => folders.games.clone(),
            Some(Kind::Dlc) => folders.dlc.clone(),
            Some(Kind::Mod) => folders.mods.clone(),
            Some(Kind::Skin | Kind::Skins) => match &verdict {
                launcher::Verdict::Skin { folder, .. } => folders.skins.join(folder),
                _ => unreachable!("only a skin's verdict is a skin"),
            },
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
    // A file whose kind is known before the copy is staged on the drive it goes to; a document is
    // staged in the games folder, and copied again if its folder is on another drive.
    // A picked document has no path, so nothing lies beside it.
    let mut updates = Vec::new();
    let staging_in = if from_document {
        &folders.games
    } else {
        let known = launcher::verdict(files, &folders.games, installed, words, teams);
        if known.kind() == Some(Kind::Game) {
            updates = launcher::updates_beside(files, &folders.games);
        }
        extra_folder(known.kind(), folders).unwrap_or(&folders.games)
    };
    let still: Vec<_> = updates
        .iter()
        .map(|update| move |path: &std::path::Path| update.is_at(path))
        .collect();
    let beside: Vec<Folder> = updates
        .iter()
        .zip(&still)
        .map(|(update, accept)| Folder {
            path: update.path.clone(),
            accept,
        })
        .collect();
    let job = Job {
        sources: &refs,
        folders: &beside,
        mode,
        progress,
        judge: &judge,
    };
    match oag_install::add_into(&job, staging_in) {
        Outcome::Added {
            files: mut placed,
            left_behind,
            skipped,
        } => {
            put_in_teams(&mut placed, &chosen.into_inner(), &folders.skins);
            // Only a picked document is dropped this late, and this is our copy of it: a file
            // of the player's is never removed.
            for i in dropped.into_inner().into_iter().filter(|_| from_document) {
                if let Err(why) = std::fs::remove_file(&placed[i]) {
                    log::warn!("{}: not removed: {why}", placed[i].display());
                }
            }
            for (folder, why) in &skipped {
                log::warn!(
                    "the update {} was not added ({why}); the game is, and every original stays",
                    folder.display()
                );
            }
            for update in &updates {
                if !skipped.iter().any(|(path, _)| *path == update.path) {
                    log::info!(
                        "the update {} was added with its game",
                        update.path.display()
                    );
                }
            }
            let verdict = judged.into_inner();
            // What the player is told was added, which is not always where it went.
            let kind = match &verdict {
                Some(launcher::Verdict::Dlc { .. }) => Kind::Dlc,
                Some(launcher::Verdict::Mod { .. }) => Kind::Mod,
                Some(launcher::Verdict::Skin { count: 1, .. }) => Kind::Skin,
                Some(launcher::Verdict::Skin { .. }) => Kind::Skins,
                _ => Kind::Game,
            };
            // A mod is named by where it lies now, not by where it was staged.
            let settled = (kind == Kind::Mod).then(|| {
                let originals = if from_document { &[][..] } else { files };
                launcher::settle_packs(originals, placed.clone())
            });
            if matches!(kind, Kind::Skin | Kind::Skins) {
                launcher::settle_skins(placed.clone());
            }
            let added_names = settled.as_deref().and_then(launcher::placed_names);
            let (rows, for_game) = match &verdict {
                Some(launcher::Verdict::Dlc { game, .. }) => (Vec::new(), Some(*game)),
                Some(launcher::Verdict::Mod { .. } | launcher::Verdict::Skin { .. }) => {
                    (Vec::new(), None)
                }
                _ => {
                    let paths: Vec<PathBuf> = placed.into_iter().filter(|f| listed(f)).collect();
                    (launcher::survey(&paths), None)
                }
            };
            let several = match &verdict {
                Some(launcher::Verdict::Skin { count, .. }) if *count > 1 => {
                    Some(count.to_string())
                }
                _ => None,
            };
            Added::Done {
                kind,
                game: several
                    .or(added_names)
                    .or_else(|| verdict.as_ref().map(|v| v.name().to_string()))
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| game.to_string()),
                rows,
                for_game,
                left_behind,
                without_update: !skipped.is_empty(),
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

mod shared;

#[cfg(test)]
mod tests;
