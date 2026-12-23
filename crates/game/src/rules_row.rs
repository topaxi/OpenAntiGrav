//! What the RACE page's `RULES` row offers: the Eliminator rule sets the booted title plays.
//!
//! The row is on `ValueSource::EliminatorRules`, one of the sources whose row is left out while it
//! offers fewer than two values (`ValueSource::hidden_unless_chooseable`), so it shows only in an
//! Eliminator and only on a title with [`oag_title::Title::eliminator_fury`]: nothing else hides
//! it. The live menus and the `--menu-page` still read it here.

use oag_title::eliminator::RuleSet;
use oag_ui::menu::Choice;

/// The row's values for a race in `mode` on `title`: the title's own rule set and FURY, or none.
///
/// Both are proper names and so not translated: the title's own is its name without
/// "Wipeout ".
#[must_use]
pub fn choices(title: &oag_title::Title, mode: oag_race::Mode) -> Vec<Choice> {
    if mode != oag_race::Mode::Eliminator || title.eliminator_fury.is_none() {
        return Vec::new();
    }
    let own = title.name.strip_prefix("Wipeout ").unwrap_or(title.name);
    vec![
        Choice::labelled(RuleSet::Native.name(), own.to_uppercase()),
        Choice::labelled(RuleSet::Fury.name(), "FURY"),
    ]
}

/// Whether the MODE row lists Tournament: on a RACE page set up for other people (`network`) on
/// a title that runs one.
#[must_use]
pub fn offers_tournament(title: &oag_title::Title, network: bool) -> bool {
    network && title.network_tournament
}

/// The `RACES` row's values while the MODE row reads Tournament (`picked`) where the page lists it,
/// else none.
#[must_use]
pub fn tournament_races(title: &oag_title::Title, network: bool, picked: bool) -> Vec<Choice> {
    if !picked || !offers_tournament(title, network) {
        return Vec::new();
    }
    (oag_net::series::MIN_LEGS..=oag_net::series::MAX_LEGS)
        .map(|n| Choice::plain(n.to_string()))
        .collect()
}

/// The `KILLS` row's values for a race in `mode` under `rules`: `disc`'s list, or none while FURY
/// is picked in an Eliminator (the row is then left out: that Eliminator ends on a score).
#[must_use]
pub fn kill_targets(
    title: &oag_title::Title,
    mode: oag_race::Mode,
    rules: RuleSet,
    disc: &[Choice],
) -> Vec<Choice> {
    if fury_in_play(title, mode, rules) {
        Vec::new()
    } else {
        disc.to_vec()
    }
}

/// The `KILLS` pick a launch takes: `stored` only where the row offers it, so a value left in the
/// profile by another title, which has no `KILLS` row to clear it, does not travel.
#[must_use]
pub fn kill_pick(
    title: &oag_title::Title,
    mode: oag_race::Mode,
    rules: RuleSet,
    disc: &[Choice],
    stored: Option<u32>,
) -> Option<u32> {
    let offered = kill_targets(title, mode, rules, disc);
    stored.filter(|target| {
        offered
            .iter()
            .any(|choice| choice.value == target.to_string())
    })
}

/// The `WEAPONS` pick a launch takes: `stored` only where the page has the row, whose values are
/// `disc`'s list, so a pick left in the profile by another title does not travel.
#[must_use]
pub fn weapons_pick(disc: &[Choice], stored: Option<bool>) -> Option<bool> {
    stored.filter(|_| !disc.is_empty())
}

/// The weapons an edit of an online room sends: `page`'s, except on a page with no `WEAPONS`
/// row, where a room staying in its mode keeps its own (`room`), which only the room screen sets.
#[must_use]
pub fn edited_weapons(disc: &[Choice], same_mode: bool, room: bool, page: bool) -> bool {
    if disc.is_empty() && same_mode {
        room
    } else {
        page
    }
}

/// The `TARGET` row's values: `disc`'s slider steps where the title's own Eliminator is a score
/// (HD, Omega); in an Eliminator, the steps a title states itself (2048 in a mixed room) or, on a
/// title that plays FURY (Pulse), HD's while FURY is picked; none otherwise (the row is then left
/// out).
#[must_use]
pub fn score_targets(
    title: &oag_title::Title,
    mode: oag_race::Mode,
    rules: RuleSet,
    disc: &[Choice],
) -> Vec<Choice> {
    if !disc.is_empty() {
        return disc.to_vec();
    }
    let steps = if fury_in_play(title, mode, rules) {
        title
            .eliminator_fury
            .map(|fury| fury.value.score_target_steps())
            .unwrap_or_default()
    } else if mode == oag_race::Mode::Eliminator
        && let oag_title::eliminator::EliminatorRule::Score(rule) = title.eliminator.value
    {
        // A title that states its steps outright: a guest's rules in a mixed room.
        rule.target.steps()
    } else {
        Vec::new()
    };
    steps
        .iter()
        .map(|step| Choice::plain(step.to_string()))
        .collect()
}

/// The `ZONE TARGET` row's values: `disc`'s slider steps where the title authors one (HD,
/// Omega), else, in a Zone Battle, the steps a title states itself (2048 in a mixed room);
/// none otherwise (the row is then left out).
#[must_use]
pub fn zone_targets(
    title: &oag_title::Title,
    mode: oag_race::Mode,
    disc: &[Choice],
) -> Vec<Choice> {
    if !disc.is_empty() {
        return disc.to_vec();
    }
    title
        .race
        .zone_battle
        .filter(|_| mode == oag_race::Mode::ZoneBattle)
        .and_then(|zone_battle| zone_battle.target_range)
        .map(oag_title::eliminator::ScoreTarget::steps)
        .unwrap_or_default()
        .iter()
        .map(|step| Choice::plain(step.to_string()))
        .collect()
}

/// The score target a race is handed for `stored`: the pick where the `TARGET` row offers it,
/// else on a network race where the untouched row stands (`authored`, the disc's own opening
/// value, or the row's first step), so that a room says the target it races on. A local race
/// with no pick resolves its own.
#[must_use]
pub fn score_pick(
    offered: &[Choice],
    stored: Option<u32>,
    authored: Option<&str>,
    network: bool,
) -> Option<u32> {
    let offers = |target: &u32| offered.iter().any(|c| c.value == target.to_string());
    let untouched = || {
        authored
            .and_then(|value| value.parse().ok())
            .filter(offers)
            .or_else(|| offered.first().and_then(|choice| choice.value.parse().ok()))
    };
    stored
        .filter(offers)
        .or_else(|| untouched().filter(|_| network))
}

/// The rule set a race in `mode` on `title` really plays when `rules` is picked: FURY only where
/// the title offers it, so a pick left in the profile by another title does not travel.
#[must_use]
pub fn rules_in_play(title: &oag_title::Title, mode: oag_race::Mode, rules: RuleSet) -> RuleSet {
    if fury_in_play(title, mode, rules) {
        RuleSet::Fury
    } else {
        RuleSet::Native
    }
}

fn fury_in_play(title: &oag_title::Title, mode: oag_race::Mode, rules: RuleSet) -> bool {
    mode == oag_race::Mode::Eliminator && rules == RuleSet::Fury && title.eliminator_fury.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapons_pick_counts_only_where_the_page_has_the_row() {
        let row: Vec<_> = ["On", "Off"].map(Choice::plain).to_vec();
        assert_eq!(weapons_pick(&row, Some(false)), Some(false));
        assert_eq!(weapons_pick(&row, None), None);
        assert_eq!(weapons_pick(&[], Some(false)), None);
        assert!(!edited_weapons(&[], true, false, true), "the room's own");
        assert!(edited_weapons(&[], false, false, true), "a new mode");
        assert!(edited_weapons(&row, true, false, true), "the page's row");
    }

    #[test]
    fn a_mixed_rooms_rules_give_2048_hds_target_steps_and_its_own_give_none() {
        let offered =
            |title| score_targets(title, oag_race::Mode::Eliminator, RuleSet::default(), &[]);
        let guest = oag_2048::TITLE.cross_play.and_then(|half| half.rules);
        let steps = offered(guest.expect("2048 races by HD's rules in a mixed room"));
        assert_eq!(steps.first(), Some(&Choice::plain("200".to_owned())));
        assert_eq!(steps.last(), Some(&Choice::plain("600".to_owned())));
        assert!(offered(oag_2048::TITLE).is_empty(), "2048's own has no row");
    }

    #[test]
    fn a_network_race_says_the_target_an_untouched_row_races_on() {
        let row: Vec<_> = ["200", "220"].map(Choice::plain).to_vec();
        assert_eq!(score_pick(&row, None, None, true), Some(200));
        assert_eq!(score_pick(&row, Some(999), None, true), Some(200));
        assert_eq!(score_pick(&row, Some(220), None, true), Some(220));
        assert_eq!(score_pick(&row, None, None, false), None);
        assert_eq!(
            score_pick(&[], None, Some("220"), true),
            None,
            "no row, no target"
        );
        // Omega's slider opens above its first step.
        assert_eq!(score_pick(&row, None, Some("220"), true), Some(220));
        assert_eq!(score_pick(&row, Some(200), Some("220"), true), Some(200));
    }

    #[test]
    fn a_kills_pick_counts_only_where_the_row_offers_it() {
        let mode = oag_race::Mode::Eliminator;
        let list: Vec<_> = ["5", "10", "15"].map(Choice::plain).to_vec();
        let pick = |title, rules, disc: &[Choice], stored| {
            kill_pick(title, mode, rules, disc, Some(stored))
        };
        assert_eq!(pick(oag_pulse::TITLE, RuleSet::Native, &list, 15), Some(15));
        assert_eq!(pick(oag_pulse::TITLE, RuleSet::Native, &list, 7), None);
        assert_eq!(pick(oag_pulse::TITLE, RuleSet::Fury, &list, 15), None);
        // HD authors no `Eliminations` list: Pulse's stored pick stays behind.
        assert_eq!(pick(oag_hd::TITLE, RuleSet::Native, &[], 15), None);
    }

    #[test]
    fn a_fury_pick_left_by_pulse_does_not_play_on_a_title_without_it() {
        let play = |title| rules_in_play(title, oag_race::Mode::Eliminator, RuleSet::Fury);
        assert_eq!(play(oag_pulse::TITLE), RuleSet::Fury);
        for title in [
            oag_pure::TITLE,
            oag_hd::TITLE,
            oag_omega::TITLE,
            oag_2048::TITLE,
        ] {
            assert_eq!(play(title), RuleSet::Native, "{}", title.name);
        }
    }

    #[test]
    fn only_an_eliminator_on_a_title_with_fury_rules_offers_two() {
        let values = |title, mode| {
            choices(title, mode)
                .into_iter()
                .map(|choice| (choice.value, choice.label))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            values(oag_pulse::TITLE, oag_race::Mode::Eliminator),
            [
                ("native".into(), "PULSE".into()),
                ("fury".into(), "FURY".into())
            ]
        );
        assert!(values(oag_pulse::TITLE, oag_race::Mode::SingleRace).is_empty());
        for title in [
            oag_pure::TITLE,
            oag_hd::TITLE,
            oag_omega::TITLE,
            oag_2048::TITLE,
        ] {
            assert!(
                values(title, oag_race::Mode::Eliminator).is_empty(),
                "{}",
                title.name
            );
        }
    }
}
