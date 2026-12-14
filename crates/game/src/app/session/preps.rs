//! The session's reads that were once made on the frame: each is started on a worker, taken on
//! a later frame ([`oag_thread::prepared::Prepared`]) and polled here once a frame
//! (`docs/architecture/frame-thread-reads.md`).

use std::time::Duration;

use oag_thread::prepared::Prepared;
use oag_ui::menu;

use super::Session;

/// The longest a press waits for a short read, half a 60 Hz frame: past it the result lands on a
/// later frame. Chosen.
pub(crate) const PRESS_WAIT: Duration = Duration::from_millis(8);

/// What is being read for the screen on top.
#[derive(Default)]
pub(crate) struct Preps {
    listing: Option<Prepared<Vec<crate::replays::Entry>>>,
    /// The REPLAY row to stand on once the listing lands.
    select: Option<String>,
    watch: Option<PendingWatch>,
}

/// A listed recording being read for the WATCH row.
struct PendingWatch {
    entry: crate::replays::Entry,
    read: Prepared<Result<oag_replay::Replay, String>>,
}

impl Session {
    /// Takes in the reads that have landed; called once a frame.
    pub(crate) fn poll_preps(&mut self) {
        self.poll_replay_listing();
        self.poll_watch();
    }

    /// Reads `entry` for the WATCH row on a worker, and watches it once read.
    pub(crate) fn read_then_watch(&mut self, entry: crate::replays::Entry) {
        let path = entry.path.clone();
        let read = Prepared::spawn("replay-read", move || crate::replays::read_in(&path));
        let landed = read.wait_within(PRESS_WAIT);
        self.preps.watch = Some(PendingWatch { entry, read });
        if landed {
            self.poll_watch();
        }
    }

    /// Watches the recording once its read has landed, unless the player has left the menus.
    fn poll_watch(&mut self) {
        if !self.preps.watch.as_ref().is_some_and(|w| w.read.is_ready()) {
            return;
        }
        let Some(PendingWatch { entry, mut read }) = self.preps.watch.take() else {
            return;
        };
        if self.stack.menus().is_none() {
            return;
        }
        let read = read
            .take()
            .unwrap_or_else(|| Err("the file could not be read".to_string()));
        self.watch_read_replay(&entry, read);
    }

    /// Lists the replay folders again on a worker, keeping the row `select` names, and takes the
    /// list at once if it lands within [`PRESS_WAIT`].
    pub(crate) fn refresh_replay_listing(&mut self, select: Option<&str>) {
        let listing = Prepared::spawn("replay-list", || {
            crate::replays::finish_background_keeps();
            crate::replays::list()
        });
        let landed = listing.wait_within(PRESS_WAIT);
        self.preps.listing = Some(listing);
        self.preps.select = select.map(str::to_string);
        if landed {
            self.poll_replay_listing();
        }
    }

    /// Supplies the REPLAY row once the listing has landed.
    fn poll_replay_listing(&mut self) {
        if !self.preps.listing.as_ref().is_some_and(Prepared::is_ready) {
            return;
        }
        let Some(list) = self.preps.listing.take().and_then(|mut read| read.take()) else {
            return;
        };
        self.replay_list = list;
        let select = self.preps.select.take();
        let Some(shell) = self.shell.clone() else {
            return;
        };
        let choices = self.replay_choices(&shell);
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.supply(menu::ValueSource::Replays, &choices);
            if let Some(key) = select {
                stage
                    .menu
                    .seed(crate::replays::page::SELECTED, &menu::Value::Text(key));
            }
        }
    }
}
