//! The add flow's part for games read where they are: the choice between copying
//! and not, a folder of games, and a row whose file is gone
//! (`docs/tools/android.md`, "Playing a game where it is").

use std::path::PathBuf;

use super::{Action, Step};
use crate::launcher::{Candidate, Launcher};

/// Whether a picked document can be read where it is: a disc image or a game
/// package. A `.zip` may be DLC or a mod, which are copied.
pub(super) fn in_place_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [".iso", ".chd", ".vpk", ".pkg", ".vpk.zip"]
        .iter()
        .any(|end| name.ends_with(end))
}

impl Launcher {
    /// Whether the ADD button opens a choice between files and a folder rather
    /// than the file window.
    pub(super) fn offers_games_folder(&self) -> bool {
        self.add.shared
    }

    /// The files the player chose to use without copying, once.
    pub fn take_in_place_request(&mut self) -> Option<Vec<PathBuf>> {
        self.add.want_in_place.take()
    }

    /// Whether the player pressed ADD GAMES FOLDER, once.
    pub fn take_games_folder_request(&mut self) -> bool {
        let wanted = std::mem::take(&mut self.add.want_games_folder);
        if wanted {
            self.add.step = Step::Picking;
        }
        wanted
    }

    /// The key of the gone game the player asked to take off the list, once.
    pub fn take_forget_request(&mut self) -> Option<String> {
        self.add.want_forget.take()
    }

    /// Opens the screen of a gone game the player picked, when they did.
    pub fn open_gone(&mut self) {
        if let Some(key) = self.chooser.take_gone_request() {
            self.add.focus = 0;
            self.add.step = Step::Gone { key };
        }
    }

    /// What using files where they are found: `rows` are the ones that open,
    /// `why` what to say when none does. The game to start when it plays.
    pub fn finish_in_place(&mut self, rows: Vec<Candidate>, why: Vec<String>) {
        if rows.is_empty() {
            self.report_wrong(why);
            return;
        }
        let game = rows[0].title().to_string();
        // With a copy of the player's own already listed, that one is the game.
        let (fresh, own) = self.without_own_copies(rows);
        let play = fresh
            .iter()
            .find(|r| r.is_playable())
            .map(|r| r.source.clone())
            .or(own);
        self.take_rows(fresh);
        let line = self.words().say("OAG_ADD_DONE").replace("{game}", &game);
        self.report(vec![line], play);
    }

    /// The new games of a folder the player added are listed; whatever in it is
    /// no game we know is not mentioned, but a folder with nothing new says so.
    pub fn finish_games_folder(&mut self, rows: Vec<Candidate>) {
        let (mut fresh, _) = self.without_own_copies(rows);
        fresh.retain(|row| !self.rows().iter().any(|listed| listed.source == row.source));
        if fresh.is_empty() {
            let line = self.words().say("OAG_SHARED_NO_NEW");
            self.report(vec![line], None);
            return;
        }
        self.add.step = Step::Idle;
        self.take_rows(fresh);
    }

    /// The folder picker was left without a folder.
    pub fn cancel_games_folder(&mut self) {
        self.add.step = Step::Idle;
    }

    /// The rows read in place that add a game, and the source of the listed own
    /// copy that stands for one left out.
    fn without_own_copies(&self, rows: Vec<Candidate>) -> (Vec<Candidate>, Option<String>) {
        let mut own = None;
        let fresh = rows
            .into_iter()
            .filter(|row| {
                let copy = self.rows().iter().find(|listed| {
                    crate::shared_games::origin_of(listed.source.as_ref()).is_none()
                        && listed.playable().is_some()
                        && listed.playable().map(|t| t.name) == row.playable().map(|t| t.name)
                        && listed.platform == row.platform
                        && listed.serial == row.serial
                });
                if let Some(copy) = copy {
                    own = Some(copy.source.clone());
                }
                copy.is_none()
            })
            .collect();
        (fresh, own)
    }

    /// Takes the row of a gone game off the list. With no row left the first
    /// screen is shown, which has both ways to add a game.
    pub fn forget_row(&mut self, key: &str) {
        self.chooser.remove_row(key);
        if self.chooser.rows().is_empty() {
            self.add.first = true;
            self.add.phone = oag_mobile::MOBILE;
            self.add.folders.games = oag_source::source::games_folder();
        }
    }

    /// What a button of this flow asks for, `true` when `action` is one.
    pub(super) fn press_shared(&mut self, action: Action) -> bool {
        match (action, &self.add.step) {
            (Action::InPlace, Step::Ask { files, .. }) => {
                self.add.want_in_place = Some(files.clone());
                self.add.step = Step::Checking;
            }
            (Action::GamesFolder, _) => {
                self.add.want_games_folder = true;
                self.add.step = Step::Idle;
            }
            (Action::Forget, Step::Gone { key }) => {
                self.add.want_forget = Some(key.clone());
                self.add.step = Step::Idle;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
