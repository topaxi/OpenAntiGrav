//! A room's Tournament between its legs: the entrants as the first leg seated them, the
//! totals, and the start of each later leg. Each leg is an ordinary launch
//! ([`crate::series`]).
//!
//! Chosen, not measured (`docs/networking/tournament.md`): a later leg starts when every
//! member has asked for it, or [`BETWEEN_LEGS_MS`] after the leg before; it needs no START,
//! no new pick and no minimum of people; nobody joins and nothing is edited until the last
//! leg is over; a member who leaves keeps their slot, raced by our AI.

use crate::series::{Tournament, seat_is};
use crate::wire::online::MAX_PLAYERS;
use crate::wire::{RaceParams, board::Board};

use super::{ClientId, Rooms, Stage};

/// How long after a leg's results the next starts for those who have not asked. Chosen.
pub const BETWEEN_LEGS_MS: u64 = 45_000;

/// Who a seat of the first leg was.
#[derive(Debug, Clone)]
struct Entrant {
    /// `None` once they have left the room.
    client: Option<ClientId>,
    name: String,
    team: String,
    livery: String,
    assist: u8,
}

#[derive(Debug, Clone)]
pub(super) struct RoomTournament {
    state: Tournament,
    entrants: Vec<Entrant>,
    /// The family and the title the first leg loaded on, which every later leg keeps: a member
    /// of another title leaving must not turn the room back into one title's.
    family: String,
    title: String,
    /// When the next leg starts by itself; `None` while a leg is queued or raced.
    next_at: Option<u64>,
}

impl RoomTournament {
    fn absent(&self) -> u8 {
        self.entrants
            .iter()
            .enumerate()
            .take(8)
            .filter(|(_, entrant)| entrant.client.is_none())
            .fold(0, |mask, (slot, _)| mask | 1 << slot)
    }
}

impl Rooms {
    /// Whether the room holds a Tournament under way.
    pub(super) fn in_tournament(&self, index: usize) -> bool {
        self.rooms[index].tournament.is_some()
    }

    /// The family and its name for the circuit of the leg now raced or waited for, in a mixed
    /// Tournament under way.
    pub(super) fn leg_family(&self, index: usize) -> Option<(String, String)> {
        let tournament = self.rooms[index].tournament.as_ref()?;
        (!tournament.family.is_empty()).then(|| {
            (
                tournament.family.clone(),
                tournament.state.track().to_string(),
            )
        })
    }

    /// What [`Snapshot::leg`](crate::wire::online::Snapshot::leg) says of the room.
    pub(super) fn leg_shown(&self, index: usize) -> u8 {
        self.rooms[index]
            .tournament
            .as_ref()
            .map_or(0, |t| u8::try_from(t.state.leg_of().0).unwrap_or(u8::MAX))
    }

    /// Puts the Tournament's leg on a launch: the first leg freezes who sits where, a later one
    /// seats those entrants again whoever is still in the room.
    pub(super) fn seat_leg(
        &mut self,
        index: usize,
        seats: &mut Vec<(ClientId, String)>,
        params: &mut RaceParams,
    ) {
        if crate::series::mode(&params.mode) != Some(oag_race::Mode::Tournament) {
            return;
        }
        let half = self.declared(&self.rooms[index].settings.title);
        let room = &mut self.rooms[index];
        let tournament = room.tournament.get_or_insert_with(|| {
            let mut legs = vec![params.track.clone()];
            // A mixed room names its circuits as the family does, later ones included.
            let shared = half.filter(|_| !params.family.is_empty());
            legs.extend(room.settings.legs.iter().map(|leg| match shared {
                Some(half) => half.play().shared_name(leg).unwrap_or_else(|| leg.clone()),
                None => leg.clone(),
            }));
            Box::new(RoomTournament {
                state: Tournament::new(legs, params.seed),
                entrants: seats
                    .iter()
                    .zip(&room.members)
                    .map(|((client, name), member)| Entrant {
                        client: Some(*client),
                        name: name.clone(),
                        team: member.team.clone(),
                        livery: member.livery.clone(),
                        assist: 0,
                    })
                    .collect(),
                family: params.family.clone(),
                title: params.title.clone(),
                next_at: None,
            })
        });
        // The first leg's assists are read off the params, in seat order.
        if tournament.state.leg_of().0 == 1 {
            for (entrant, assist) in tournament.entrants.iter_mut().zip(&params.assists) {
                entrant.assist = *assist;
            }
        }
        let absent = tournament.absent();
        *seats = tournament
            .entrants
            .iter()
            .enumerate()
            .map(|(slot, entrant)| match entrant.client {
                Some(client) if !seat_is(absent, slot) => (client, entrant.name.clone()),
                _ => (ClientId::MAX, String::new()),
            })
            .collect();
        params.track = tournament.state.track().to_string();
        params.family.clone_from(&tournament.family);
        params.title.clone_from(&tournament.title);
        if !params.family.is_empty() {
            params.mods.clear();
        }
        params.teams = tournament.entrants.iter().map(|e| e.team.clone()).collect();
        params.team = params.teams.first().cloned().unwrap_or_default();
        params.liveries = tournament
            .entrants
            .iter()
            .map(|e| e.livery.clone())
            .collect();
        params.assists = tournament.entrants.iter().map(|e| e.assist).collect();
        params.people = u8::try_from(seats.len()).unwrap_or(MAX_PLAYERS);
        params.series = Some(tournament.state.series(absent));
    }

    /// The seed drawn for `room`'s launch: every leg of its Tournament draws its field from
    /// the first's.
    pub fn drawn(&mut self, room: u32, params: &mut RaceParams) {
        let Some(series) = &mut params.series else {
            return;
        };
        let Some(index) = self.room_index(room) else {
            return;
        };
        let Some(tournament) = &mut self.rooms[index].tournament else {
            return;
        };
        if series.leg == 0 {
            tournament.state.set_roster_seed(params.seed);
            series.roster_seed = params.seed;
        }
    }

    /// Folds the leg just raced. `true` when another follows: the room waits for it. A leg
    /// with no result, or the last one, ends the Tournament.
    pub(super) fn end_leg(&mut self, index: usize, board: &Board) -> bool {
        let now = self.now;
        let room = &mut self.rooms[index];
        let Some(tournament) = &mut room.tournament else {
            return false;
        };
        if board.is_empty() {
            room.tournament = None;
            room.note = format!("{}: the tournament is over", room.note);
            return false;
        }
        if !tournament.state.record(board) {
            room.tournament = None;
            room.note = "the tournament is over".to_string();
            return false;
        }
        tournament.next_at = Some(now + BETWEEN_LEGS_MS);
        let (leg, count) = tournament.state.leg_of();
        room.note = format!("race {leg} of {count} is next");
        room.armed = false;
        for member in &mut room.members {
            member.ready = member.again;
            member.again = false;
        }
        true
    }

    /// A leg that was queued or counting down and was called off waits its turn again: a
    /// Tournament has no START to press.
    pub(super) fn await_leg_again(&mut self, index: usize) {
        let now = self.now;
        if let Some(tournament) = &mut self.rooms[index].tournament {
            tournament.next_at.get_or_insert(now + BETWEEN_LEGS_MS);
        }
    }

    /// Marks the person gone from the Tournament: their slot stays, flown by our AI.
    pub(super) fn leave_tournament(&mut self, index: usize, id: ClientId) {
        if let Some(tournament) = &mut self.rooms[index].tournament {
            for entrant in &mut tournament.entrants {
                if entrant.client == Some(id) {
                    entrant.client = None;
                }
            }
        }
    }

    /// Starts the next leg once everyone still in the room has asked for it.
    pub(super) fn next_leg_if_ready(&mut self, index: usize) {
        let room = &self.rooms[index];
        let waiting = room
            .tournament
            .as_ref()
            .is_some_and(|t| t.next_at.is_some());
        if waiting && room.stage == Stage::Open && room.members.iter().all(|m| m.ready) {
            self.start_leg(index);
        }
    }

    /// Starts every next leg whose wait is over.
    pub(super) fn start_due_legs(&mut self) {
        let due: Vec<u32> = self
            .rooms
            .iter()
            .filter(|room| room.stage == Stage::Open && !room.members.is_empty())
            .filter(|room| {
                room.tournament
                    .as_ref()
                    .and_then(|t| t.next_at)
                    .is_some_and(|at| self.now >= at)
            })
            .map(|room| room.id)
            .collect();
        for id in due {
            if let Some(index) = self.room_index(id) {
                self.start_leg(index);
            }
        }
    }

    fn start_leg(&mut self, index: usize) {
        if self.closing {
            return;
        }
        let countdown = u64::from(self.config.countdown_ms);
        let now = self.now;
        let room = &mut self.rooms[index];
        if let Some(tournament) = &mut room.tournament {
            tournament.next_at = None;
        }
        for member in &mut room.members {
            member.ready = true;
        }
        room.note = String::new();
        let id = room.id;
        if room.hosted {
            room.stage = Stage::Countdown {
                until: now + countdown,
                shown: u32::MAX,
            };
            self.push_room(index);
        } else {
            room.stage = Stage::Queued;
            self.queue.push_back(id);
            self.push_queue();
        }
    }
}
