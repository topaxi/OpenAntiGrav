//! What each person in a room has picked, and that they are ready to race it.

use super::{ClientId, Fail, Refusal, Rooms, Stage, refuse};
use crate::online::notes;
use crate::sentences;
use crate::wire::{Pick, can_fly, common_craft};

impl Rooms {
    /// What `id`'s machine says it can fly in the room of `index`.
    fn craft_of(&self, index: usize, id: ClientId) -> &[String] {
        let title = &self.rooms[index].settings.title;
        self.edition_of(id, title)
            .or_else(|| self.people.get(&id).and_then(|p| p.titles.first()))
            .map_or(&[], |edition| &edition.flies)
    }

    /// The craft every member of the room of `index` can fly.
    pub(super) fn room_craft(&self, index: usize) -> Vec<String> {
        common_craft(
            self.rooms[index]
                .members
                .iter()
                .map(|m| self.craft_of(index, m.client)),
        )
    }

    /// Whether `id` cannot fly what somebody in the room of `index` picked.
    pub(super) fn lacks_a_pick(&self, index: usize, id: ClientId) -> bool {
        let craft = self.craft_of(index, id);
        self.rooms[index]
            .members
            .iter()
            .any(|m| !can_fly(craft, &m.team))
    }

    /// A person's pick, ready or taken back.
    pub(super) fn ready(
        &mut self,
        id: ClientId,
        pick: Pick,
        ready: bool,
        assist: u8,
    ) -> Result<(), Fail> {
        let team = pick.team;
        let Some(room) = self.room_of(id) else {
            return Err(refuse(Refusal::NotInRoom, sentences::NOT_IN_A_ROOM));
        };
        let index = self
            .room_index(room)
            .ok_or_else(|| refuse(Refusal::NotInRoom, sentences::NO_ROOM))?;
        if ready && team.is_empty() {
            return Err(refuse(Refusal::NotReady, "pick a ship first"));
        }
        // A Tournament keeps the first leg's teams: a pick only says who is waiting.
        if self.in_tournament(index) && self.rooms[index].stage == Stage::Open {
            if let Some(member) = self.rooms[index]
                .members
                .iter_mut()
                .find(|m| m.client == id)
            {
                member.ready = ready;
            }
            self.push_room(index);
            self.next_leg_if_ready(index);
            return Ok(());
        }
        let title = self.rooms[index].settings.title.clone();
        self.vet_team(id, &title, team)?;
        match self.rooms[index].stage {
            Stage::Open => {}
            Stage::Queued | Stage::Countdown { .. } if !ready => {
                self.cancel_start(index, notes::PICK_TAKEN_BACK);
            }
            _ => return Err(refuse(Refusal::Started, "this game has already started")),
        }
        if let Some(member) = self.rooms[index]
            .members
            .iter_mut()
            .find(|m| m.client == id)
        {
            member.team = team.to_string();
            member.livery = pick.livery.to_string();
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
    pub(super) fn rematch(&mut self, id: ClientId) -> Result<(), Fail> {
        self.open_for_more()?;
        let Some(room) = self.room_of(id) else {
            return Err(refuse(Refusal::NotInRoom, sentences::NOT_IN_A_ROOM));
        };
        let index = self
            .room_index(room)
            .ok_or_else(|| refuse(Refusal::NotInRoom, sentences::NO_ROOM))?;
        let racing = self.rooms[index].stage == Stage::Racing;
        let owner = self.rooms[index].members.first().map(|m| m.client) == Some(id);
        let Some(member) = self.rooms[index]
            .members
            .iter_mut()
            .find(|m| m.client == id)
        else {
            return Err(refuse(Refusal::NotInRoom, sentences::NO_ROOM));
        };
        if member.team.is_empty() {
            return Err(refuse(Refusal::NotReady, "pick a ship first"));
        }
        if racing {
            member.again = true;
        } else {
            member.ready = true;
        }
        if owner && !self.in_tournament(index) {
            self.rooms[index].armed = true;
        }
        if !owner {
            let name = self.name(id).unwrap_or_default().to_string();
            self.rooms[index].note = notes::wants_rematch(&name);
        }
        self.push_room(index);
        self.try_rematch(index);
        self.next_leg_if_ready(index);
        Ok(())
    }
}
