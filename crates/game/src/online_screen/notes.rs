//! The lobby's room notes in the player's language. The lobby writes them in English; the
//! wordings listed here are said from the string table, any other stays the lobby's.

use oag_ui::language::StringTable;

/// What the lobby puts before the names a rematch still waits for.
const REMATCH_WAIT: &str = " - rematch, ";

/// The wordings that carry nothing of their own.
const FIXED: [(&str, &str); 6] = [
    ("the owner changed the settings", "OAG_ONLINE_NOTE_SETTINGS"),
    ("the tournament is over", "OAG_ONLINE_NOTE_TOURNAMENT_OVER"),
    ("every person has finished", "OAG_ONLINE_NOTE_ALL_FINISHED"),
    (
        "this server is closing: no new race can start",
        "OAG_ONLINE_CLOSING",
    ),
    (
        "the server could not run this race",
        "OAG_ONLINE_NOTE_RUN_FAILED",
    ),
    (
        "the start was skipped: the room was not ready",
        "OAG_ONLINE_NOTE_START_SKIPPED",
    ),
];

/// The wordings with names or numbers in them: the parts of the English between the values,
/// and the id whose `%s` slots take the values in the same order. The longer of two that
/// share an ending comes first.
const FILLED: [(&[&str], &str); 7] = [
    (
        &["", " left; ", " has been made host of this game"],
        "OAG_ONLINE_NOTE_NEW_HOST",
    ),
    (&["", " was removed by the host"], "OAG_ONLINE_NOTE_REMOVED"),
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
];

/// `note` in `strings`' language, upper case as the room draws it.
#[must_use]
pub fn line(note: &str, strings: &StringTable) -> String {
    said(note, strings)
        .unwrap_or_else(|| note.to_string())
        .to_uppercase()
}

fn said(note: &str, strings: &StringTable) -> Option<String> {
    if let Some((before, wait)) = note.split_once(REMATCH_WAIT) {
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
    if let Some(before) = note.strip_suffix(": the tournament is over") {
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
mod tests {
    use super::*;

    #[test]
    fn a_room_note_is_said_in_the_players_language() {
        let german = oag_ui::strings::project_table(Some("German"));
        let said = |note| line(note, &german);
        assert_eq!(said("ADA joined"), "ADA IST BEIGETRETEN");
        assert_eq!(
            said("ADA left; BO has been made host of this game"),
            "ADA IST GEGANGEN; BO IST JETZT HOST"
        );
        assert_eq!(said("race 2 of 3 is next"), "ALS NÄCHSTES RENNEN 2 VON 3");
        assert_eq!(
            said("every person has finished - rematch, waiting for: BO"),
            "ALLE SIND IM ZIEL - REVANCHE, WARTE AUF: BO"
        );
        assert_eq!(said("something new happened"), "SOMETHING NEW HAPPENED");
    }

    /// English reads as the lobby wrote it.
    #[test]
    fn a_room_note_in_english_is_the_lobbys_own_wording() {
        let english = oag_ui::strings::project_table(None);
        for note in [
            "ADA joined",
            "ADA left",
            "ADA left; BO has been made host of this game",
            "ADA was removed by the host",
            "the owner changed the settings",
            "race 2 of 3 is next",
            "race 1 of 3 done: the tournament is over",
            "every person has finished",
            "waiting for: ADA, BO",
            "you cannot start this race until at least 2 players are in the lobby",
        ] {
            assert_eq!(line(note, &english), note.to_uppercase());
        }
    }
}
