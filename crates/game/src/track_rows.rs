//! The RACE page's TRACK row: the circuits a source offers, each marked with the reason where the
//! title's race box refuses it in the race the page is set to.

use oag_raceplay::catalogue::Track;
use oag_ui::language::StringTable;
use oag_ui::menu::Choice;

use oag_raceplay::campaign::unlock::Raced;

/// `tracks` under their names, a circuit `title` refuses for `raced`
/// ([`oag_title::race::ClassRule`]) kept in the list as unusable, with its reason.
#[must_use]
pub fn choices<'a>(
    title: &oag_title::Title,
    tracks: impl IntoIterator<Item = (&'a Track, String)>,
    raced: Raced<'_>,
    strings: &StringTable,
) -> Vec<Choice> {
    (tracks.into_iter())
        .map(|(track, name)| {
            let choice = Choice::labelled(&track.id, name);
            let rule = (title.race)
                .class_refusal(&track.location, raced.mode.name(), raced.class)
                .filter(|rule| !rule.row_reason.is_empty());
            match rule {
                Some(rule) => choice.unusable(strings.get(rule.row_reason).unwrap_or_default()),
                None => choice,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_race::Mode;

    fn track(id: &str, location: &str) -> Track {
        Track {
            id: id.to_string(),
            location: location.to_string(),
            reversed: false,
            available_in_zone: false,
            unlock_grid: None,
            sound_register: None,
            string_id: None,
            model_pose: None,
            foreign: None,
            kind: None,
        }
    }

    /// 2048's Sol is unusable in the three slow classes with words under it, free in PHANTOM and
    /// in Zone; its neighbour is free throughout, and so is Omega's own Sol, whose Track Select
    /// says it.
    #[test]
    fn sol_alone_is_marked_in_the_slow_classes() {
        let strings = StringTable::from_xml(
            r#"<Strings><Entry ID="OAG_RACE_SOL_CLASS" String="why"/></Strings>"#,
        );
        let marked = |title, location: &str, mode, class| {
            let rows = [
                track("sol", location),
                track("altima", r"Data\art\published\environments\altima"),
            ];
            let named = rows.iter().map(|row| (row, row.id.to_uppercase()));
            let rows = choices(title, named, Raced { mode, class }, &strings);
            assert_eq!(rows.len(), 2, "no circuit leaves the list");
            assert_eq!(rows[1].unavailable, None);
            rows[0].unavailable.clone()
        };
        let sol = r"Data\art\published\environments\sol";
        let reason = Some("why".to_string());
        for class in ["venom", "flash", "RAPIER"] {
            for mode in [Mode::SingleRace, Mode::TimeTrial, Mode::Tournament] {
                assert_eq!(marked(oag_2048::TITLE, sol, mode, class), reason);
            }
            assert_eq!(marked(oag_2048::TITLE, sol, Mode::Zone, class), None);
        }
        assert_eq!(
            marked(oag_2048::TITLE, sol, Mode::SingleRace, "phantom"),
            None
        );
        let omegas = r"Data\environments2048\sol";
        assert_eq!(
            marked(oag_omega::TITLE, omegas, Mode::SingleRace, "venom"),
            None
        );
    }
}
