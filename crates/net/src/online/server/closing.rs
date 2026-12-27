//! Stopping the service without cutting its races
//! (`docs/networking/online-lobby.md`, part 15). The caller keeps polling: [`Server::poll`]
//! serves a closing lobby like any other, and [`Server::racing_rooms`] says what is left.

use web_time::{Duration, Instant};

use super::Server;
use crate::link::Link;
use crate::wt::FLUSH_ON_CLOSE;

/// How long the last messages may wait in the send queues before the links are dropped. Chosen.
const QUEUE_TIMEOUT: Duration = Duration::from_secs(2);

impl Server {
    /// No race starts from here on, and everyone is told
    /// ([`super::super::rooms::closing`]). Races under way go on.
    pub fn begin_closing(&mut self) {
        self.rooms.begin_closing();
        self.flush();
    }

    /// Ends the service: every race still running is stopped, and what was said to the people
    /// last (a finished race's board) is delivered before their links close. A link writes on
    /// its own thread, which a process exit would stop mid-message.
    pub fn finish(mut self) {
        self.count_rooms();
        self.visits.stop();
        // The races first: their processes are killed and waited for here.
        self.races.clear();
        let queued = Instant::now();
        while queued.elapsed() < QUEUE_TIMEOUT
            && self
                .clients
                .values()
                .any(|c| c.link.closed().is_none() && c.link.unsent().is_some_and(|b| b > 0))
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let held = !self.clients.is_empty() || !self.joining.is_empty();
        self.clients.clear();
        self.joining.clear();
        if held {
            // Each dropped link finishes its stream and waits this long to be acknowledged.
            std::thread::sleep(FLUSH_ON_CLOSE);
        }
    }
}
