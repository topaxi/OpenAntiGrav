use oag_net::ended::{HOST_STOPPED, IDLE, PLAYER_HOST_LEFT};
use oag_net::online::notes as sent;
use oag_net::online::rooms::{HOST_LEFT, RACE_FAILED, closing::CLOSING};

mod every_refusal;

use super::*;

/// Every sentence a room's note can hold, built as the server builds it.
fn every_note() -> Vec<String> {
    let fixed = [
        sent::SETTINGS_CHANGED,
        sent::TOURNAMENT_OVER,
        sent::EVERY_PERSON_FINISHED,
        sent::EVERY_PERSON_LEFT,
        sent::MAX_TICKS_REACHED,
        sent::RACE_ENDED,
        IDLE,
        CLOSING,
        RACE_FAILED,
        sent::LOBBY_STOPPED,
        HOST_STOPPED,
        PLAYER_HOST_LEFT,
        HOST_LEFT,
        sent::START_SKIPPED,
        sent::PICK_TAKEN_BACK,
        sent::TOO_FEW_TO_START,
        sent::ALREADY_STARTED,
        sent::HOST_NOT_UP,
        sent::HOSTED_TOO_LONG,
        sent::HOST_RACE_ENDED,
        sent::REMOVED_YOU,
    ];
    let filled = [
        sent::joined("ADA"),
        sent::left("ADA"),
        sent::new_host("ADA", "BO"),
        sent::removed("ADA"),
        sent::wants_rematch("ADA"),
        sent::next_race(2, 3),
        sent::need_players(2),
        sent::waiting_for("ADA, BO"),
        sent::went_quiet(30),
        sent::not_up(120),
        sent::not_loaded_and_left(),
        sent::not_loaded_within(60),
        sent::timed_out(60, "ADA, BO"),
        sent::tournament_over_after(sent::RACE_ENDED),
        format!("{IDLE}{}{}", sent::REMATCH_WAIT, sent::waiting_for("BO")),
    ];
    fixed
        .iter()
        .map(|s| (*s).to_string())
        .chain(filled)
        .collect()
}

/// A sentence the server writes and this table does not know stays English, and this fails.
#[test]
fn every_note_the_server_writes_is_said_in_each_language() {
    for language in ["German", "French", "PortugueseBR"] {
        let strings = oag_ui::strings::project_table(Some(language));
        for note in every_note() {
            let said = line(&note, &strings);
            assert_ne!(said, note.to_uppercase(), "{language}: {note}");
            assert!(!said.contains("%S"), "{language}: {said}");
            // Names and numbers are carried over.
            for value in ["ADA", "BO", "30", "120", "60"] {
                if note
                    .split([' ', ',', ':'])
                    .any(|word| word.trim_end_matches('s') == value)
                {
                    assert!(
                        said.contains(value),
                        "{language}: {note} lost {value}: {said}"
                    );
                }
            }
        }
    }
}

/// English reads as the lobby wrote it.
#[test]
fn a_room_note_in_english_is_the_lobbys_own_wording() {
    let english = oag_ui::strings::project_table(None);
    for note in every_note() {
        assert_eq!(line(&note, &english), note.to_uppercase());
    }
}

#[test]
fn a_room_note_is_said_in_the_players_language() {
    let german = oag_ui::strings::project_table(Some("German"));
    let said = |note: &str| line(note, &german);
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
    assert_eq!(said("ADA wants to race again"), "ADA WILL NOCHMAL FAHREN");
    assert_eq!(said("every person has left"), "ALLE SIND GEGANGEN");
    assert_eq!(said("something new happened"), "SOMETHING NEW HAPPENED");
}

/// The two reasons the lobby closes a player-hosted room with reach the person it sends out,
/// the lobby's own words inside them translated too.
#[test]
fn why_the_lobby_closed_a_room_is_said_in_each_language() {
    let whys = [
        sent::state_mismatch(180, 1, 2),
        sent::never_signed(1, 40),
        sent::did_not_show(1, 40, 10),
        sent::PROVEN_BY_LOBBY.to_string(),
    ];
    let reasons = [
        sent::BANNED_BY_OPERATOR.to_string(),
        format!("{} (2 h left)", sent::BANNED_BY_OPERATOR),
        format!("{} (3 min left)", sent::caught_in_races(3, &whys[2])),
    ];
    for language in ["German", "French", "PortugueseBR"] {
        let strings = oag_ui::strings::project_table(Some(language));
        let closing = whys
            .iter()
            .map(|why| (sent::closed_cheating(why), why.clone()))
            .chain(
                reasons
                    .iter()
                    .map(|why| (sent::closed_may_not_host(why), why.clone())),
            );
        for (sent, inner) in closing {
            let said = reason(&sent, &strings).unwrap_or_else(|| panic!("{language}: {sent}"));
            for english in [
                "THE LOBBY CLOSED",
                &inner.to_uppercase(),
                "BANNED BY",
                "CAUGHT CHEATING",
                "THE HOST CLAIMED",
                "NEVER SIGNED",
                "DID NOT SHOW",
                "PROVEN BY",
                " LEFT)",
            ] {
                assert!(
                    !said.contains(english),
                    "{language}: {said} holds {english}"
                );
            }
        }
        // An operator's own reason stays as written inside the translated sentence.
        let own = sent::closed_may_not_host("Ruined the league night (1 d left)");
        let said = reason(&own, &strings).expect("said");
        assert!(said.contains("RUINED THE LEAGUE NIGHT"), "{said}");
        assert!(!said.contains("LOBBY CLOSED"), "{said}");
    }
}

/// A value goes into its place in English too.
#[test]
fn every_refusal_is_filled_in_english() {
    let strings = oag_ui::strings::project_table(None);
    for sentence in every_refusal::every_refusal() {
        let said = line(&sentence, &strings);
        assert!(!said.contains("%S"), "{said}");
    }
}

/// A refusal the lobby, a race server or a LAN host writes and these tables do not know stays
/// English, and this fails.
#[test]
fn every_refusal_is_said_in_each_language() {
    for language in ["German", "French", "PortugueseBR"] {
        let strings = oag_ui::strings::project_table(Some(language));
        for sentence in every_refusal::every_refusal() {
            let said = said(&sentence, &strings)
                .unwrap_or_else(|| panic!("{language}: no line for {sentence}"));
            assert!(
                !said.contains("%S") && !said.contains("%s"),
                "{language}: {said}"
            );
            assert_ne!(
                said.to_uppercase(),
                sentence.to_uppercase(),
                "{language}: {sentence}"
            );
            for value in ["ADA", "BO"] {
                if sentence.contains(value) {
                    assert!(said.to_uppercase().contains(value), "{language}: {said}");
                }
            }
        }
    }
}
