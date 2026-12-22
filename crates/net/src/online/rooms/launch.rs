//! The race a room's countdown ends in.

use crate::wire::RaceParams;
use crate::wire::online::MAX_PLAYERS;

use super::{ClientId, Launch, Rooms};

impl Rooms {
    pub(super) fn launch_for(&mut self, index: usize) -> Launch {
        self.launches += 1;
        let slot = self.slot_of(self.rooms[index].id);
        let room = &self.rooms[index];
        let (title, mixed) = self.racing(room);
        let mut seats: Vec<(ClientId, String)> = room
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
        let mut params = RaceParams {
            series: None,
            title: title.clone(),
            family: mixed
                .as_ref()
                .map_or_else(String::new, |(family, _)| (*family).to_string()),
            track: mixed.as_ref().map_or_else(
                || room.settings.track.clone(),
                |(_, circuit)| circuit.clone(),
            ),
            team: teams.first().cloned().unwrap_or_default(),
            teams,
            liveries: room.members.iter().map(|m| m.livery.clone()).collect(),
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
                    // Off in a mixed room, as on a LAN: the two titles' tables differ.
                    if room.settings.pilot_assist && mixed.is_none() {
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
            mods: if mixed.is_some() {
                Vec::new()
            } else {
                self.listed(&room.settings.title, Self::host_of(room), &room.mods)
                    .1
                    .to_vec()
            },
        };
        let (id, hosted) = (room.id, room.hosted);
        self.seat_leg(index, &mut seats, &mut params);
        Launch {
            room: id,
            params,
            seats,
            hosted,
            slot,
        }
    }
}
