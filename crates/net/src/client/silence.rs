//! How long a running race has heard nothing from its server: a picture that stands still
//! says nothing until the link is declared gone, so the screen is told sooner
//! (`docs/networking/online-lobby.md`, "A short loss of the link"). A client with a seat token
//! also redials once it has lasted [`crate::redial::REDIAL_AFTER`].

use web_time::{Duration, Instant};

/// Silence a player is told of. Chosen, not measured: a server sends every tick, so this is
/// some 180 datagrams missed, past any hiccup the input buffer rides over.
pub const SILENT_AFTER: Duration = Duration::from_secs(3);

/// The clock of the last message.
#[derive(Debug, Default)]
pub(super) struct Silence {
    heard: Option<Instant>,
    /// How long nothing had arrived at the last read.
    quiet: Duration,
}

impl Silence {
    /// One read of the link: whether the race runs, and whether anything arrived. A caller
    /// that stopped reading for a while drains what queued up first, so its own pause is not
    /// counted against the server.
    pub(super) fn read(&mut self, racing: bool, heard: bool, now: Instant) {
        if !racing {
            *self = Self::default();
            return;
        }
        if heard || self.heard.is_none() {
            self.heard = Some(now);
        }
        self.quiet = self
            .heard
            .map_or(Duration::ZERO, |at| now.duration_since(at));
    }

    pub(super) fn quiet(&self) -> Duration {
        self.quiet
    }

    pub(super) fn silent(&self) -> bool {
        self.quiet >= SILENT_AFTER
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Client, Phase};
    use super::*;
    use crate::link::{Link, Loopback};
    use crate::wire::Control;

    #[test]
    fn a_race_that_hears_nothing_is_silent_until_something_arrives() {
        let (near, mut server) = Loopback::pair();
        let mut client = Client::connect_seat(Box::new(near), "ada", "", "");
        let start = Instant::now();
        let after = |millis: u64| start + Duration::from_millis(millis);
        client.poll_at(after(0));
        client.poll_at(after(60_000));
        assert!(!client.silent(), "a race that has not started");
        server.send_control(&Control::Start { lead_ticks: 4 });
        client.poll_at(after(60_000));
        assert_eq!(*client.phase(), Phase::Racing);
        client.poll_at(after(62_900));
        assert!(!client.silent(), "a hiccup");
        client.poll_at(after(63_000));
        assert!(client.silent());
        server.send_control(&Control::Ticks(Default::default()));
        client.poll_at(after(64_000));
        assert!(!client.silent(), "heard again");
    }
}
