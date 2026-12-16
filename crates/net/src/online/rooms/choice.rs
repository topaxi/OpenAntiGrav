//! Which of its creator's race mods a server room races
//! (`docs/architecture/adr/0120-a-server-room-races-the-mods-its-creator-has-on.md`): each one the
//! server holds file for file. The list comes from a client and is not trusted: nothing of it
//! reaches the room but the hash that found the server's own entry.

use std::collections::BTreeSet;

use oag_replay::RaceMod;

use super::{ClientId, Fail, Rooms, refuse};
use crate::race_mods::overall_hash;
use crate::wire::online::{Message, Refusal};

/// What became of a creator's mods.
#[derive(Debug, Default)]
pub(super) struct Choice {
    /// What the room races: the server's own entries.
    pub mods: Vec<RaceMod>,
    /// Theirs the server holds nothing of.
    absent: Vec<RaceMod>,
    /// The server's entry of each it holds another version of.
    differing: Vec<RaceMod>,
    /// Theirs that run code.
    left_out: Vec<RaceMod>,
}

impl Choice {
    /// Whether no room may be made.
    pub fn refused(&self) -> bool {
        !self.absent.is_empty() || !self.differing.is_empty()
    }
}

impl Rooms {
    /// Sorts the race mods `id` has on for `title` against the server's.
    pub(super) fn choose(&self, id: ClientId, title: &str) -> Result<Choice, Fail> {
        let (Some(theirs), Some(server)) =
            (self.edition_of(id, title), self.reference(title, None))
        else {
            return Ok(Choice::default());
        };
        let mut ids = BTreeSet::new();
        let mut hashes = BTreeSet::new();
        let repeated = !theirs
            .mods
            .iter()
            .all(|m| ids.insert(m.id.as_str()) && hashes.insert(m.whole));
        // A list the wire cut short does not hash to what its sender said.
        let cut = !theirs.mods.is_empty() && overall_hash(&theirs.mods) != theirs.content;
        if repeated || cut {
            return Err(refuse(
                Refusal::BadSettings,
                "your list of race mods is not one this lobby can read",
            ));
        }
        let mut choice = Choice::default();
        for m in &theirs.mods {
            if theirs.runs_code.contains(&m.whole) || server.runs_code.contains(&m.whole) {
                choice.left_out.push(m.clone());
            } else if let Some(own) = server.mods.iter().find(|own| own.whole == m.whole) {
                choice.mods.push(own.clone());
            } else if let Some(own) = server.mods.iter().find(|own| own.id == m.id) {
                choice.differing.push(own.clone());
            } else {
                choice.absent.push(m.clone());
            }
        }
        Ok(choice)
    }

    /// Tells `id` what of its mods is not raced; nothing when all of them are.
    pub(super) fn say_choice(&mut self, id: ClientId, choice: Choice) {
        if choice.absent.is_empty() && choice.differing.is_empty() && choice.left_out.is_empty() {
            return;
        }
        self.say(
            id,
            Message::RoomMods {
                absent: choice.absent,
                differing: choice.differing,
                left_out: choice.left_out,
            },
        );
    }
}
