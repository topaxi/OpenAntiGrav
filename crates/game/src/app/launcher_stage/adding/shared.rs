//! The workers for games read where they are: keeping a picked file or folder,
//! registering it and seeing what is in it. Each asks other apps, so none runs
//! on the frame thread.

use std::collections::HashMap;
use std::path::PathBuf;

use oag_mobile::documents::{self, Document};
use oag_mobile::shared;
use oag_thread::Task;
use oag_ui_screens::shell::launcher::package::Words;

use super::{LauncherStage, listed};
use crate::launcher;
use crate::shared_games;
use oag_ui_screens::shell::launcher::Candidate;

impl LauncherStage {
    pub(super) fn poll_shared(&mut self) {
        let launcher = &mut self.launcher;
        let jobs = &mut self.adding;
        launcher.open_gone();
        if let Some(key) = launcher.take_forget_request() {
            match shared::forget(&key) {
                Ok(()) => launcher.forget_row(&key),
                Err(why) => log::warn!("a gone game stayed on the list: {why}"),
            }
        }
        if let Some(mut task) = jobs.in_place.take_if(|t| t.is_finished()) {
            let (rows, why) = task.join().and_then(Result::ok).unwrap_or_else(|| {
                (
                    Vec::new(),
                    vec![launcher.words().say("OAG_ADD_FILE_UNREADABLE")],
                )
            });
            launcher.finish_in_place(rows, why);
        }
        if jobs.in_place.is_none()
            && let Some(files) = launcher.take_in_place_request()
        {
            let documents = jobs.documents.clone();
            let words = launcher.words().clone();
            jobs.in_place = Some(Task::spawn("use-in-place", move || {
                use_in_place(&files, &documents, &words)
            }));
        }
        if let Some(mut task) = jobs.games_folder.take_if(|t| t.is_finished()) {
            match task.join().and_then(Result::ok).flatten() {
                Some(rows) => launcher.finish_games_folder(rows),
                None => launcher.cancel_games_folder(),
            }
        }
        if jobs.games_folder.is_none() && launcher.take_games_folder_request() {
            let known: Vec<String> = launcher.rows().iter().map(|r| r.source.clone()).collect();
            jobs.games_folder = Some(Task::spawn("add-games-folder", move || {
                add_games_folder(&known)
            }));
        }
    }
}

/// The rows of the registered `paths` that are games, the ones the player also
/// has as files of their own left out.
fn games_among(paths: &[PathBuf]) -> Vec<Candidate> {
    let paths: Vec<PathBuf> = paths.iter().filter(|p| listed(p)).cloned().collect();
    shared_games::shown(launcher::survey(&paths))
}

/// Keeps the picked `files`, registers them and reads them: the games among them,
/// else what to say.
fn use_in_place(
    files: &[PathBuf],
    documents: &HashMap<PathBuf, Document>,
    words: &Words,
) -> (Vec<Candidate>, Vec<String>) {
    let failed = |id: &str| (Vec::new(), vec![words.say(id)]);
    let picked: Vec<&Document> = files.iter().filter_map(|f| documents.get(f)).collect();
    let uris: Vec<String> = picked.iter().map(|d| d.uri.clone()).collect();
    let names: Vec<String> = picked.iter().map(|d| d.name.clone()).collect();
    if let Err(why) = shared::use_in_place(&uris, &names) {
        log::warn!("the picked files cannot be kept: {why}");
        return failed("OAG_ADD_FILE_WONT_OPEN");
    }
    let list = match shared::list() {
        Ok(list) => list,
        Err(why) => {
            log::warn!("the games read in place could not be listed: {why}");
            return failed("OAG_ADD_FILE_UNREADABLE");
        }
    };
    shared_games::mount(&list, shared::open);
    let mine: Vec<&shared::Shared> = list
        .iter()
        .filter(|g| uris.iter().any(|uri| g.key == format!("doc:{uri}")))
        .collect();
    let paths: Vec<PathBuf> = mine.iter().map(|g| shared_games::path_of(g)).collect();
    // Not `games_among`: a file picked by hand is reported even when the player
    // also has a copy, and a refused one says why.
    let (rows, refused): (Vec<Candidate>, Vec<Candidate>) = launcher::survey(
        &paths
            .iter()
            .filter(|p| listed(p))
            .cloned()
            .collect::<Vec<_>>(),
    )
    .into_iter()
    .partition(Candidate::is_selectable);
    if rows.is_empty() {
        for game in mine {
            if let Err(why) = shared::forget(&game.key) {
                log::warn!("a file that is no game stayed on the list: {why}");
            }
            oag_disc::mount::unregister(&shared_games::path_of(game));
        }
        return match refused
            .iter()
            .find_map(oag_ui_screens::shell::launcher::advice)
        {
            Some(why) => (Vec::new(), vec![why]),
            None => failed("OAG_ADD_NOT_A_GAME"),
        };
    }
    (rows, Vec::new())
}

/// Opens the folder picker and reads the folder chosen: the games in it that
/// are not on the list `known` already, or `None` when no folder was read.
fn add_games_folder(known: &[String]) -> Option<Vec<Candidate>> {
    if let Err(why) = shared::begin_pick_folder() {
        log::warn!("the folder picker did not open: {why}");
        return None;
    }
    loop {
        match documents::take_picked() {
            Ok(Some(chosen)) if chosen.is_empty() => return None,
            Ok(Some(_)) => break,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(why) => {
                log::warn!("the folder picker failed: {why}");
                return None;
            }
        }
    }
    let list = match shared::list() {
        Ok(list) => list,
        Err(why) => {
            log::warn!("the games read in place could not be listed: {why}");
            return None;
        }
    };
    shared_games::mount(&list, shared::open);
    let paths: Vec<PathBuf> = list
        .iter()
        .map(shared_games::path_of)
        .filter(|p| !known.contains(&p.to_string_lossy().into_owned()))
        .filter(|p| oag_disc::mount::is_file(p))
        .collect();
    Some(games_among(&paths))
}
