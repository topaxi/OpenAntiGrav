//! The rooms of an online lobby as a state machine with no I/O: who is in which room, who
//! owns it, the ready and start gate, and the race slots with the rooms waiting for one.
//!
//! A message goes in ([`Rooms::handle`]), replies and room snapshots collect in an outbox
//! ([`Rooms::take_outbox`]), the clock is [`Rooms::tick`] (milliseconds the caller counts),
//! and a race to bring up comes out of [`Rooms::take_launch`]. The service in
//! [`super::server`] only moves bytes and processes; every rule is here.
//!
//! Chosen, not measured, after Omega's lobby (`docs/networking/online-lobby.md`): the
//! owner is the person who made the room and the next in line when they leave; START
//! needs [`Config::min_players`] people and every pick made; a room that pressed START
//! while every slot ([`Config::race_slots`]) is taken waits in a FIFO and is told its place; the room is back to `Open`
//! when its race ends, picks cleared, its members in it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::race_mods::{lacking, overall_hash};
use oag_replay::RaceMod;
use oag_title::eliminator::RuleSet;

use crate::discovery::{Compat, Local, NO_MODS, differs, mountable};
use crate::wire::board::Board;
use crate::wire::online::{
    Edition, MAX_PLAYERS, MIN_PLAYERS, Member, Message, Phase, Refusal, RoomInfo, RoomSettings,
    Snapshot,
};
use crate::wire::{PROTOCOL, RaceParams};

/// The fewest zones a Zone room may ask for (Omega's `NitroTarget` slider starts at 15).
pub const MIN_ZONE_TARGET: u8 = 15;
/// The most zones a Zone room may ask for (the slider ends at 55).
pub const MAX_ZONE_TARGET: u8 = 55;

/// The most kills a room's Eliminator asks for. **Chosen, not measured**: the longest entry of
/// Pulse's `KILLS` list, whose values the lobby does not read.
pub const MAX_KILL_TARGET: u8 = 25;
/// The most laps a room may ask for (Omega's slider ends at 20).
const MAX_LAPS: u8 = 20;

mod choice;
pub mod closing;
pub mod names;
pub mod offered;
mod reach;

pub use offered::Offered;

/// Joins a room's note to what its armed rematch waits for.
const REMATCH_WAIT: &str = " - rematch, ";

/// One connected person, as the lobby knows them.
pub type ClientId = u32;

/// The longest name, in characters. Chosen.
pub const NAME_MAX: usize = 24;

/// How the rooms behave.
#[derive(Debug, Clone)]
pub struct Config {
    /// The fewest people START needs.
    pub min_players: u8,
    /// Milliseconds between a room getting a slot and its race being brought up.
    pub countdown_ms: u32,
    /// What this server races, per title (its images' own title and platform, and every race mod
    /// its mods folder lets it race): a room can only be made in one of these, and a person sees
    /// it only if theirs can race it.
    pub titles: Vec<Edition>,
    /// Titles no room may be made in, by `Title::name`, whoever would host it: the ones
    /// [`not_offered_online`] names. Checked on every room, server-run or player-hosted.
    pub not_offered: Vec<String>,
    /// What each title of the server's images offers a room ([`offered`]); a title with no
    /// entry is held to the shape of a name alone.
    pub offered: Vec<Offered>,
    /// `None`: a launch carries no seed and the service draws each race's from the system's
    /// randomness. A number fixes every seed, for tests: it is mixed with the room id and the
    /// launch count, so anyone who knows it can tell a race's seed.
    pub seed: Option<u64>,
    /// How many server races run at once, each on its own slot. A player-hosted room takes none.
    pub race_slots: u8,
}

/// What a room is refused with for a title in [`Config::not_offered`].
#[must_use]
pub fn not_offered_text(title: &str) -> String {
    format!("{title} is not offered online at this time")
}

/// The names of the titles an online lobby refuses: every title of `titles` whose
/// `Title::online_by_default` is `false`, none when `opted_in` (the operator's explicit
/// choice; `docs/architecture/adr/0115-online-lobbies-do-not-offer-a-title-whose-official-servers-run.md`).
#[must_use]
pub fn not_offered_online(titles: &[&oag_title::Title], opted_in: bool) -> Vec<String> {
    if opted_in {
        return Vec::new();
    }
    titles
        .iter()
        .filter(|title| !title.online_by_default)
        .map(|title| title.name.to_string())
        .collect()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            min_players: MIN_PLAYERS,
            countdown_ms: 3_000,
            titles: Vec::new(),
            not_offered: Vec::new(),
            offered: Vec::new(),
            seed: None,
            race_slots: 1,
        }
    }
}

/// A race to bring up: the room that earned a slot, the race, and who sits where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// The room.
    pub room: u32,
    /// The race, seats in `seats` order.
    pub params: RaceParams,
    /// The people who race: seat `i` is `seats[i]`.
    pub seats: Vec<(ClientId, String)>,
    /// The room's owner runs the race (seat 0), not the server.
    pub hosted: bool,
    /// The server's race slot, from 0; `None` for a player-hosted race.
    pub slot: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Open,
    Queued,
    Countdown { until: u64, shown: u32 },
    Racing,
}

#[derive(Debug, Clone)]
struct Occupant {
    client: ClientId,
    team: String,
    ready: bool,
    /// The Pilot Assist level index this person asked for ([`Message::Ready`]).
    assist: u8,
    /// They asked for a rematch while the race was still running: ready when it ends.
    again: bool,
}

#[derive(Debug, Clone)]
struct Room {
    id: u32,
    settings: RoomSettings,
    /// Owner first, then in join order.
    members: Vec<Occupant>,
    stage: Stage,
    note: String,
    /// The last race's final board.
    board: Board,
    /// The owner asked for a rematch: the start fires once everyone is ready.
    armed: bool,
    /// Names (lower case) the owner removed: refused back while the room exists.
    banned: Vec<String>,
    /// The owner's machine runs the race: the room takes no server slot, its reference
    /// edition is the owner's, and it closes when the owner leaves.
    hosted: bool,
    /// The race mods a server room races, fixed by the person who made it. A player-hosted room
    /// races its owner's edition instead and leaves this empty.
    mods: Vec<RaceMod>,
}

/// What a member is told when their race could not be run.
pub const RACE_FAILED: &str = "the server could not run this race";

/// What a member is told when a player-hosted room closes under them.
pub const HOST_LEFT: &str = "the host left: this game is closed";
/// What a member is told when a player-hosted race ends because its host went.
pub const HOST_LEFT_RACING: &str = "the host left: a player-hosted race ends with its host";

/// What a person is told whose game could not reach the host of the room they joined.
pub const NO_PATH: &str = "this host cannot be reached from your network";

#[derive(Debug, Clone)]
struct Person {
    name: String,
    titles: Vec<Edition>,
    room: Option<u32>,
}

/// Every room, every person, and the race slots.
#[derive(Debug)]
pub struct Rooms {
    config: Config,
    people: BTreeMap<ClientId, Person>,
    rooms: Vec<Room>,
    /// Rooms that pressed START while every slot was taken (or not yet promoted), first in line
    /// first.
    queue: VecDeque<u32>,
    /// The room holding each race slot, counting down or racing.
    slots: Vec<Option<u32>>,
    next_room: u32,
    launches: u64,
    outbox: Vec<(ClientId, Message)>,
    launches_due: VecDeque<Launch>,
    now: u64,
    /// Members still finding their way to their host ([`reach`]).
    reaching: BTreeSet<ClientId>,
    /// The lobby was asked to stop ([`closing`]).
    closing: bool,
}

/// A refusal and the line that goes with it.
type Fail = (Refusal, String);

fn refuse(code: Refusal, text: &str) -> Fail {
    (code, text.to_string())
}

impl Rooms {
    /// An empty lobby.
    #[must_use]
    pub fn new(config: Config) -> Self {
        let slots = vec![None; usize::from(config.race_slots)];
        Self {
            config,
            people: BTreeMap::new(),
            rooms: Vec::new(),
            queue: VecDeque::new(),
            slots,
            next_room: 1,
            launches: 0,
            outbox: Vec::new(),
            launches_due: VecDeque::new(),
            now: 0,
            reaching: BTreeSet::new(),
            closing: false,
        }
    }

    /// The titles this server races.
    #[must_use]
    pub fn titles(&self) -> Vec<String> {
        self.config.titles.iter().map(|e| e.title.clone()).collect()
    }

    /// A person connected, under `name`, able to race `titles`.
    ///
    /// # Errors
    ///
    /// [`Refusal::BadName`]: empty, too long, or another connected person has it.
    /// [`Refusal::Closing`]: the lobby was asked to stop ([`closing`]).
    pub fn connect(&mut self, id: ClientId, name: &str, titles: Vec<Edition>) -> Result<(), Fail> {
        let name = self.admit(name, &titles)?;
        let folded = names::fold(name);
        if self.people.values().any(|p| names::fold(&p.name) == folded) {
            return Err(refuse(Refusal::BadName, "that name is in use"));
        }
        self.people.insert(
            id,
            Person {
                name: name.to_string(),
                titles,
                room: None,
            },
        );
        Ok(())
    }

    /// Everything [`Self::connect`] asks of a person but that their name is free; answers the
    /// name as it is kept.
    ///
    /// # Errors
    ///
    /// As [`Self::connect`].
    pub fn admit<'a>(&self, name: &'a str, titles: &[Edition]) -> Result<&'a str, Fail> {
        self.open_for_more()?;
        let Some(name) = names::accept(name) else {
            return Err(refuse(Refusal::BadName, names::BAD_NAME));
        };
        if !offered::sound_editions(titles) {
            return Err(refuse(
                Refusal::Content,
                "your list of titles and mods is larger than this lobby takes",
            ));
        }
        // A build that differs on a title this server races is refused here, by name, instead of
        // at the race's tick-0 hash a minute later.
        if let Some(server) = self.config.titles.iter().find(|server| {
            titles.iter().any(|theirs| {
                theirs.title == server.title
                    && theirs.platform == server.platform
                    && theirs.build != server.build
            })
        }) {
            let theirs = titles
                .iter()
                .find(|theirs| theirs.title == server.title)
                .map_or("", |theirs| theirs.build.as_str());
            return Err(refuse(
                Refusal::Version,
                &format!(
                    "this server is build {}, yours is {theirs}: races only match between the same build",
                    server.build
                ),
            ));
        }
        Ok(name)
    }

    /// The refusal of anything that would add to what a closing lobby waits for.
    fn open_for_more(&self) -> Result<(), Fail> {
        if self.closing {
            return Err(refuse(Refusal::Closing, closing::CLOSING));
        }
        Ok(())
    }

    /// A person's name, while connected.
    #[must_use]
    pub fn name(&self, id: ClientId) -> Option<&str> {
        self.people.get(&id).map(|p| p.name.as_str())
    }

    /// The room a person is in.
    #[must_use]
    pub fn room_of(&self, id: ClientId) -> Option<u32> {
        self.people.get(&id).and_then(|p| p.room)
    }

    /// How many rooms are open.
    #[must_use]
    pub fn count(&self) -> usize {
        self.rooms.len()
    }

    /// The room holding the first taken race slot.
    #[must_use]
    pub fn active(&self) -> Option<u32> {
        self.slots.iter().copied().flatten().next()
    }

    /// The slot `room` holds.
    fn slot_of(&self, room: u32) -> Option<u8> {
        let slot = self.slots.iter().position(|&held| held == Some(room))?;
        u8::try_from(slot).ok()
    }

    /// Takes `room` out of the slot it holds, if any.
    fn free_slot(&mut self, room: u32) {
        for held in &mut self.slots {
            if *held == Some(room) {
                *held = None;
            }
        }
    }

    /// Everything to send since the last call.
    pub fn take_outbox(&mut self) -> Vec<(ClientId, Message)> {
        std::mem::take(&mut self.outbox)
    }

    /// A race to bring up, once a room's countdown has run out.
    pub fn take_launch(&mut self) -> Option<Launch> {
        self.launches_due.pop_front()
    }

    fn say(&mut self, to: ClientId, message: Message) {
        self.outbox.push((to, message));
    }

    fn room_index(&self, id: u32) -> Option<usize> {
        self.rooms.iter().position(|r| r.id == id)
    }

    /// The edition of `title` a room is judged against and races: its `host`'s own when the
    /// owner hosts, else the server's.
    fn reference(&self, title: &str, host: Option<ClientId>) -> Option<&Edition> {
        match host {
            Some(host) => self.edition_of(host, title),
            None => self.config.titles.iter().find(|e| e.title == title),
        }
    }

    /// The race mods a room of `host`'s lists for `title`, and their overall hash: the host's
    /// own, or for a server room the `chosen` set.
    fn listed<'a>(
        &'a self,
        title: &str,
        host: Option<ClientId>,
        chosen: &'a [RaceMod],
    ) -> (u64, &'a [RaceMod]) {
        match host {
            Some(_) => self
                .reference(title, host)
                .map_or((NO_MODS, &[][..]), |e| (e.content, &e.mods[..])),
            None => (overall_hash(chosen), chosen),
        }
    }

    /// Why `id` cannot race `title` in a room of `host`'s (`None`: the server's own, racing
    /// `chosen`), `None` when it can: the person's edition of it against the room's
    /// ([`Self::reference`]), by the decision LAN discovery makes ([`differs`]).
    fn mismatch(
        &self,
        id: ClientId,
        title: &str,
        host: Option<ClientId>,
        chosen: &[RaceMod],
    ) -> Option<Compat> {
        let server = match self.reference(title, host) {
            Some(edition) => edition,
            None if host.is_some() => return Some(Compat::OtherTitle),
            None => return None,
        };
        let Some(theirs) = self
            .people
            .get(&id)
            .and_then(|p| p.titles.iter().find(|e| e.title == title))
        else {
            return Some(Compat::OtherTitle);
        };
        let local = Local {
            protocol: PROTOCOL,
            build: &theirs.build,
            title: &theirs.title,
            platform: &theirs.platform,
            content: theirs.content,
            installed: &theirs.installed,
        };
        let (content, mods) = self.listed(title, host, chosen);
        let facts = Local {
            protocol: PROTOCOL,
            build: &server.build,
            title: &server.title,
            platform: &server.platform,
            content,
            installed: &[],
        };
        match differs(&local, &facts) {
            // The race mounts the room's set, so installed is enough (ADR-0103, ADR-0120), file
            // for file (ADR-0119).
            Some(Compat::OtherContent) if mountable(content, mods, &theirs.installed) => None,
            other => other,
        }
    }

    fn can_race(
        &self,
        id: ClientId,
        title: &str,
        host: Option<ClientId>,
        chosen: &[RaceMod],
    ) -> bool {
        self.mismatch(id, title, host, chosen).is_none()
    }

    /// The edition of `title` that `id` said at its hello, `None` for an unknown person or a
    /// title it did not list.
    #[must_use]
    pub fn edition_of(&self, id: ClientId, title: &str) -> Option<&Edition> {
        self.people
            .get(&id)
            .and_then(|p| p.titles.iter().find(|e| e.title == title))
    }

    /// The build this lobby runs: its own editions' (they all carry it), else this binary's.
    #[must_use]
    pub fn own_build(&self) -> &str {
        self.config
            .titles
            .first()
            .map_or(crate::BUILD_VERSION, |e| e.build.as_str())
    }

    /// Whether the server holds every one of `mods` for `title`, so it can load a race that
    /// lists them.
    #[must_use]
    pub fn server_holds(&self, title: &str, mods: &[RaceMod]) -> bool {
        let installed = self
            .reference(title, None)
            .map_or(&[][..], |e| e.installed.as_slice());
        lacking(mods, installed).is_empty()
    }

    /// The person whose edition a room is judged against: its owner when the owner hosts.
    fn host_of(room: &Room) -> Option<ClientId> {
        room.hosted
            .then(|| room.members.first().map(|m| m.client))
            .flatten()
    }

    fn content_refusal(
        &self,
        id: ClientId,
        title: &str,
        host: Option<ClientId>,
        chosen: &[RaceMod],
    ) -> Fail {
        let whose = if host.is_some() { "host" } else { "server" };
        match self.mismatch(id, title, host, chosen) {
            Some(Compat::OtherVersion) => refuse(
                Refusal::Version,
                &format!("your build differs from the {whose}'s, so the race would not match"),
            ),
            Some(Compat::OtherContent) => refuse(
                Refusal::Content,
                &self
                    .mods_refusal(id, title, host, chosen)
                    .unwrap_or_else(|| {
                        format!("your mods differ from the {whose}'s, so the race would not match")
                    }),
            ),
            _ => refuse(
                Refusal::Content,
                &format!("you do not have this {whose}'s pressing of that title"),
            ),
        }
    }

    /// The mods the room lists that `id` cannot mount: those it has not installed, then
    /// those it has another version of.
    fn lacked(
        &self,
        id: ClientId,
        title: &str,
        host: Option<ClientId>,
        chosen: &[RaceMod],
    ) -> (Vec<RaceMod>, Vec<RaceMod>) {
        let Some(theirs) = self.edition_of(id, title) else {
            return Default::default();
        };
        let lacked = lacking(self.listed(title, host, chosen).1, &theirs.installed);
        let owned = |entries: Vec<&RaceMod>| entries.into_iter().cloned().collect();
        (owned(lacked.absent), owned(lacked.differing))
    }

    /// Why the mods refuse `id` by name, `None` when the refusal is not about those.
    fn mods_refusal(
        &self,
        id: ClientId,
        title: &str,
        host: Option<ClientId>,
        chosen: &[RaceMod],
    ) -> Option<String> {
        let (absent, differing) = self.lacked(id, title, host, chosen);
        let say = |entries: &[RaceMod], sentence: &str| {
            let names: Vec<String> = entries.iter().map(RaceMod::label).collect();
            (!names.is_empty()).then(|| format!("{sentence}: {}", names.join(", ")))
        };
        let said: Vec<String> = [
            say(&differing, "you have another version of the host's mods"),
            say(&absent, "you do not have the host's mods"),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!said.is_empty()).then(|| said.join("; "))
    }

    fn is_banned(&self, room: &Room, id: ClientId) -> bool {
        self.name(id)
            .is_some_and(|name| room.banned.contains(&names::fold(name)))
    }

    fn snapshot(&self, index: usize) -> Snapshot {
        let room = &self.rooms[index];
        let phase = match room.stage {
            Stage::Open => Phase::Open,
            Stage::Queued => Phase::Queued {
                position: self
                    .queue
                    .iter()
                    .position(|&q| q == room.id)
                    .map_or(1, |p| u16::try_from(p + 1).unwrap_or(u16::MAX)),
            },
            Stage::Countdown { until, .. } => Phase::Countdown {
                millis: u32::try_from(until.saturating_sub(self.now)).unwrap_or(u32::MAX),
            },
            Stage::Racing => Phase::Racing,
        };
        Snapshot {
            id: room.id,
            settings: room.settings.clone(),
            members: room
                .members
                .iter()
                .enumerate()
                .map(|(i, m)| Member {
                    name: self
                        .people
                        .get(&m.client)
                        .map(|p| p.name.clone())
                        .unwrap_or_default(),
                    team: m.team.clone(),
                    ready: m.ready && !self.reaching.contains(&m.client),
                    owner: i == 0,
                })
                .collect(),
            phase,
            // While closing this is the one thing to say, over a race's reason or a join.
            note: if self.closing {
                closing::CLOSING.to_string()
            } else {
                room.note.clone()
            },
            board: room.board.clone(),
            rematch: room.armed,
            player_hosted: room.hosted,
        }
    }

    fn push_room(&mut self, index: usize) {
        let snapshot = self.snapshot(index);
        let to: Vec<ClientId> = self.rooms[index].members.iter().map(|m| m.client).collect();
        for client in to {
            self.say(client, Message::Room(snapshot.clone()));
        }
    }

    fn push_queue(&mut self) {
        let queued: Vec<u32> = self.queue.iter().copied().collect();
        for id in queued {
            if let Some(index) = self.room_index(id) {
                self.push_room(index);
            }
        }
    }

    fn validate(
        &self,
        id: ClientId,
        settings: &mut RoomSettings,
        hosted: bool,
    ) -> Result<(), Fail> {
        if self.config.not_offered.contains(&settings.title) {
            return Err(refuse(
                Refusal::NotOffered,
                &not_offered_text(&settings.title),
            ));
        }
        if hosted {
            // The host's own edition is the room's reference: it only has to have the title.
            if self.mismatch(id, &settings.title, Some(id), &[]).is_some() {
                return Err(refuse(
                    Refusal::BadSettings,
                    "you cannot host a title you did not say you have",
                ));
            }
        } else {
            if !self.config.titles.iter().any(|e| e.title == settings.title) {
                return Err(refuse(
                    Refusal::BadSettings,
                    "this server does not race that title",
                ));
            }
            // The title, pressing and build: what the person may bring is `choice`'s question.
            if !self.can_race(id, &settings.title, None, &[]) {
                return Err(self.content_refusal(id, &settings.title, None, &[]));
            }
        }
        self.vet_circuit(settings, hosted)?;
        match oag_race::Mode::from_name(&settings.mode) {
            None => return Err(refuse(Refusal::BadSettings, "unknown race mode")),
            // Detonator: "single player only" (`Mode::max_people`).
            Some(mode) if mode.max_people() == Some(1) => {
                return Err(refuse(Refusal::BadSettings, "a single-player race mode"));
            }
            Some(_) => {}
        }
        settings.max_players = settings
            .max_players
            .clamp(self.config.min_players, MAX_PLAYERS);
        let mode = oag_race::Mode::from_name(&settings.mode);
        settings.laps = if mode.is_some_and(crate::race::mode_has_laps) {
            settings.laps.min(MAX_LAPS)
        } else {
            0
        };
        if let Some(mode) = mode {
            settings.weapons = crate::race::room_weapons(mode, settings.weapons);
        }
        let Some(rules) = crate::race::rule_set(&settings.eliminator_rules) else {
            return Err(refuse(Refusal::BadSettings, "unknown Eliminator rules"));
        };
        let eliminator = mode == Some(oag_race::Mode::Eliminator);
        let fury = eliminator && rules == RuleSet::Fury;
        settings.eliminator_kill_target = if eliminator && !fury {
            settings.eliminator_kill_target.min(MAX_KILL_TARGET)
        } else {
            0
        };
        if fury {
            settings.eliminator_rules = rules.name().to_string();
        } else {
            settings.eliminator_rules.clear();
        }
        if !eliminator {
            settings.eliminator_score_target = 0;
        }
        settings.zone_target = if mode == Some(oag_race::Mode::Zone) && settings.zone_target > 0 {
            settings.zone_target.clamp(MIN_ZONE_TARGET, MAX_ZONE_TARGET)
        } else {
            0
        };
        Ok(())
    }

    /// The rooms `id` may see: the ones in a title it can race, and a player-hosted one it
    /// could race but for mods it has not installed, listed with them and not joinable.
    #[must_use]
    pub fn list(&self, id: ClientId) -> Vec<RoomInfo> {
        self.rooms
            .iter()
            // A room everyone left while its race runs holds its slot until the race is
            // reported over: nothing a person can join or read a name off.
            .filter(|r| !r.members.is_empty())
            .filter_map(|r| {
                let title = &r.settings.title;
                let host = Self::host_of(r);
                let (missing, differing) = match self.mismatch(id, title, host, &r.mods) {
                    None => Default::default(),
                    // Nothing to name when the content differs for another reason.
                    Some(Compat::OtherContent) => Some(self.lacked(id, title, host, &r.mods))
                        .filter(|(absent, differing)| {
                            !(absent.is_empty() && differing.is_empty())
                        })?,
                    Some(_) => return None,
                };
                Some(RoomInfo {
                    id: r.id,
                    owner: r
                        .members
                        .first()
                        .and_then(|m| self.people.get(&m.client))
                        .map(|p| p.name.clone())
                        .unwrap_or_default(),
                    settings: r.settings.clone(),
                    members: u8::try_from(r.members.len()).unwrap_or(u8::MAX),
                    joinable: missing.is_empty()
                        && differing.is_empty()
                        && r.stage == Stage::Open
                        && r.members.len() < usize::from(r.settings.max_players)
                        && !self.is_banned(r, id),
                    player_hosted: r.hosted,
                    missing,
                    differing,
                })
            })
            .collect()
    }

    /// One message from a connected person.
    pub fn handle(&mut self, id: ClientId, message: Message) {
        if !self.people.contains_key(&id) {
            return;
        }
        let result = match message {
            Message::ListRooms => {
                let mut rooms = self.list(id);
                offered::fit_list(&mut rooms);
                self.say(id, Message::Rooms(rooms));
                Ok(())
            }
            Message::CreateRoom(settings) => self.create(id, settings, false),
            Message::JoinRoom { room } => self.join(id, room),
            Message::Edit(settings) => self.edit(id, settings),
            Message::Ready {
                team,
                ready,
                assist,
            } => self.ready(id, &team, ready, assist),
            Message::Start => self.start(id),
            Message::Rematch => self.rematch(id),
            Message::Kick { name } => self.kick(id, &name),
            Message::Leave => {
                if self.room_of(id).is_some() {
                    self.leave(id, "you left the room");
                    Ok(())
                } else {
                    Err(refuse(Refusal::NotInRoom, "you are not in a room"))
                }
            }
            _ => Err(refuse(
                Refusal::BadSettings,
                "a client cannot send that message",
            )),
        };
        if let Err((code, text)) = result {
            self.say(id, Message::Rejected { code, text });
        }
    }

    /// Whether `id` could open a player-hosted room with `settings` right now: what the
    /// service asks before it spends a probe on the offer.
    ///
    /// # Errors
    ///
    /// The refusal [`Self::create_hosted`] would give.
    pub fn vet_hosted(&self, id: ClientId, settings: &RoomSettings) -> Result<(), Fail> {
        self.open_for_more()?;
        if self.room_of(id).is_some() {
            return Err(refuse(Refusal::InRoom, "leave your room first"));
        }
        self.validate(id, &mut settings.clone(), true)
    }

    /// Opens a room whose race `id`'s own machine runs. The service calls this once the
    /// offer is verified and the host's port answered; a refusal goes to the outbox.
    pub fn create_hosted(&mut self, id: ClientId, settings: RoomSettings) {
        if !self.people.contains_key(&id) {
            return;
        }
        if let Err((code, text)) = self.create(id, settings, true) {
            self.say(id, Message::Rejected { code, text });
        }
    }

    /// How many player-hosted rooms there are.
    #[must_use]
    pub fn hosted_rooms(&self) -> usize {
        self.rooms.iter().filter(|r| r.hosted).count()
    }

    /// The player-hosted room `id` owns, if any.
    #[must_use]
    pub fn hosted_by(&self, id: ClientId) -> Option<u32> {
        self.rooms
            .iter()
            .find(|r| r.hosted && r.members.first().map(|m| m.client) == Some(id))
            .map(|r| r.id)
    }

    /// Whether `room` is still there.
    #[must_use]
    pub fn exists(&self, room: u32) -> bool {
        self.room_index(room).is_some()
    }

    /// Closes `room` under everyone in it, each told `reason`: an operator's ban of its host.
    pub fn close(&mut self, room: u32, reason: &str) {
        let Some(index) = self.room_index(room) else {
            return;
        };
        let members: Vec<ClientId> = self.rooms[index].members.iter().map(|m| m.client).collect();
        for client in members {
            if let Some(person) = self.people.get_mut(&client) {
                person.room = None;
            }
            self.reaching.remove(&client);
            self.say(
                client,
                Message::Left {
                    reason: reason.to_string(),
                },
            );
        }
        if let Some(index) = self.room_index(room) {
            self.close_room(index);
        }
    }

    fn create(
        &mut self,
        id: ClientId,
        mut settings: RoomSettings,
        hosted: bool,
    ) -> Result<(), Fail> {
        self.open_for_more()?;
        if self.room_of(id).is_some() {
            return Err(refuse(Refusal::InRoom, "leave your room first"));
        }
        self.validate(id, &mut settings, hosted)?;
        let choice = if hosted {
            choice::Choice::default()
        } else {
            self.choose(id, &settings.title)?
        };
        if choice.refused() {
            self.say_choice(id, choice);
            return Ok(());
        }
        let room = Room {
            id: self.next_room,
            settings,
            members: vec![Occupant {
                client: id,
                team: String::new(),
                ready: false,
                assist: 0,
                again: false,
            }],
            stage: Stage::Open,
            note: String::new(),
            board: Board::default(),
            armed: false,
            banned: Vec::new(),
            hosted,
            mods: choice.mods.clone(),
        };
        self.next_room += 1;
        if let Some(person) = self.people.get_mut(&id) {
            person.room = Some(room.id);
        }
        self.rooms.push(room);
        self.push_room(self.rooms.len() - 1);
        self.say_choice(id, choice);
        Ok(())
    }

    fn join(&mut self, id: ClientId, room: u32) -> Result<(), Fail> {
        if self.room_of(id).is_some() {
            return Err(refuse(Refusal::InRoom, "leave your room first"));
        }
        let Some(index) = self.room_index(room) else {
            return Err(refuse(Refusal::NoSuchRoom, "no such room"));
        };
        let title = self.rooms[index].settings.title.clone();
        let host = Self::host_of(&self.rooms[index]);
        let chosen = &self.rooms[index].mods;
        if !self.can_race(id, &title, host, chosen) {
            return Err(self.content_refusal(id, &title, host, chosen));
        }
        if self.is_banned(&self.rooms[index], id) {
            return Err(refuse(
                Refusal::Kicked,
                "the host removed you from this game",
            ));
        }
        if self.rooms[index].stage != Stage::Open {
            return Err(refuse(Refusal::Started, "this game has already started"));
        }
        if self.rooms[index].members.len() >= usize::from(self.rooms[index].settings.max_players) {
            return Err(refuse(Refusal::Full, "this game is full"));
        }
        self.rooms[index].members.push(Occupant {
            client: id,
            team: String::new(),
            ready: false,
            assist: 0,
            again: false,
        });
        self.rooms[index].note = format!("{} joined", self.name(id).unwrap_or_default());
        if let Some(person) = self.people.get_mut(&id) {
            person.room = Some(room);
        }
        self.push_room(index);
        Ok(())
    }

    fn owned(&self, id: ClientId) -> Result<usize, Fail> {
        let Some(room) = self.room_of(id) else {
            return Err(refuse(Refusal::NotInRoom, "you are not in a room"));
        };
        let index = self
            .room_index(room)
            .ok_or_else(|| refuse(Refusal::NotInRoom, "no room"))?;
        if self.rooms[index].members.first().map(|m| m.client) != Some(id) {
            return Err(refuse(Refusal::NotOwner, "only the owner can do that"));
        }
        Ok(index)
    }

    fn edit(&mut self, id: ClientId, mut settings: RoomSettings) -> Result<(), Fail> {
        let index = self.owned(id)?;
        if self.rooms[index].stage != Stage::Open {
            return Err(refuse(
                Refusal::Started,
                "the settings are locked once START is pressed",
            ));
        }
        let hosted = self.rooms[index].hosted;
        self.validate(id, &mut settings, hosted)?;
        let host = Self::host_of(&self.rooms[index]);
        // The room's mods are those of one title: another title is another choice, the owner's.
        let choice = if hosted || self.rooms[index].settings.title == settings.title {
            None
        } else {
            let choice = self.choose(id, &settings.title)?;
            if choice.refused() {
                self.say_choice(id, choice);
                return Ok(());
            }
            Some(choice)
        };
        let mut kicked = Vec::new();
        let room = &mut self.rooms[index];
        let changed = room.settings != settings;
        // A ship of one title is no pick in another, and a rematch would carry it over.
        if room.settings.title != settings.title {
            for member in &mut room.members {
                member.team.clear();
            }
        }
        room.settings = settings.clone();
        if let Some(choice) = &choice {
            room.mods.clone_from(&choice.mods);
        }
        if changed {
            room.armed = false;
            for member in &mut room.members {
                member.ready = false;
            }
            room.note = "the owner changed the settings".to_string();
        }
        let members: Vec<ClientId> = room.members.iter().map(|m| m.client).collect();
        let chosen = room.mods.clone();
        for client in members {
            if client != id && !self.can_race(client, &settings.title, host, &chosen) {
                kicked.push(client);
            }
        }
        for client in kicked {
            self.leave(
                client,
                "the owner changed the settings and picked content that you do not have",
            );
        }
        // The room may have shrunk to the new size: the latest to join are asked to go.
        if let Some(index) = self.room_index(self.room_of(id).unwrap_or(0)) {
            let max = usize::from(self.rooms[index].settings.max_players);
            while self.rooms[index].members.len() > max {
                let last = self.rooms[index].members.last().map(|m| m.client);
                if let Some(last) = last {
                    self.leave(last, "the owner made the room smaller");
                }
            }
            self.push_room(index);
        }
        if let Some(choice) = choice {
            self.say_choice(id, choice);
        }
        Ok(())
    }

    fn ready(&mut self, id: ClientId, team: &str, ready: bool, assist: u8) -> Result<(), Fail> {
        let Some(room) = self.room_of(id) else {
            return Err(refuse(Refusal::NotInRoom, "you are not in a room"));
        };
        let index = self
            .room_index(room)
            .ok_or_else(|| refuse(Refusal::NotInRoom, "no room"))?;
        if ready && team.is_empty() {
            return Err(refuse(Refusal::NotReady, "pick a ship first"));
        }
        let title = self.rooms[index].settings.title.clone();
        self.vet_team(id, &title, team)?;
        match self.rooms[index].stage {
            Stage::Open => {}
            Stage::Queued | Stage::Countdown { .. } if !ready => {
                self.cancel_start(index, "a pick was taken back");
            }
            _ => return Err(refuse(Refusal::Started, "this game has already started")),
        }
        if let Some(member) = self.rooms[index]
            .members
            .iter_mut()
            .find(|m| m.client == id)
        {
            member.team = team.to_string();
            member.ready = ready;
            member.assist = assist;
        }
        self.push_room(index);
        self.try_rematch(index);
        Ok(())
    }

    /// A person wants to race again with the room's settings: ready with the team last
    /// picked, now, or when the race still running ends. From the owner it also arms the
    /// start, which fires once everyone is ready and enough people remain.
    fn rematch(&mut self, id: ClientId) -> Result<(), Fail> {
        self.open_for_more()?;
        let Some(room) = self.room_of(id) else {
            return Err(refuse(Refusal::NotInRoom, "you are not in a room"));
        };
        let index = self
            .room_index(room)
            .ok_or_else(|| refuse(Refusal::NotInRoom, "no room"))?;
        let racing = self.rooms[index].stage == Stage::Racing;
        let owner = self.rooms[index].members.first().map(|m| m.client) == Some(id);
        let Some(member) = self.rooms[index]
            .members
            .iter_mut()
            .find(|m| m.client == id)
        else {
            return Err(refuse(Refusal::NotInRoom, "no room"));
        };
        if member.team.is_empty() {
            return Err(refuse(Refusal::NotReady, "pick a ship first"));
        }
        if racing {
            member.again = true;
        } else {
            member.ready = true;
        }
        if owner {
            self.rooms[index].armed = true;
        }
        if !owner {
            let name = self.name(id).unwrap_or_default().to_string();
            self.rooms[index].note = format!("{name} wants to race again");
        }
        self.push_room(index);
        self.try_rematch(index);
        Ok(())
    }

    /// Starts an armed rematch once the room is open, full enough and everyone is ready;
    /// otherwise says who it is waiting for.
    fn try_rematch(&mut self, index: usize) {
        let room = &self.rooms[index];
        if !room.armed || room.stage != Stage::Open {
            return;
        }
        let owner = room.members[0].client;
        match self.start(owner) {
            Ok(()) => self.rooms[index].armed = false,
            Err((_, text)) if text.starts_with("waiting for") => {
                // The reason the last race ended stays; the wait follows it.
                let note = &self.rooms[index].note;
                let base = note.split(REMATCH_WAIT).next().unwrap_or_default();
                self.rooms[index].note = format!("{base}{REMATCH_WAIT}{text}");
                self.push_room(index);
            }
            Err((_, text)) => {
                self.rooms[index].armed = false;
                self.rooms[index].note = text;
                self.push_room(index);
            }
        }
    }

    /// The owner removes `name` from the room. Refused back while the room exists.
    fn kick(&mut self, id: ClientId, name: &str) -> Result<(), Fail> {
        let index = self.owned(id)?;
        if matches!(
            self.rooms[index].stage,
            Stage::Racing | Stage::Countdown { .. }
        ) {
            return Err(refuse(
                Refusal::Started,
                "nobody can be removed once the race is starting",
            ));
        }
        let wanted = names::fold(name);
        let target = self.rooms[index]
            .members
            .iter()
            .map(|m| m.client)
            .find(|&client| self.name(client).is_some_and(|n| names::fold(n) == wanted));
        let Some(target) = target else {
            return Err(refuse(
                Refusal::NotInRoom,
                "nobody of that name is in the room",
            ));
        };
        if target == id {
            return Err(refuse(
                Refusal::BadSettings,
                "you cannot remove yourself: leave instead",
            ));
        }
        let shown = self.name(target).unwrap_or_default().to_string();
        self.rooms[index].banned.push(wanted);
        self.leave(target, "the host removed you from this game");
        if let Some(index) = self.room_index(self.room_of(id).unwrap_or(0)) {
            self.rooms[index].note = format!("{shown} was removed by the host");
            self.push_room(index);
        }
        Ok(())
    }

    fn start(&mut self, id: ClientId) -> Result<(), Fail> {
        let index = self.owned(id)?;
        self.open_for_more()?;
        let room = &self.rooms[index];
        if room.stage != Stage::Open {
            return Err(refuse(Refusal::Started, "this game has already started"));
        }
        if room.members.len() < usize::from(self.config.min_players) {
            return Err(refuse(
                Refusal::NeedPlayers,
                &format!(
                    "you cannot start this race until at least {} players are in the lobby",
                    self.config.min_players
                ),
            ));
        }
        let waiting: Vec<String> = room
            .members
            .iter()
            .filter(|m| !m.ready || self.reaching.contains(&m.client))
            .filter_map(|m| self.people.get(&m.client).map(|p| p.name.clone()))
            .collect();
        if !waiting.is_empty() {
            return Err(refuse(
                Refusal::NotReady,
                &format!("waiting for: {}", waiting.join(", ")),
            ));
        }
        self.rooms[index].armed = false;
        self.rooms[index].note = String::new();
        if self.rooms[index].hosted {
            // The owner's machine is the slot: nothing to wait in line for.
            self.rooms[index].stage = Stage::Countdown {
                until: self.now + u64::from(self.config.countdown_ms),
                shown: u32::MAX,
            };
            self.push_room(index);
            return Ok(());
        }
        self.rooms[index].stage = Stage::Queued;
        let room_id = self.rooms[index].id;
        self.queue.push_back(room_id);
        self.push_queue();
        Ok(())
    }

    fn cancel_start(&mut self, index: usize, why: &str) {
        let id = self.rooms[index].id;
        self.queue.retain(|&q| q != id);
        self.free_slot(id);
        self.rooms[index].stage = Stage::Open;
        self.rooms[index].note = why.to_string();
        self.push_queue();
    }

    /// A person left, or their link closed. In a room that is racing they simply stop
    /// being a member of it.
    pub fn leave(&mut self, id: ClientId, reason: &str) {
        let Some(person) = self.people.get_mut(&id) else {
            return;
        };
        let Some(room) = person.room.take() else {
            return;
        };
        self.reaching.remove(&id);
        self.say(
            id,
            Message::Left {
                reason: reason.to_string(),
            },
        );
        let Some(index) = self.room_index(room) else {
            return;
        };
        let name = self.name(id).unwrap_or_default().to_string();
        let owner_left = self.rooms[index].members.first().map(|m| m.client) == Some(id);
        self.rooms[index].members.retain(|m| m.client != id);
        if owner_left && self.rooms[index].hosted {
            // Nobody else can run this room's race: it closes, racing or not.
            let why = if self.rooms[index].stage == Stage::Racing {
                HOST_LEFT_RACING
            } else {
                HOST_LEFT
            };
            self.close(room, why);
            return;
        }
        if self.rooms[index].members.is_empty() {
            // A racing room stays until its race is reported over, so its slot is not freed early.
            if self.rooms[index].stage != Stage::Racing {
                self.close_room(index);
            }
            return;
        }
        if owner_left || self.rooms[index].members.len() < usize::from(self.config.min_players) {
            // A rematch the owner asked for dies with the owner, or with the people for it.
            self.rooms[index].armed = false;
        }
        self.rooms[index].note = if owner_left {
            let next = self.rooms[index].members[0].client;
            let next_name = self.name(next).unwrap_or_default().to_string();
            format!("{name} left; {next_name} has been made host of this game")
        } else {
            format!("{name} left")
        };
        let below = self.rooms[index].members.len() < usize::from(self.config.min_players);
        if below
            && matches!(
                self.rooms[index].stage,
                Stage::Queued | Stage::Countdown { .. }
            )
        {
            self.cancel_start(index, "too few people are left to start");
        }
        self.push_room(index);
    }

    fn close_room(&mut self, index: usize) {
        let id = self.rooms[index].id;
        self.queue.retain(|&q| q != id);
        self.free_slot(id);
        self.rooms.remove(index);
        self.push_queue();
    }

    /// A person's link closed: the same as leaving, and the name is free again.
    pub fn disconnect(&mut self, id: ClientId) {
        self.leave(id, "disconnected");
        self.people.remove(&id);
        self.outbox.retain(|(to, _)| *to != id);
    }

    /// The race of `room` ended (finished, crashed, timed out). Its slot is free; the
    /// room is `Open` again with its people in it, picks cleared, and `reason` in its note.
    pub fn race_over(&mut self, room: u32, reason: &str, board: Board) {
        self.free_slot(room);
        let Some(index) = self.room_index(room) else {
            return;
        };
        if self.rooms[index].members.is_empty() {
            self.close_room(index);
            return;
        }
        self.rooms[index].stage = Stage::Open;
        self.rooms[index].note = reason.to_string();
        self.rooms[index].board = board;
        // A person who asked to race again while it ran is ready for it; the rest pick again.
        for member in &mut self.rooms[index].members {
            member.ready = member.again;
            member.again = false;
        }
        self.push_room(index);
        self.try_rematch(index);
    }

    /// The race for `room` could not be brought up (the runner failed): same as it ending,
    /// with one fixed line. Why is the server's log's, since it names files of this machine.
    pub fn launch_failed(&mut self, room: u32) {
        self.race_over(room, RACE_FAILED, Board::default());
    }

    /// Whether the room's race is up (the hand-off was sent): its members read `Racing`.
    #[must_use]
    pub fn racing_members(&self, room: u32) -> Vec<ClientId> {
        self.room_index(room)
            .map(|i| self.rooms[i].members.iter().map(|m| m.client).collect())
            .unwrap_or_default()
    }

    /// Advances the clock to `now` (milliseconds): hands each free slot to the next room in
    /// line (skipping any that no longer qualifies), counts the starts down, and produces the
    /// launch when a countdown is out.
    pub fn tick(&mut self, now: u64) {
        self.now = now;
        for slot in 0..self.slots.len() {
            if self.slots[slot].is_some_and(|room| self.room_index(room).is_none()) {
                self.slots[slot] = None;
            }
            if self.slots[slot].is_none() {
                self.fill(slot, now);
            }
        }
        // The rooms holding a server slot, and every player-hosted room that pressed START.
        let counting: Vec<u32> = self
            .rooms
            .iter()
            .filter(|r| matches!(r.stage, Stage::Countdown { .. }))
            .map(|r| r.id)
            .collect();
        for room in counting {
            if let Some(index) = self.room_index(room) {
                self.count_down(index, now);
            }
        }
    }

    /// Gives the free `slot` to the first room in line that still qualifies.
    fn fill(&mut self, slot: usize, now: u64) {
        while let Some(front) = self.queue.pop_front() {
            let Some(index) = self.room_index(front) else {
                continue;
            };
            let room = &self.rooms[index];
            let ok = room.members.len() >= usize::from(self.config.min_players)
                && room.members.iter().all(|m| m.ready);
            if ok {
                self.slots[slot] = Some(front);
                self.rooms[index].stage = Stage::Countdown {
                    until: now + u64::from(self.config.countdown_ms),
                    shown: u32::MAX,
                };
                self.push_queue();
                return;
            }
            self.rooms[index].stage = Stage::Open;
            self.rooms[index].note = "the start was skipped: the room was not ready".into();
            self.push_room(index);
            self.push_queue();
        }
    }

    fn count_down(&mut self, index: usize, now: u64) {
        if let Stage::Countdown { until, shown } = self.rooms[index].stage {
            if now >= until {
                self.rooms[index].stage = Stage::Racing;
                let launch = self.launch_for(index);
                self.launches_due.push_back(launch);
                self.push_room(index);
            } else {
                let seconds = u32::try_from((until - now).div_ceil(1000)).unwrap_or(u32::MAX);
                if seconds != shown {
                    self.rooms[index].stage = Stage::Countdown {
                        until,
                        shown: seconds,
                    };
                    self.push_room(index);
                }
            }
        }
    }

    fn launch_for(&mut self, index: usize) -> Launch {
        self.launches += 1;
        let slot = self.slot_of(self.rooms[index].id);
        let room = &self.rooms[index];
        let seats: Vec<(ClientId, String)> = room
            .members
            .iter()
            .map(|m| {
                (
                    m.client,
                    self.people
                        .get(&m.client)
                        .map(|p| p.name.clone())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let teams: Vec<String> = room.members.iter().map(|m| m.team.clone()).collect();
        let max_assist = u8::try_from(oag_physics::pilot_assist::Level::ALL.len() - 1).unwrap_or(0);
        let params = RaceParams {
            title: room.settings.title.clone(),
            track: room.settings.track.clone(),
            team: teams.first().cloned().unwrap_or_default(),
            teams,
            class: room.settings.class.clone(),
            mode: room.settings.mode.clone(),
            difficulty: "elite".to_string(),
            scheme: "veteran".to_string(),
            seed: self
                .config
                .seed
                .map_or(0, |seed| seed ^ (u64::from(room.id) << 32) ^ self.launches),
            people: u8::try_from(seats.len()).unwrap_or(MAX_PLAYERS),
            opponents: room.settings.opponents,
            weapons: room.settings.weapons,
            laps: room.settings.laps,
            no_barrel_rolls: room.settings.no_barrel_rolls,
            // A seat's own level only where the room allows the assist, and never past the
            // levels there are.
            assists: room
                .members
                .iter()
                .map(|m| {
                    if room.settings.pilot_assist {
                        m.assist.min(max_assist)
                    } else {
                        0
                    }
                })
                .collect(),
            zone_target: room.settings.zone_target,
            eliminator_rules: room.settings.eliminator_rules.clone(),
            eliminator_score_target: room.settings.eliminator_score_target,
            eliminator_kill_target: room.settings.eliminator_kill_target,
            // A player host's race mounts the mods it has on; a server room's, those chosen
            // when it was made.
            mods: self
                .listed(&room.settings.title, Self::host_of(room), &room.mods)
                .1
                .to_vec(),
        };
        Launch {
            room: room.id,
            params,
            seats,
            hosted: room.hosted,
            slot,
        }
    }
}

#[cfg(test)]
mod tests;
