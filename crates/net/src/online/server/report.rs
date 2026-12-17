//! What the lobby says of itself in its status file ([`super::super::status`]).

use std::time::{Duration, SystemTime};

use super::Server;
use crate::online::status::{FORMAT, Slot, State, Status};

impl Server {
    /// The lobby as it stands, to be written every `every` at the longest.
    #[must_use]
    pub fn status(&self, every: Duration) -> Status {
        let slots: Vec<Slot> = self
            .races
            .iter()
            .zip(0u8..)
            .map(|(race, slot)| Slot {
                slot,
                racing: race.is_some(),
                title: race.as_ref().map(|r| r.title.clone()),
                for_seconds: race.as_ref().map(|r| r.since.elapsed().as_secs()),
            })
            .collect();
        Status {
            format: FORMAT,
            state: if self.rooms.closing() {
                State::Closing
            } else {
                State::Running
            },
            version: crate::BUILD_VERSION.to_string(),
            written: oag_log::stamp::format(SystemTime::now()),
            every_seconds: every.as_secs_f64(),
            uptime_seconds: self.started.elapsed().as_secs(),
            people: self.clients.len(),
            rooms: self.rooms.count(),
            races: slots.iter().filter(|s| s.racing).count() + self.hosted.len(),
            player_hosted_races: self.hosted.len(),
            slots,
            certificate_ends: self.listener.certificate_ends().map(oag_log::stamp::format),
        }
    }
}
