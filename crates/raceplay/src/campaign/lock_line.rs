//! The one line a locked circuit shows: how to open it, in the player's language.
//! Numbers and names come from the disc's rows and string table.

use oag_tables::pure_campaign::MedalWanted;
use oag_tables::race_campaign::Medal;
use oag_ui::language::StringTable;

use crate::campaign::unlock::Lock;

/// Our own string ids, each with the English it falls back to.
const WORDS: [(&str, &str); 6] = [
    ("OAG_LOCK_POINTS", "EARN %d POINTS IN %s"),
    ("OAG_LOCK_GOLDS", "WIN %d GOLD MEDALS"),
    (
        "OAG_LOCK_TOURNAMENT",
        "WIN A MEDAL IN THE %s TOURNAMENT AT %s",
    ),
    ("OAG_LOCK_BRONZE", "WIN A MEDAL ON %s"),
    ("OAG_LOCK_SILVER", "WIN SILVER ON %s"),
    ("OAG_LOCK_GOLD", "WIN GOLD ON %s"),
];

/// `lock` as one line. A lock no line of ours names says the disc's own "Locked".
#[must_use]
pub fn lock_line(lock: &Lock, strings: &StringTable) -> String {
    let word = |index: usize| {
        let (id, fallback) = WORDS[index];
        strings.get_or_fallback(id, fallback).to_string()
    };
    let name = |id: &str| strings.get_or_fallback(id, id).to_uppercase();
    match lock {
        Lock::Points { grid, points } => {
            // The disc names `Grid0`, ..; a grid XML spells it `grid0`.
            let mut id = grid.clone();
            if let Some(first) = id.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            word(0)
                .replacen("%d", &points.to_string(), 1)
                .replacen("%s", &name(&id), 1)
        }
        Lock::Golds(golds) => word(1).replacen("%d", &golds.to_string(), 1),
        Lock::Tournament { tournament, class } => word(2)
            .replacen("%s", &name(tournament), 1)
            .replacen("%s", &name(class), 1),
        Lock::Circuit { track, medal } => {
            let index = match medal {
                MedalWanted::AtLeast(Medal::Silver) => 4,
                MedalWanted::AtLeast(Medal::Gold) => 5,
                MedalWanted::AtLeast(_) | MedalWanted::Any => 3,
            };
            word(index).replacen("%s", &name(track), 1)
        }
        Lock::Other => strings
            .get_or_fallback("RB_LOCKED", "LOCKED")
            .to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disc_names() -> StringTable {
        StringTable::from_xml(
            r#"<Strings><Entry ID="Grid0" String="Grid 1"/><Entry ID="Zone 1" String="Pro Tozo"/></Strings>"#,
        )
    }

    #[test]
    fn the_line_takes_its_numbers_and_names_from_the_lock() {
        let say = |lock| lock_line(&lock, &disc_names());
        let points = Lock::Points {
            grid: "grid0".into(),
            points: 12,
        };
        assert_eq!(say(points), "EARN 12 POINTS IN GRID 1");
        assert_eq!(say(Lock::Golds(25)), "WIN 25 GOLD MEDALS");
        let tournament = Lock::Tournament {
            tournament: "Alpha".into(),
            class: "Venom",
        };
        assert_eq!(
            say(tournament),
            "WIN A MEDAL IN THE ALPHA TOURNAMENT AT VENOM"
        );
        let zone = Lock::Circuit {
            track: "Zone 1".into(),
            medal: MedalWanted::AtLeast(Medal::Bronze),
        };
        assert_eq!(say(zone), "WIN A MEDAL ON PRO TOZO");
        assert_eq!(say(Lock::Other), "LOCKED");
    }
}
