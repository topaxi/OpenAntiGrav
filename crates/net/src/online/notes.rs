//! Every sentence a room's note can hold, and the reasons a person is sent out of a room for.
//! They travel as English; a client says the ones it knows in its player's language, matching
//! these (`docs/networking/online-lobby.md`, "Notes in the player's language").

use crate::ended;

pub const SETTINGS_CHANGED: &str = "the owner changed the settings";
pub const TOURNAMENT_OVER: &str = "the tournament is over";
pub const EVERY_PERSON_FINISHED: &str = "every person has finished";
pub const EVERY_PERSON_LEFT: &str = "every person has left";
pub const MAX_TICKS_REACHED: &str = "--max-ticks reached";
pub const RACE_ENDED: &str = "the race ended";
pub const LOBBY_STOPPED: &str = "the lobby stopped the race";
pub const START_SKIPPED: &str = "the start was skipped: the room was not ready";
pub const PICK_TAKEN_BACK: &str = "a pick was taken back";
pub const TOO_FEW_TO_START: &str = "too few people are left to start";
pub const ALREADY_STARTED: &str = "this game has already started";
pub const HOST_NOT_UP: &str = "the host did not bring the race up";
pub const HOSTED_TOO_LONG: &str = "the player-hosted race ran past its time limit";
/// What the room is told instead of a host's reason that names a path of its machine.
pub const HOST_RACE_ENDED: &str = "the host's race ended";
pub const REMOVED_YOU: &str = "the host removed you from this game";
/// What the lobby puts between a note and the names a rematch still waits for.
pub const REMATCH_WAIT: &str = " - rematch, ";

#[must_use]
pub fn joined(name: &str) -> String {
    format!("{name} joined")
}

#[must_use]
pub fn left(name: &str) -> String {
    format!("{name} left")
}

#[must_use]
pub fn new_host(left: &str, host: &str) -> String {
    format!("{left} left; {host} has been made host of this game")
}

#[must_use]
pub fn removed(name: &str) -> String {
    format!("{name} was removed by the host")
}

#[must_use]
pub fn wants_rematch(name: &str) -> String {
    format!("{name} wants to race again")
}

#[must_use]
pub fn next_race(leg: impl std::fmt::Display, of: impl std::fmt::Display) -> String {
    format!("race {leg} of {of} is next")
}

/// A note the Tournament ended on.
#[must_use]
pub fn tournament_over_after(note: &str) -> String {
    format!("{note}: {TOURNAMENT_OVER}")
}

#[must_use]
pub fn need_players(at_least: impl std::fmt::Display) -> String {
    format!("you cannot start this race until at least {at_least} players are in the lobby")
}

#[must_use]
pub fn waiting_for(names: &str) -> String {
    format!("waiting for: {names}")
}

#[must_use]
pub fn went_quiet(seconds: u64) -> String {
    format!("the race process went quiet for {seconds}s and was stopped")
}

#[must_use]
pub fn not_up(seconds: u64) -> String {
    format!("the race did not come up within {seconds}s")
}

/// A load nobody was left to finish.
#[must_use]
pub fn not_loaded_and_left() -> String {
    format!("{}; everybody has left", ended::NOT_LOADED)
}

#[must_use]
pub fn not_loaded_within(seconds: u64) -> String {
    format!("{} within {seconds}s", ended::NOT_LOADED)
}

#[must_use]
pub fn timed_out(seconds: u64, waiting_for: &str) -> String {
    format!("{} {seconds}s waiting for {waiting_for}", ended::TIMED_OUT)
}

/// Why the lobby closed a room whose host a report was proven against; `why` is one of the
/// three sentences below.
#[must_use]
pub fn closed_cheating(why: &str) -> String {
    format!("the lobby closed this game: its host was caught cheating ({why})")
}

/// Why the lobby closed a room whose host the ban list now names; `reason` is the ban's, the
/// operator's own words unless the lobby wrote it, with the time left.
#[must_use]
pub fn closed_may_not_host(reason: impl std::fmt::Display) -> String {
    format!("the lobby closed this game: its host may not host here ({reason})")
}

#[must_use]
pub fn state_mismatch(tick: usize, claimed: u64, own: u64) -> String {
    format!(
        "after tick {tick} the host claimed state {claimed:#018x}; its own inputs give {own:#018x}"
    )
}

#[must_use]
pub fn never_signed(seat: u8, tick: u32) -> String {
    format!("the host confirmed an input for seat {seat} at tick {tick} that the seat never signed")
}

#[must_use]
pub fn did_not_show(seat: u8, tick: u32, seconds: u64) -> String {
    format!("the host did not show seat {seat}'s signed input of tick {tick} within {seconds} s")
}

/// A ban the operator gave no reason for.
pub const BANNED_BY_OPERATOR: &str = "banned by the operator";
/// A strike line with no reason of its own.
pub const PROVEN_BY_LOBBY: &str = "proven by the lobby";

/// The reason of a ban the strikes brought about; `last` is the newest strike's.
#[must_use]
pub fn caught_in_races(races: usize, last: &str) -> String {
    format!("caught cheating in {races} races, each reported by another player (the last: {last})")
}
