//! Every sentence the lobby, a race server or a LAN host turns a person away with, as they
//! write it. A client says these in its player's language by matching the English
//! (`docs/networking/online-lobby.md`, "Notes in the player's language").

use std::fmt::Display;

pub const LIST_TOO_LARGE: &str = "your list of titles and mods is larger than this lobby takes";

pub const MODS_DIFFER_HOST: &str = "your mods differ from the host's, so the race would not match";

pub const MODS_DIFFER_SERVER: &str =
    "your mods differ from the server's, so the race would not match";

pub const PRESSING_HOST: &str = "you do not have this host's pressing of that title";

pub const PRESSING_SERVER: &str = "you do not have this server's pressing of that title";

#[must_use]
pub fn other_version_and_lacked(other: impl Display, lacked: impl Display) -> String {
    format!(
        "you have another version of the host's mods: {other}; you do not have the host's mods: {lacked}"
    )
}

#[must_use]
pub fn other_version(names: impl Display) -> String {
    format!("you have another version of the host's mods: {names}")
}

#[must_use]
pub fn lacked_mods(names: impl Display) -> String {
    format!("you do not have the host's mods: {names}")
}

pub const NOT_IN_A_ROOM: &str = "you are not in a room";

pub const NO_ROOM: &str = "no room";

pub const LEAVE_FIRST: &str = "leave your room first";

pub const UNKNOWN_CIRCUIT: &str = "unknown circuit";

pub const UNKNOWN_CLASS: &str = "unknown speed class";

pub const UNKNOWN_MODE: &str = "unknown race mode";

pub const SINGLE_PLAYER_MODE: &str = "a single-player race mode";

pub const UNKNOWN_ELIMINATOR_RULES: &str = "unknown Eliminator rules";

pub const UNKNOWN_TEAM: &str = "unknown team";

pub const CANNOT_SEND_THAT: &str = "a client cannot send that message";

pub const TITLE_NOT_SAID: &str = "you cannot host a title you did not say you have";

pub const TITLE_NOT_RACED: &str = "this server does not race that title";

pub const MOD_LIST_UNREADABLE: &str = "your list of race mods is not one this lobby can read";

pub const TOURNAMENT_CIRCUITS: &str = "a tournament needs two to eight circuits";

pub const TOO_MANY_JOINING: &str = "too many people are joining: try again in a moment";

#[must_use]
pub fn host_ask_interval(seconds: impl Display) -> String {
    format!("one hosting request every {seconds} s")
}

pub const CHECKING_YOUR_PORT: &str = "already checking your port";

pub const OFFER_UNSIGNED: &str = "the hosting offer is not signed for this lobby and session";

#[must_use]
pub fn may_not_host(why: impl Display) -> String {
    format!("you may not host on this lobby: {why}")
}

#[must_use]
pub fn may_not_use(why: impl Display) -> String {
    format!("you may not use this lobby: {why}")
}

#[must_use]
pub fn hosted_games_full(most: impl Display) -> String {
    format!("this lobby lists {most} player-hosted games already")
}

#[must_use]
pub fn hosted_from_address(most: impl Display) -> String {
    format!("{most} games are hosted from your address already")
}

pub const CHECKING_OTHERS: &str = "the lobby is checking other hosts: try again in a moment";

pub const CHECK_FAILED: &str = "the lobby could not check your port";

#[must_use]
pub fn connections_held(most: impl Display) -> String {
    format!("this lobby holds {most} connections already")
}

#[must_use]
pub fn connections_from_address(most: impl Display) -> String {
    format!("{most} connections from your address already")
}

pub const EXPECTED_LOBBY_HELLO: &str = "expected a lobby hello";

pub const THIS_IS_THE_LOBBY: &str = "this is the online lobby, not a race: connect with --online (the lobby hands you the race's address)";

#[must_use]
pub fn report_refused(why: impl Display) -> String {
    format!("your report was refused: {why}")
}

pub const NO_HOSTED_RACE: &str = "no player-hosted race";

pub const RACE_LONG_OVER: &str = "the race is long over";

pub const NO_SEAT_IN_IT: &str = "you had no seat in it";

pub const HOSTS_OWN_SEAT: &str = "the host's own seat";

pub const ONE_REPORT: &str = "one report a race";

pub const OTHER_REPORTS: &str = "the lobby is receiving other reports: try later";

#[must_use]
pub fn too_many_parts(parts: impl Display) -> String {
    format!("{parts} parts is more than the race can have run")
}

pub const NO_REPORT_PART: &str = "a part of no report";

pub const PARTS_OUT_OF_ORDER: &str = "parts out of order";

pub const LONGER_THAN_THE_RACE: &str = "longer than the race can have run";

pub const JUDGING_OTHERS: &str = "the lobby is judging other reports: try later";

pub const CHECKPOINT_UNSIGNED: &str = "the checkpoint is not signed by the host for this race";

pub const RECORDS_END_EARLY: &str = "the records do not end at the checkpoint";

pub const RECORDS_UNSIGNED: &str = "the records are not the ones the host signed";

pub const INPUT_IS_A_REPEAT: &str = "the input is a repeat of the tick before";

pub const HOST_LACKS_SHIP: &str = "the host does not have your ship";

#[must_use]
pub fn other_title(server: impl Display, mine: impl Display) -> String {
    format!("the server races {server} and this source is {mine}")
}

#[must_use]
pub fn host_protocol(theirs: impl Display, yours: impl Display) -> String {
    format!("this host speaks protocol {theirs}, you speak {yours}")
}

#[must_use]
pub fn server_protocol(theirs: impl Display, yours: impl Display) -> String {
    format!("this server speaks protocol {theirs}, you speak {yours}")
}

#[must_use]
pub fn expected_hello(got: impl Display) -> String {
    format!("expected a hello, got {got}")
}

pub const HOST_STARTED: &str = "the host started the race";

pub const RACE_STARTED: &str = "the race has started";

#[must_use]
pub fn start_state_differs(yours: impl Display, server: impl Display) -> String {
    format!(
        "your race starts at state {yours} and the server's at {server}: different content or options"
    )
}

pub const NOT_NAMED: &str =
    "this race seats the people its lobby named; your seat token is not one of them";

pub const EVERY_SEAT_TAKEN: &str = "every seat is taken";

pub const TOURNAMENT_ONLY: &str = "the host is running a tournament: its people only";

#[must_use]
pub fn could_not_load(why: impl Display) -> String {
    format!("the host could not load the race: {why}")
}

#[must_use]
pub fn refused(why: impl Display) -> String {
    format!("refused: {why}")
}

#[must_use]
pub fn server_ended(why: impl Display) -> String {
    format!("the server ended the race: {why}")
}

#[must_use]
pub fn connection_closed(why: impl Display) -> String {
    format!("the connection closed: {why}")
}

pub const THREAD_STOPPED: &str = "the connection thread stopped";

#[must_use]
pub fn mods_refused(why: impl Display) -> String {
    format!("the host's mods are refused: {why}")
}

#[must_use]
pub fn host_went_away(why: impl Display) -> String {
    format!("the host went away: {why}")
}

pub const HOST_STOPPED_SENDING: &str = "the host stopped sending";

pub const NOT_AN_ANSWER: &str = "not an answer to what was asked";

pub const NOT_AN_OFFER: &str = "not an offer";

pub const UNASKED_MOD: &str = "it offers a mod that was not asked for";

pub const MOD_TOO_LARGE: &str = "a mod is too large";

pub const MOD_LEFT_OUT: &str = "it leaves out a mod that was asked for";

pub const MODS_TOO_LARGE: &str = "the mods are too large";

pub const WRONG_PACKAGE: &str = "not the package asked for";

pub const PACKAGE_OUT_OF_ORDER: &str = "the package came out of order";

pub const PACKAGE_TOO_LONG: &str = "the package is longer than offered";

pub const NOT_OFFERED_MOD: &str = "it was not offered";

pub const OTHER_BYTES: &str = "the bytes are not the ones offered";

pub const OTHER_FILES: &str = "its files are not the ones the host races";

pub const NOT_AS_SAID: &str = "it is not what the host said it was";

pub const NOT_SENDABLE: &str = "it is not one a host may send";

pub const NOT_NETWORK: &str = "it changes no network race";

pub const NEEDS_OTHER_GAME: &str = "it needs another version of the game";

pub const SOMEONES_SHIP_LACKED: &str = "someone picked a ship you don't have";

#[must_use]
pub fn lacks_your_ship(name: impl Display) -> String {
    format!("{name} doesn't have your ship")
}
