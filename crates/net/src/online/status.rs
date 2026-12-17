//! The status file a running lobby writes and `oag-server status` reads
//! (`docs/networking/self-hosting.md`, "Is it running?").
//!
//! **Public**: a web server may publish the file as it is, so it holds counts, titles and
//! times, and never a player's name, address, key or token.

use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

/// The version of the file's layout; a reader refuses another.
pub const FORMAT: u32 = 1;

/// How often a lobby rewrites the file when nothing changes. Chosen.
pub const EVERY: Duration = Duration::from_secs(5);

/// A file is stale when it is this many intervals old. Chosen: two missed writes are
/// forgiven, a third is not.
const STALE_AFTER: u32 = 3;

/// What the lobby is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Taking people and starting races.
    Running,
    /// Asked to stop: no new race starts.
    Closing,
    /// Stopped in order; this is the last write.
    Stopped,
}

/// One server race slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    /// From 0.
    pub slot: u8,
    /// Whether a race is in it, loading or running.
    pub racing: bool,
    /// The race's title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Seconds since the race was brought up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub for_seconds: Option<u64>,
}

/// The file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    /// [`FORMAT`].
    pub format: u32,
    /// What the lobby is doing.
    pub state: State,
    /// The lobby's build.
    pub version: String,
    /// When this was written (`oag_log::stamp`, UTC).
    pub written: String,
    /// The longest the lobby leaves the file alone while it runs, in seconds.
    pub every_seconds: f64,
    /// Seconds the lobby has been up.
    pub uptime_seconds: u64,
    /// People connected to the lobby.
    pub people: usize,
    /// Rooms open.
    pub rooms: usize,
    /// Races under way, on the server's slots and on players' machines.
    pub races: usize,
    /// Those of `races` a player's machine runs.
    pub player_hosted_races: usize,
    /// The server's race slots.
    pub slots: Vec<Slot>,
    /// When the certificate new connections are shown ends (`oag_log::stamp`), if it can
    /// be read.
    pub certificate_ends: Option<String>,
}

impl Status {
    /// Whether anything but the passing of time differs from `other`.
    #[must_use]
    pub fn changed_from(&self, other: &Self) -> bool {
        let slots = |s: &Self| -> Vec<(bool, Option<String>)> {
            s.slots
                .iter()
                .map(|slot| (slot.racing, slot.title.clone()))
                .collect()
        };
        (self.state, self.people, self.rooms, self.races)
            != (other.state, other.people, other.rooms, other.races)
            || self.player_hosted_races != other.player_hosted_races
            || self.certificate_ends != other.certificate_ends
            || slots(self) != slots(other)
    }

    /// Whether, at `now`, a lobby that writes this file has stopped doing so. A
    /// [`State::Stopped`] file is not stale: it says what happened.
    #[must_use]
    pub fn stale(&self, now: SystemTime) -> bool {
        if self.state == State::Stopped {
            return false;
        }
        let Some(written) = oag_log::stamp::parse(&self.written) else {
            return true;
        };
        let limit = Duration::try_from_secs_f64(self.every_seconds)
            .unwrap_or(EVERY)
            .saturating_mul(STALE_AFTER)
            .max(Duration::from_millis(500));
        now.duration_since(written).is_ok_and(|age| age > limit)
    }

    /// The file's text.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("plain data serialises");
        text.push('\n');
        text
    }

    /// Reads the file's text.
    ///
    /// # Errors
    ///
    /// Not a status file, or one of another [`FORMAT`].
    pub fn from_json(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Versioned {
            format: u32,
        }
        let Versioned { format } =
            serde_json::from_str(text).map_err(|e| format!("not a status file: {e}"))?;
        if format != FORMAT {
            return Err(format!(
                "a status file of format {format}, this build reads {FORMAT}"
            ));
        }
        serde_json::from_str(text).map_err(|e| format!("not a status file: {e}"))
    }
}

#[cfg(test)]
mod tests;
