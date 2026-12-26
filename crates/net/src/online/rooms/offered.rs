//! What a client's strings are held against: a server room's circuit, class and teams are the
//! ones its image offers ([`Offered`]); a title the lobby has no list for, and every
//! player-hosted room (whose content is the host's, packs included), is held to the shape of a
//! name alone. Also what a player host's own text is cut to before the room is shown it.

use super::{ClientId, Fail, Refusal, Rooms, refuse};
use crate::online::notes;
use crate::sentences;
use crate::wire::board::Board;
use crate::wire::online::{Edition, Message, RoomInfo, RoomSettings};
use crate::wire::{CRAFT_MAX, FLIES_MAX};

/// The longest circuit entry name taken. Chosen: the longest a title ships is under half.
const TRACK_MAX: usize = 96;
/// The longest team, class or rule set name taken. Chosen.
const ID_MAX: usize = 32;
/// The longest title, platform or build a hello may name. Chosen.
const LABEL_MAX: usize = 64;
/// The most editions one hello may name: two pressings of every title. Chosen.
const EDITIONS_MAX: usize = 16;
/// The longest text of a mod a hello may carry, what the wire cuts to on the way out.
const MOD_TEXT_MAX: usize = 128;
/// The longest reason a player host may give for its race ending. Chosen.
const HOST_NOTE_MAX: usize = 120;
/// The most rows a host's board may carry.
const HOST_ROWS_MAX: usize = oag_gameplay::MAX_PLAYERS;
/// The most bytes a room list may encode to: under the 256 KiB a link takes in one message,
/// past which every asker's link would close. Chosen.
const LIST_BYTES: usize = 192 << 10;

/// Drops the newest rooms of a list too long for one message.
pub(super) fn fit_list(rooms: &mut Vec<RoomInfo>) {
    let mut bytes = 0;
    let fit = rooms
        .iter()
        .take_while(|room| {
            bytes += Message::Rooms(vec![(*room).clone()]).encode().len();
            bytes <= LIST_BYTES
        })
        .count();
    rooms.truncate(fit);
}

/// What one title of the server's images offers a room.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Offered {
    /// `Title::name`.
    pub title: String,
    /// The circuits' entry names, Zone's own included.
    pub tracks: Vec<String>,
    /// The speed classes.
    pub classes: Vec<String>,
    /// The teams a person can pick.
    pub teams: Vec<String>,
    /// The ship variants its image does not ship: refused of a server race it runs, a family
    /// ship or not.
    pub absent: Vec<String>,
    /// The modes a room may ask for, by `oag_race::Mode::name`.
    pub modes: Vec<String>,
    /// The circuits the title's race box refuses in some speed classes, a room's too.
    pub class_rules: &'static [oag_title::race::ClassRule],
}

/// An archive entry name with case and separators aside.
fn entry(name: &str) -> String {
    name.trim_start_matches('/')
        .replace('\\', "/")
        .to_ascii_lowercase()
}

/// Printable ASCII, no longer than `max`.
fn plain(text: &str, max: usize) -> bool {
    text.len() <= max && text.bytes().all(|b| (b' '..=b'~').contains(&b))
}

/// A character that draws nothing, moves the line or reorders it.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}'
                | '\u{feff}'
        )
}

/// Whether a hello's editions are of a size a lobby keeps, with nothing hidden in the text
/// other players are shown.
pub(super) fn sound_editions(editions: &[Edition]) -> bool {
    let craft =
        |e: &Edition| e.flies.len() <= FLIES_MAX && e.flies.iter().all(|id| plain(id, CRAFT_MAX));
    let shown = |text: &str| text.len() <= MOD_TEXT_MAX && !text.chars().any(hidden);
    editions.len() <= EDITIONS_MAX
        && editions.iter().all(|e| {
            craft(e)
                && plain(&e.title, LABEL_MAX)
                && plain(&e.platform, LABEL_MAX)
                && plain(&e.build, LABEL_MAX)
                && e.installed.iter().all(|m| shown(&m.id))
                && e.mods.iter().all(|m| {
                    [&m.id, &m.name, &m.version, &m.repository]
                        .into_iter()
                        .chain(&m.authors)
                        .all(|text| shown(text))
                })
        })
}

/// A player host's reason, cut to what a room line holds. One that names a path is the host's
/// load failing: the guests are told that the race ended, not where the host keeps its files.
#[must_use]
pub fn host_note(reason: &str) -> String {
    if reason.contains(['/', '\\']) {
        return notes::HOST_RACE_ENDED.to_string();
    }
    reason
        .chars()
        .filter(|c| !hidden(*c))
        .take(HOST_NOTE_MAX)
        .collect()
}

/// A player host's board, cut to a grid's rows and names a lobby would have given.
#[must_use]
pub fn host_board(mut board: Board) -> Board {
    board.rows.truncate(HOST_ROWS_MAX);
    for row in &mut board.rows {
        if !row.name.is_empty() {
            row.name = super::names::accept(&row.name).unwrap_or("?").to_string();
        }
    }
    board
}

impl Rooms {
    fn offered(&self, title: &str, hosted: bool) -> Option<&Offered> {
        (!hosted)
            .then(|| self.config.offered.iter().find(|o| o.title == title))
            .flatten()
    }

    /// The circuit and class of a room's settings.
    pub(super) fn vet_circuit(&self, settings: &RoomSettings, hosted: bool) -> Result<(), Fail> {
        let offered = self.offered(&settings.title, hosted);
        let track = &settings.track;
        let class = &settings.class;
        let known_track = offered
            .is_none_or(|o| track.is_empty() || o.tracks.iter().any(|t| entry(t) == entry(track)));
        if !plain(track, TRACK_MAX) || !known_track {
            return Err(refuse(Refusal::BadSettings, sentences::UNKNOWN_CIRCUIT));
        }
        let known_class =
            offered.is_none_or(|o| o.classes.iter().any(|c| c.eq_ignore_ascii_case(class)));
        if !plain(class, ID_MAX) || !known_class {
            return Err(refuse(Refusal::BadSettings, sentences::UNKNOWN_CLASS));
        }
        if offered.is_some_and(|o| !o.modes.contains(&settings.mode)) {
            return Err(refuse(Refusal::BadSettings, sentences::UNKNOWN_MODE));
        }
        let refused = |o: &Offered| {
            oag_title::race::class_refusal(o.class_rules, track, &settings.mode, class).is_some()
        };
        if offered.is_some_and(refused) {
            return Err(refuse(
                Refusal::BadSettings,
                "that circuit is not raced in that speed class",
            ));
        }
        Ok(())
    }

    /// A Tournament's later circuits, and whether this title runs one at all; emptied for every
    /// other mode.
    pub(super) fn vet_legs(
        &self,
        id: ClientId,
        settings: &mut RoomSettings,
        hosted: bool,
    ) -> Result<(), Fail> {
        if crate::series::mode(&settings.mode) != Some(oag_race::Mode::Tournament) {
            settings.legs.clear();
            return Ok(());
        }
        // A title with no Tournament of its own runs one as a family race whose rules have it.
        let family = !self.runs_tournament(&settings.title)
            && self
                .family_race(settings, id, hosted.then_some(id), &[])
                .is_some_and(|(half, _)| half.play().rules.is_some_and(|r| r.network_tournament));
        if !self.runs_tournament(&settings.title) && !family {
            return Err(refuse(Refusal::BadSettings, sentences::UNKNOWN_MODE));
        }
        if settings.legs.len() + 1 < crate::series::MIN_LEGS
            || settings.legs.len() >= crate::series::MAX_LEGS
        {
            return Err(refuse(Refusal::BadSettings, sentences::TOURNAMENT_CIRCUITS));
        }
        let mut leg = settings.clone();
        for track in &settings.legs {
            leg.track.clone_from(track);
            if track.is_empty() {
                return Err(refuse(Refusal::BadSettings, sentences::UNKNOWN_CIRCUIT));
            }
            self.vet_circuit(&leg, hosted)?;
        }
        Ok(())
    }

    /// Whether the server image that would run `id`'s room lacks `team`.
    fn image_lacks(&self, id: ClientId, title: &str, team: &str) -> bool {
        let room = self.room_of(id).and_then(|room| self.room_index(room));
        let hosted = room.is_some_and(|index| self.rooms[index].hosted);
        let image = room.map_or_else(|| title.to_string(), |i| self.racing(&self.rooms[i]).0);
        self.offered(&image, hosted)
            .is_some_and(|o| o.absent.iter().any(|t| t.eq_ignore_ascii_case(team)))
    }

    /// The team `id` names for the room it is in.
    pub(super) fn vet_team(&self, id: ClientId, title: &str, team: &str) -> Result<(), Fail> {
        let hosted = self
            .room_of(id)
            .and_then(|room| self.room_index(room))
            .is_some_and(|index| self.rooms[index].hosted);
        if self.family_refuses(id, team) {
            return Err(refuse(Refusal::FamilyOnly, super::family::FAMILY_ONLY));
        }
        // A ship the family has need not be in this title's own list: the other title's
        // member picks it, and a server may hold neither's.
        let known = team.is_empty()
            || !self.image_lacks(id, title, team)
                && (self.family_flies(id, team)
                    || self
                        .offered(title, hosted)
                        .is_none_or(|o| o.teams.iter().any(|t| t.eq_ignore_ascii_case(team))));
        if !plain(team, ID_MAX) || !known {
            return Err(refuse(Refusal::BadSettings, sentences::UNKNOWN_TEAM));
        }
        Ok(())
    }
}
