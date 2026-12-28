//! Boot notices: messages a player is shown once the game is chosen and before the boot
//! movies, each with a title, a text and the details it is about (`docs/architecture/menus.md`,
//! "Boot notices").
//!
//! A notice is data. The next boot-time message is another [`Queue::push`] in
//! [`Queue::for_boot`], not another screen: [`crate::app::session::boot_notice`] shows
//! whatever is at the head of the queue, with the answers OK and OK, DON'T SHOW AGAIN.
//!
//! "Don't show again" is remembered per message and per detail ([`key`]): the same message
//! about a pack the player has not answered for is shown again, and so is a different message.

use std::collections::VecDeque;

use oag_raceplay::settings::notices::Notices;
use oag_ui::language::StringTable;

/// The ids of the words, in `assets/ui/strings/english.toml`.
pub mod words {
    pub const TITLE: &str = "OAG_NOTICE_TITLE";
    pub const PURE_DLC_ENCRYPTED: &str = "OAG_NOTICE_PURE_DLC_ENCRYPTED";
    pub const OK: &str = "OAG_NOTICE_OK";
    pub const OK_DONT_SHOW_AGAIN: &str = "OAG_NOTICE_OK_DONT_SHOW_AGAIN";
}

/// The id a notice about an encrypted Pure DLC pack goes by.
pub const PURE_DLC_ENCRYPTED: &str = "pure-dlc-encrypted";

/// One message: what it says and which things (zip file names) it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Names the message, for what "don't show again" remembers.
    pub id: &'static str,
    /// The heading, already in the player's language.
    pub title: String,
    /// The text, already in the player's language.
    pub message: String,
    /// What it is about, one line each, shown under the message.
    pub details: Vec<String>,
}

/// What "don't show again" stores for `id` about `detail`.
#[must_use]
pub fn key(id: &str, detail: &str) -> String {
    format!("{id}:{detail}")
}

/// The notices still to show, in order.
#[derive(Debug, Clone, Default)]
pub struct Queue {
    pending: VecDeque<Notice>,
}

impl Queue {
    /// The queue for a start of `title`: the encrypted packs in `encrypted_dlc` the player has
    /// not dismissed, on a title a Pure pack matters to. Empty when there is nothing to say.
    #[must_use]
    pub fn for_boot(
        title: &oag_title::Title,
        encrypted_dlc: &[String],
        dismissed: &Notices,
        strings: &StringTable,
    ) -> Self {
        let mut queue = Self::default();
        if title.mounts_pure_dlc {
            queue.push(
                PURE_DLC_ENCRYPTED,
                words::PURE_DLC_ENCRYPTED,
                encrypted_dlc,
                dismissed,
                strings,
            );
        }
        queue
    }

    /// Queues the message `message_id` about `details`, less what was dismissed. Queues
    /// nothing when no detail is left.
    pub fn push(
        &mut self,
        id: &'static str,
        message_id: &str,
        details: &[String],
        dismissed: &Notices,
        strings: &StringTable,
    ) {
        let mut left: Vec<String> = Vec::new();
        for detail in details {
            if !dismissed.dismissed.contains(&key(id, detail)) && !left.contains(detail) {
                left.push(detail.clone());
            }
        }
        if left.is_empty() {
            return;
        }
        self.pending.push_back(Notice {
            id,
            title: strings.get(words::TITLE).unwrap_or_default().to_string(),
            message: strings.get(message_id).unwrap_or_default().to_string(),
            details: left,
        });
    }

    /// The notice on screen.
    #[must_use]
    pub fn head(&self) -> Option<&Notice> {
        self.pending.front()
    }

    /// Whether nothing is left to show.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Takes the head off the queue. With `remember` its details are added to `dismissed`;
    /// returns whether `dismissed` changed, which is whether the settings need writing.
    pub fn answer(&mut self, remember: bool, dismissed: &mut Notices) -> bool {
        let Some(notice) = self.pending.pop_front() else {
            return false;
        };
        if !remember {
            return false;
        }
        let before = dismissed.dismissed.len();
        for detail in &notice.details {
            dismissed.dismissed.insert(key(notice.id, detail));
        }
        dismissed.dismissed.len() != before
    }
}

#[cfg(test)]
mod tests;
