//! What this install holds of what a room picked. A lobby compares title, platform and build,
//! not the pressing or the add-on packs, so a person can share a room whose race their own
//! machine cannot load (`docs/networking/online-lobby.md`, "What a player lacks").
//!
//! The client answers it alone: it does not ready while it lacks something, and the lobby
//! starts no race with a member who is not ready.

use oag_net::wire::online::{Phase, Snapshot};
use oag_title::cross_play::Half;
use oag_ui::language::StringTable;

/// The circuits and ships of the title this machine is running.
#[derive(Debug, Clone, Default)]
pub struct Held {
    /// Every raceable circuit's entry name, Zone's own included.
    tracks: Vec<String>,
    /// The ship variants this install does not ship.
    absent_ships: Vec<String>,
    /// Every craft this install can fly, by the id a pick names it with, lower case; empty
    /// where nothing said, which lacks no craft but the absent variants.
    flies: std::collections::BTreeSet<String>,
    /// The title's half of its family, when this install holds the family's content.
    half: Option<Half>,
    /// The family the title belongs to, its content held or not; empty for none.
    kin: &'static str,
    /// The title's own name, empty where nothing said it.
    title: &'static str,
}

/// What this machine lacks of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lack {
    /// The room's circuit.
    Circuit,
    /// A ship variant somebody in the room picked. Flown without its handling file it would
    /// drift from everybody else's race.
    Ship,
    /// The add-on packs that bring the family the room races.
    Packs,
}

impl Lack {
    /// [`Self::line`], in English where there is no table.
    #[must_use]
    pub fn line_or_english(self, strings: Option<&StringTable>) -> String {
        strings.map_or_else(|| self.words().1.to_string(), |strings| self.line(strings))
    }

    /// The line's string id and English.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Circuit => ("OAG_ONLINE_NO_CIRCUIT", "YOU DON'T HAVE THIS CIRCUIT"),
            Self::Ship => ("OAG_ONLINE_NO_SHIP", "SOMEONE PICKED A SHIP YOU DON'T HAVE"),
            Self::Packs => ("OAG_LAN_PACKS_NEEDED", "HD AND FURY PACKS NEEDED"),
        }
    }

    /// The line the player reads.
    #[must_use]
    pub fn line(self, strings: &StringTable) -> String {
        let (id, english) = self.words();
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
    /// The `circuits` this install races, by entry name, and the ship variants it does not
    /// ship.
    pub fn new<'a>(circuits: impl IntoIterator<Item = &'a str>, absent_ships: Vec<String>) -> Self {
        Self {
            tracks: circuits.into_iter().map(entry).collect(),
            absent_ships,
            flies: std::collections::BTreeSet::new(),
            half: None,
            kin: "",
            title: "",
        }
    }

    /// Notes the craft this install can fly: the ids [`flyable`] lists.
    #[must_use]
    pub fn flying(mut self, craft: impl IntoIterator<Item = String>) -> Self {
        self.flies = craft
            .into_iter()
            .map(|id| id.to_ascii_lowercase())
            .collect();
        self
    }

    /// The craft [`Self::flying`] noted, lower case and in order.
    pub fn craft_ids(&self) -> impl Iterator<Item = &str> {
        self.flies.iter().map(String::as_str)
    }

    /// Notes the family this install can race in.
    #[must_use]
    pub fn in_family(mut self, half: Option<Half>) -> Self {
        self.half = half;
        self
    }

    /// Notes the family the title belongs to, whatever this install holds of it.
    #[must_use]
    pub fn of_title(mut self, title: &oag_title::Title) -> Self {
        self.kin = title.cross_play.map_or("", |play| play.family);
        self.title = title.name;
        self
    }

    /// Whether only its packs keep this install out of the rooms of `family`.
    #[must_use]
    pub fn lacks_packs(&self, family: &str) -> bool {
        self.half.is_none() && !family.is_empty() && self.kin == family
    }

    /// The family this install can race in, if any.
    #[must_use]
    pub fn half(&self) -> Option<Half> {
        self.half
    }

    /// That family's name, empty for none.
    #[must_use]
    pub fn family(&self) -> &'static str {
        self.half.map_or("", |half| half.play().family)
    }

    /// Where this install keeps the circuit its `family` calls `shared`; `None` for another
    /// family's, or a name the family does not share.
    #[must_use]
    pub fn shared_entry(&self, family: &str, shared: &str) -> Option<String> {
        self.half
            .filter(|half| half.play().family == family)?
            .play()
            .entry(shared)
    }

    /// [`Self::lacks_race`] for another title's race: the circuit by its `family`'s name, and
    /// a ship outside the family is one this machine does not have.
    #[must_use]
    pub fn lacks_family_race<'a>(
        &self,
        (family, shared): (&str, &str),
        ships: impl IntoIterator<Item = &'a str> + Clone,
    ) -> Option<Lack> {
        let Some(entry) = self.shared_entry(family, shared) else {
            return Some(Lack::Circuit);
        };
        let flies = |ship: &str| ship.is_empty() || self.half.is_some_and(|half| half.flies(ship));
        self.lacks_race(&entry, ships.clone())
            .or_else(|| (!ships.into_iter().all(flies)).then_some(Lack::Ship))
    }

    /// What this machine lacks of a race on `circuit` with `ships` in it.
    #[must_use]
    pub fn lacks_race<'a>(
        &self,
        circuit: &str,
        ships: impl IntoIterator<Item = &'a str>,
    ) -> Option<Lack> {
        if self.lacks_circuit(circuit) {
            return Some(Lack::Circuit);
        }
        ships
            .into_iter()
            .any(|ship| self.lacks_ship(ship))
            .then_some(Lack::Ship)
    }

    /// Whether this install lacks the ship `team`: a variant it does not ship, or a team its
    /// roster does not have at all, as an add-on pack's is without the pack. An empty name is
    /// the host's choice, which lacks nothing.
    #[must_use]
    pub fn lacks_ship(&self, team: &str) -> bool {
        let absent = self
            .absent_ships
            .iter()
            .any(|absent| absent.eq_ignore_ascii_case(team));
        let unknown = !team.is_empty()
            && !self.flies.is_empty()
            && !self.flies.contains(&team.to_ascii_lowercase());
        absent || unknown
    }

    /// Whether this install lacks the circuit `track` names. An empty name is the title's
    /// default circuit, which every install has.
    #[must_use]
    pub fn lacks_circuit(&self, track: &str) -> bool {
        !track.is_empty() && !self.tracks.contains(&entry(track))
    }

    /// Whether `title` is another than the one this install runs.
    #[must_use]
    pub fn is_foreign(&self, title: &str) -> bool {
        !self.title.is_empty() && title != self.title
    }

    /// The circuit `track` of a room of `title`, as this install names it: its own for a room
    /// of another title of the family, so a screen can name it.
    #[must_use]
    pub fn own_track(&self, title: &str, (family, circuit): (&str, &str), track: &str) -> String {
        self.shared_entry(family, circuit)
            .filter(|_| self.is_foreign(title))
            .unwrap_or_else(|| track.to_string())
    }

    /// What this machine lacks of a room of `title`, whose circuit is `track` there and
    /// `circuit` to its `family`, with `ships` in it.
    #[must_use]
    pub fn lacks_room<'a>(
        &self,
        title: &str,
        (family, circuit): (&str, &str),
        track: &str,
        ships: impl IntoIterator<Item = &'a str> + Clone,
    ) -> Option<Lack> {
        if !self.is_foreign(title) {
            return self.lacks_race(track, ships);
        }
        if self.lacks_packs(family) {
            return Some(Lack::Packs);
        }
        self.lacks_family_race((family, circuit), ships)
    }

    /// What this machine lacks of `room`, `None` when it can load its race. `own` is the
    /// pick this person has yet to send, which the room does not show.
    #[must_use]
    pub fn lacks(&self, room: &Snapshot, own: &str) -> Option<Lack> {
        self.lacks_room(
            &room.settings.title,
            (&room.family, &room.circuit),
            &room.settings.track,
            std::iter::once(own).chain(room.members.iter().map(|m| m.team.as_str())),
        )
    }
}

/// Every craft an install with the `teams` can fly, by the id a pick names it with: each team,
/// and each craft its variant table makes of it under any of `races`, less the `absent`
/// variants it does not ship.
#[must_use]
pub fn flyable<'a>(
    teams: impl IntoIterator<Item = &'a str>,
    races: &[&oag_title::RaceDefaults],
    absent: &[String],
) -> Vec<String> {
    let mut craft = std::collections::BTreeSet::new();
    for team in teams {
        craft.insert(team.to_string());
        // A team offered under a craft slot (2048's `feisar2048\\3`) is asked by its bare name.
        let bare = team.split('\\').next().unwrap_or(team);
        for race in races {
            if let Some(table) = race.team_variants_for(bare) {
                craft.extend(
                    table
                        .variants
                        .iter()
                        .map(|variant| table.join.combine(bare, variant.suffix)),
                );
            }
        }
    }
    craft.retain(|id| !absent.iter().any(|a| a.eq_ignore_ascii_case(id)));
    craft.into_iter().collect()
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
