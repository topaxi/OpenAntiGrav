//! What this install holds of what a room picked. A lobby compares title, platform and build,
//! not the pressing or the add-on packs, so a person can share a room whose race their own
//! machine cannot load (`docs/networking/online-lobby.md`, "What a player lacks").
//!
//! The client answers it alone: it does not ready while it lacks something, and the lobby
//! starts no race with a member who is not ready.

use oag_net::wire::online::{Phase, Snapshot};
use oag_ui::language::StringTable;

/// The circuits and ships of the title this machine is running.
#[derive(Debug, Clone, Default)]
pub struct Held {
    /// Every raceable circuit's entry name, Zone's own included.
    tracks: Vec<String>,
}

/// What this machine lacks of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lack {
    /// The room's circuit.
    Circuit,
}

impl Lack {
    /// The line the player reads.
    #[must_use]
    pub fn line(self, strings: &StringTable) -> String {
        let (id, english) = match self {
            Self::Circuit => ("OAG_ONLINE_NO_CIRCUIT", "YOU DON'T HAVE THIS CIRCUIT"),
        };
        strings.get_or_fallback(id, english).to_string()
    }
}

/// An archive entry name with case and separators aside.
fn entry(name: &str) -> String {
    name.trim_start_matches('/')
        .replace('\\', "/")
        .to_ascii_lowercase()
}

impl Held {
    /// The `circuits` this install races, by entry name.
    pub fn new<'a>(circuits: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            tracks: circuits.into_iter().map(entry).collect(),
        }
    }

    /// Whether this install lacks the circuit `track` names. An empty name is the title's
    /// default circuit, which every install has.
    #[must_use]
    pub fn lacks_circuit(&self, track: &str) -> bool {
        !track.is_empty() && !self.tracks.contains(&entry(track))
    }

    /// What this machine lacks of `room`, `None` when it can load its race.
    #[must_use]
    pub fn lacks(&self, room: &Snapshot) -> Option<Lack> {
        self.lacks_circuit(&room.settings.track)
            .then_some(Lack::Circuit)
    }
}

/// The `ready` to send for what this machine `lacks` and where the room stands, if any:
/// `Some(true)` the pick, `Some(false)` taking it back. `mine` is what the room says of this
/// person. A room whose race is running takes neither.
#[must_use]
pub fn pick_to_send(mine: bool, lacks: Option<Lack>, phase: Phase) -> Option<bool> {
    match (lacks, mine) {
        (None, false) if phase == Phase::Open => Some(true),
        // Readied by a rematch, or before the owner changed the room.
        (Some(_), true) if phase != Phase::Racing => Some(false),
        _ => None,
    }
}
