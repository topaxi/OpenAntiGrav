//! The lobby's room notes in the player's language. The lobby writes them in English
//! (`oag_net::online::notes`); the ones listed here are said from the string table, any other
//! stays the lobby's.

use oag_net::ended::IDLE;
use oag_net::online::notes as sent;
use oag_net::online::rooms::{HOST_LEFT, HOST_LEFT_RACING, RACE_FAILED, closing::CLOSING};
use oag_ui::language::StringTable;

/// The sentences that carry nothing of their own.
const FIXED: [(&str, &str); 22] = [
    (sent::SETTINGS_CHANGED, "OAG_ONLINE_NOTE_SETTINGS"),
    (sent::TOURNAMENT_OVER, "OAG_ONLINE_NOTE_TOURNAMENT_OVER"),
    (sent::EVERY_PERSON_FINISHED, "OAG_ONLINE_NOTE_ALL_FINISHED"),
    (sent::EVERY_PERSON_LEFT, "OAG_ONLINE_NOTE_ALL_LEFT"),
    (sent::MAX_TICKS_REACHED, "OAG_ONLINE_NOTE_MAX_TICKS"),
    (sent::RACE_ENDED, "OAG_ONLINE_NOTE_RACE_ENDED"),
    (IDLE, "OAG_NET_ENDED_EARLY"),
    (CLOSING, "OAG_ONLINE_CLOSING"),
    (RACE_FAILED, "OAG_ONLINE_NOTE_RUN_FAILED"),
    (sent::LOBBY_STOPPED, "OAG_ONLINE_NOTE_LOBBY_STOPPED"),
    (oag_net::ended::HOST_STOPPED, "OAG_ONLINE_NOTE_HOST_STOPPED"),
    (sent::START_SKIPPED, "OAG_ONLINE_NOTE_START_SKIPPED"),
    (sent::PICK_TAKEN_BACK, "OAG_ONLINE_NOTE_PICK_BACK"),
    (sent::TOO_FEW_TO_START, "OAG_ONLINE_NOTE_TOO_FEW"),
    (sent::ALREADY_STARTED, "OAG_ONLINE_GAME_STARTED"),
    (sent::HOST_NOT_UP, "OAG_ONLINE_NOTE_HOST_NOT_UP"),
    (sent::HOSTED_TOO_LONG, "OAG_ONLINE_NOTE_HOSTED_TOO_LONG"),
    (sent::HOST_RACE_ENDED, "OAG_ONLINE_NOTE_HOST_RACE_ENDED"),
    (sent::REMOVED_YOU, "OAG_ONLINE_KICKED"),
    (HOST_LEFT, "OAG_ONLINE_NOTE_HOST_CLOSED"),
    (HOST_LEFT_RACING, "OAG_ONLINE_NOTE_HOST_LEFT_RACING"),
    (
        "everyone connected but not everyone loaded; everybody has left",
        "OAG_ONLINE_NOTE_NOT_LOADED_LEFT",
    ),
];

/// The sentences with names or numbers in them: the parts of the English between the values,
/// and the id whose `%s` slots take the values in the same order. The longer of two that
/// share an ending comes first.
const FILLED: [(&[&str], &str); 12] = [
    (
        &["", " left; ", " has been made host of this game"],
        "OAG_ONLINE_NOTE_NEW_HOST",
    ),
    (&["", " was removed by the host"], "OAG_ONLINE_NOTE_REMOVED"),
    (
        &["", " wants to race again"],
        "OAG_ONLINE_NOTE_WANTS_REMATCH",
    ),
    (&["", " joined"], "OAG_ONLINE_NOTE_JOINED"),
    (&["", " left"], "OAG_ONLINE_NOTE_LEFT"),
    (&["race ", " of ", " is next"], "OAG_ONLINE_NOTE_NEXT_RACE"),
    (
        &[
            "you cannot start this race until at least ",
            " players are in the lobby",
        ],
        "OAG_ONLINE_NOTE_NEED_PLAYERS",
    ),
    (&["waiting for: ", ""], "OAG_ONLINE_WAITING_FOR"),
    (
        &["the race process went quiet for ", "s and was stopped"],
        "OAG_ONLINE_NOTE_QUIET",
    ),
    (
        &["the race did not come up within ", "s"],
        "OAG_ONLINE_NOTE_NOT_UP",
    ),
    (
        &["everyone connected but not everyone loaded within ", "s"],
        "OAG_ONLINE_NOTE_NOT_LOADED",
    ),
    (
        &["timed out after ", "s waiting for ", ""],
        "OAG_ONLINE_NOTE_TIMED_OUT",
    ),
];

/// A reason the lobby gives for sending a person out of a room, in `strings`' language and
/// upper case; `None` for one with no line here.
#[must_use]
pub fn reason(why: &str, strings: &StringTable) -> Option<String> {
    [HOST_LEFT, HOST_LEFT_RACING, sent::REMOVED_YOU]
        .contains(&why)
        .then(|| line(why, strings))
}

/// `note` in `strings`' language, upper case as the room draws it.
#[must_use]
pub fn line(note: &str, strings: &StringTable) -> String {
    said(note, strings)
        .unwrap_or_else(|| note.to_string())
        .to_uppercase()
}

fn said(note: &str, strings: &StringTable) -> Option<String> {
    if let Some((before, wait)) = note.split_once(sent::REMATCH_WAIT) {
        let rematch = strings.get("OAG_ONLINE_NOTE_REMATCH")?;
        return Some(format!(
            "{} - {rematch}, {}",
            line(before, strings),
            line(wait, strings)
        ));
    }
    if let Some((_, id)) = FIXED.iter().find(|(english, _)| *english == note) {
        return strings.get(id).map(str::to_string);
    }
    let over_suffix = format!(": {}", sent::TOURNAMENT_OVER);
    if let Some(before) = note.strip_suffix(&over_suffix) {
        let over = strings.get("OAG_ONLINE_NOTE_TOURNAMENT_OVER")?;
        return Some(format!("{}: {over}", line(before, strings)));
    }
    let (id, values) = FILLED
        .iter()
        .find_map(|(parts, id)| Some((id, values(note, parts)?)))?;
    let template = strings.get(id)?;
    // `OAG_ONLINE_WAITING_FOR` ends at its colon and takes the names after it.
    let mut pieces = template.split("%s");
    let mut out = pieces.next()?.to_string();
    let mut values = values.into_iter();
    for piece in pieces {
        out.push_str(values.next()?);
        out.push_str(piece);
    }
    for value in values {
        out.push(' ');
        out.push_str(value);
    }
    Some(out)
}

/// The values of `note` between `parts`, or `None` when it is not worded so. A last part of
/// `""` takes the rest.
fn values<'a>(note: &'a str, parts: &[&str]) -> Option<Vec<&'a str>> {
    let (first, rest) = parts.split_first()?;
    let mut left = note.strip_prefix(first)?;
    let mut out = Vec::new();
    for (i, part) in rest.iter().enumerate() {
        let last = i + 1 == rest.len();
        let (value, after) = if part.is_empty() {
            (left, "")
        } else if last {
            (left.strip_suffix(part)?, "")
        } else {
            left.split_once(part)?
        };
        if value.is_empty() {
            return None;
        }
        out.push(value);
        left = after;
    }
    Some(out)
}

#[cfg(test)]
mod tests;
