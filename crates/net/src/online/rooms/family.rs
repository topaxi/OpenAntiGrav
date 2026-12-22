//! Rooms that take in another title of a family (`docs/gameplay/cross-play.md`,
//! "Online rooms"; `docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md`).
//!
//! A client says what it holds ([`Edition::family`]) and no more: which room is open to
//! another title, which image its race loads and what the circuit is called there are worked
//! out here, from the titles' own data.

use oag_title::cross_play::Half;

use super::{ClientId, Refusal, Room, Rooms, refuse};
use crate::discovery::{Compat, NO_MODS};
use crate::wire::online::{Edition, RoomSettings};

/// What a person is told who lacks the content of the family a room takes in.
pub const PACKS_NEEDED: &str = "this game needs the HD and Fury packs";
/// What a person is told whose craft or settings the family does not share.
pub const FAMILY_ONLY: &str = "this game races HD ships and circuits only";

/// Whether a person may sit in a room, and why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seat {
    Open,
    Mismatch(Compat),
    /// Their title is of the room's family, which they do not hold the content of.
    Packs,
}

impl Rooms {
    /// `title`'s half as the title declares it, whatever an install holds.
    pub(super) fn declared(&self, title: &str) -> Option<Half> {
        let title = self.config.kin.iter().find(|t| t.name == title)?;
        Half::of(title, title.cross_play?.needs.iter().copied())
    }

    /// The family `edition` says it holds, believed only where its title names that family.
    pub(super) fn family_of(&self, edition: &Edition) -> &'static str {
        self.declared(&edition.title)
            .map(|half| half.play().family)
            .filter(|family| *family == edition.family)
            .unwrap_or("")
    }

    /// The server's first edition that holds `family`: what races a title it has no image of.
    pub(super) fn server_of(&self, family: &str) -> Option<&Edition> {
        self.config
            .titles
            .iter()
            .find(|e| !family.is_empty() && self.family_of(e) == family)
    }

    fn server_holds_title(&self, title: &str) -> bool {
        self.config.titles.iter().any(|e| e.title == title)
    }

    /// The title `id` is running, in a room of `title`: `title` itself when they hold it, else
    /// their title of the same family.
    fn title_of(&self, id: ClientId, title: &str) -> Option<&str> {
        let person = self.people.get(&id)?;
        let family = self.declared(title).map(|half| half.play().family);
        person
            .titles
            .iter()
            .find(|e| e.title == title)
            .or_else(|| {
                person.titles.iter().find(|e| {
                    self.declared(&e.title).map(|half| half.play().family) == family
                        && family.is_some()
                })
            })
            .map(|e| e.title.as_str())
    }

    /// Whether `title` runs a Tournament by itself, without its family.
    pub(super) fn runs_tournament(&self, title: &str) -> bool {
        self.config
            .kin
            .iter()
            .any(|t| t.name == title && t.network_tournament)
    }

    /// The family's half and its name for the circuit, when the race `settings` describe is one
    /// the family's other titles can run: a circuit, mode and class they share, no race mods,
    /// and `owner` holding the family's content.
    pub(super) fn family_race(
        &self,
        settings: &RoomSettings,
        owner: ClientId,
        host: Option<ClientId>,
        mods: &[oag_replay::RaceMod],
    ) -> Option<(Half, String)> {
        let half = self.declared(&settings.title)?;
        let holds = self
            .people
            .get(&owner)?
            .titles
            .iter()
            .any(|e| self.family_of(e) == half.play().family);
        let modded = match host {
            Some(_) => self.listed(&settings.title, host, mods).0 != NO_MODS,
            None => !mods.is_empty(),
        };
        if !holds || modded {
            return None;
        }
        let title = self.config.kin.iter().find(|t| t.name == settings.title)?;
        let track = if settings.track.is_empty() {
            title.race.track
        } else {
            &settings.track
        };
        let circuit = half.shares(track, &settings.mode, &settings.class)?;
        // A Tournament's later circuits must be shared too.
        settings
            .legs
            .iter()
            .all(|leg| half.shares(leg, &settings.mode, &settings.class).is_some())
            .then_some((half, circuit))
    }

    fn room_race(&self, room: &Room) -> Option<(Half, String)> {
        let owner = room.members.first()?.client;
        self.family_race(&room.settings, owner, Self::host_of(room), &room.mods)
    }

    /// [`Self::room_race`] as the room stands open to the family's other titles: every ship
    /// picked is one they all have, and a title with ships of its own has had its owner pick.
    pub(super) fn opened(&self, room: &Room) -> Option<(Half, String)> {
        let (half, circuit) = self.room_race(room)?;
        let flies = |team: &str| team.is_empty() || half.flies(team);
        let picked = room.members.first().is_some_and(|m| !m.team.is_empty());
        (room.members.iter().all(|m| flies(&m.team)) && (!half.is_guest() || picked))
            .then_some((half, circuit))
    }

    /// Whether `id` may sit in a room of `settings`, owned by `owner` and raced with `host`'s
    /// (`None`: the server's) edition and the server room's `mods`. `open` is whether the room
    /// takes in the family's other titles now.
    pub(super) fn seat_for(
        &self,
        id: ClientId,
        settings: &RoomSettings,
        host: Option<ClientId>,
        mods: &[oag_replay::RaceMod],
        open: bool,
    ) -> Seat {
        let title = &settings.title;
        let Some(person) = self.people.get(&id) else {
            return Seat::Mismatch(Compat::OtherTitle);
        };
        let server_lacks = host.is_none() && !self.server_holds_title(title);
        if let Some(edition) = person.titles.iter().find(|e| e.title == *title) {
            if let Some(other) = self.mismatch(id, title, host, mods) {
                return Seat::Mismatch(other);
            }
            // A server with no image of this title races it as its family's other one does.
            return if server_lacks && self.family_of(edition).is_empty() {
                Seat::Packs
            } else {
                Seat::Open
            };
        }
        let Some(kin) = self.declared(title).map(|half| half.play().family) else {
            return Seat::Mismatch(Compat::OtherTitle);
        };
        let Some(theirs) = person.titles.iter().find(|e| {
            self.declared(&e.title)
                .is_some_and(|half| half.play().family == kin)
        }) else {
            return Seat::Mismatch(Compat::OtherTitle);
        };
        if !open || self.config.not_offered.contains(&theirs.title) {
            return Seat::Mismatch(Compat::OtherTitle);
        }
        if self.family_of(theirs).is_empty() {
            return Seat::Packs;
        }
        // The room's build and, where the server holds their title, their pressing.
        let room = match host {
            Some(host) => self.edition_of(host, title),
            None => self.reference(title, None).or_else(|| self.server_of(kin)),
        };
        if room.is_some_and(|room| room.build != theirs.build) {
            return Seat::Mismatch(Compat::OtherVersion);
        }
        if host.is_none()
            && self
                .reference(&theirs.title, None)
                .is_some_and(|own| own.platform != theirs.platform)
        {
            return Seat::Mismatch(Compat::OtherContent);
        }
        Seat::Open
    }

    /// The title a server room of `title` can be made in: one the server has, or one its
    /// family's other title can race; and that `id` may make it.
    pub(super) fn vet_server_title(&self, id: ClientId, title: &str) -> Result<(), super::Fail> {
        let family = self.declared(title).map(|half| half.play().family);
        let held = self.server_holds_title(title);
        if !held && family.and_then(|family| self.server_of(family)).is_none() {
            return Err(refuse(
                Refusal::BadSettings,
                "this server does not race that title",
            ));
        }
        if self.edition_of(id, title).is_some() {
            // The title, pressing and build: what the person may bring is `choice`'s question.
            return if held && !self.can_race(id, title, None, &[]) {
                Err(self.content_refusal(id, title, None, &[]))
            } else {
                Ok(())
            };
        }
        // The owner of a room who runs the family's other title, changing its settings.
        match self.people.get(&id).filter(|p| {
            p.titles
                .iter()
                .any(|e| family.is_some_and(|family| self.family_of(e) == family))
        }) {
            Some(_) => Ok(()),
            None => Err(self.content_refusal(id, title, None, &[])),
        }
    }

    /// A server with no image of the room's title races it only as the family does.
    pub(super) fn vet_family_only(
        &self,
        id: ClientId,
        settings: &RoomSettings,
    ) -> Result<(), super::Fail> {
        if self.server_holds_title(&settings.title) {
            return Ok(());
        }
        let modded = self
            .people
            .get(&id)
            .is_some_and(|p| p.titles.iter().any(|e| !e.mods.is_empty()));
        if modded || self.family_race(settings, id, None, &[]).is_none() {
            return Err(refuse(Refusal::FamilyOnly, FAMILY_ONLY));
        }
        Ok(())
    }

    /// Why `team` cannot be `id`'s pick where their room takes in the family: everybody but an
    /// owner alone with their own title, on a server that holds it, flies a ship the family has.
    pub(super) fn family_refuses(&self, id: ClientId, team: &str) -> bool {
        let Some(room) = self.room_of(id).and_then(|room| self.room_index(room)) else {
            return false;
        };
        let room = &self.rooms[room];
        let Some((half, _)) = self.room_race(room) else {
            return false;
        };
        let title = &room.settings.title;
        let owner = room.members.first().is_some_and(|m| m.client == id);
        let others = room
            .members
            .iter()
            .any(|m| self.title_of(m.client, title) != Some(title.as_str()));
        // A title with no Tournament of its own runs one only as the family does, so its
        // owner is not alone with their own ships.
        let family_only = crate::series::mode(&room.settings.mode)
            == Some(oag_race::Mode::Tournament)
            && !self.runs_tournament(title);
        let alone =
            owner && !others && !family_only && (room.hosted || self.server_holds_title(title));
        !alone && !team.is_empty() && !half.flies(team)
    }

    /// Whether `room`'s owner pick of `team` is a family ship the server's list need not hold.
    pub(super) fn family_flies(&self, id: ClientId, team: &str) -> bool {
        self.room_of(id)
            .and_then(|room| self.room_index(room))
            .and_then(|room| self.room_race(&self.rooms[room]))
            .is_some_and(|(half, _)| half.flies(team))
    }

    /// The title whose image runs `room`'s race, and whether it seats another title than that
    /// one: then the family and its name for the circuit.
    pub(super) fn racing(&self, room: &Room) -> (String, Option<(&'static str, String)>) {
        let title = &room.settings.title;
        let race = self.room_race(room);
        let kin = self.declared(title).map(|half| half.play().family);
        let load = if room.hosted || self.server_holds_title(title) {
            title.clone()
        } else {
            kin.and_then(|family| self.server_of(family))
                .map_or_else(|| title.clone(), |e| e.title.clone())
        };
        let mixed = load != *title
            || room
                .members
                .iter()
                .any(|m| self.title_of(m.client, title).is_some_and(|t| t != load));
        let family = race
            .filter(|_| mixed)
            .map(|(half, circuit)| (half.play().family, circuit));
        (load, family)
    }
}
