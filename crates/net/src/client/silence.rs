//! How long a running race has heard nothing from its server: a picture that stands still
//! says nothing until the link is declared gone, so the screen is told sooner
//! (`docs/networking/online-lobby.md`, "A short loss of the link"). A client with a seat token
//! also redials once it has lasted [`crate::redial::REDIAL_AFTER`].

use web_time::{Duration, Instant};

/// Silence a player is told of. Chosen, not measured: a server sends every tick, so this is
/// some 180 datagrams missed, past any hiccup the input buffer rides over.
pub const SILENT_AFTER: Duration = Duration::from_secs(3);

/// What the lobby's room snapshots say about the race a game is flying.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoomWord {
    seen_racing: bool,
    over_since: Option<Instant>,
}

impl RoomWord {
    /// One snapshot's word. Only a room seen racing this race can say it is over, since a
    /// snapshot from before the start says the same; a room racing again takes it back.
    pub fn hear(&mut self, racing: bool, now: Instant) {
        if racing {
            self.seen_racing = true;
            self.over_since = None;
        } else if self.seen_racing {
            self.over_since.get_or_insert(now);
        }
    }

    /// Whether the race has been over for [`SILENT_AFTER`], long enough for a host's own end
    /// to have arrived.
    #[must_use]
    pub fn over(&self, now: Instant) -> bool {
        self.over_since
            .is_some_and(|since| now.duration_since(since) >= SILENT_AFTER)
    }
}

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

    /// A room not yet seen racing says nothing about this race, and one racing again takes
    /// its word back.
    #[test]
    fn a_room_says_its_race_is_over_only_after_it_raced() {
        let start = Instant::now();
        let after = |seconds: u64| start + Duration::from_secs(seconds);
        let mut word = RoomWord::default();
        word.hear(false, after(0));
        assert!(!word.over(after(60)), "a snapshot from before the start");
        word.hear(true, after(60));
        assert!(!word.over(after(120)));
        word.hear(false, after(120));
        word.hear(false, after(122));
        assert!(!word.over(after(122)), "the host's own end may still come");
        assert!(word.over(after(123)));
        word.hear(true, after(124));
        assert!(!word.over(after(200)), "racing again");
    }

    /// The lobby's word that a race is over ends one whose link says nothing, never one that
    /// is still delivering.
    #[test]
    fn only_a_race_with_nothing_left_to_hear_is_given_up() {
        let (near, mut server) = Loopback::pair();
        let mut client = Client::connect_seat(Box::new(near), "ada", "", "");
        let start = Instant::now();
        server.send_control(&Control::Start { lead_ticks: 4 });
        client.poll_at(start);
        assert!(!client.give_up_if_deaf("over"), "delivering");
        assert_eq!(*client.phase(), Phase::Racing);
        client.poll_at(start + SILENT_AFTER);
        assert!(client.give_up_if_deaf("over"));
        assert_eq!(*client.phase(), Phase::Over("over".into()));
        assert!(!client.give_up_if_deaf("again"), "already over");
    }
}
