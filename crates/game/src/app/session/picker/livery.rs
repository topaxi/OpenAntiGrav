//! What a ship screen writes into `race.skin`, `race.variant` and `race.variant_chosen`.
//!
//! **Nothing, on a row the mode fixes** ([`oag_raceplay::ship_select::livery_row::fixed_row`]): Zone's one hull and
//! an Eliminator race's forced skin are not the player's pick, so opening the screen, stepping
//! teams or confirming there must not overwrite the livery they saved for their next race (a Zone
//! race would otherwise save Zone's placeholder row as a deliberate model pick, and the next Single
//! Race would open on the classic hull instead of their Fury Concept). The team is still written:
//! that is the point of the screen.
//!
//! **Chosen, not measured.** The original's `TeamSelection_Update` registers the mode's own model
//! as `FE_TeamModel` (Zone's `zone01`, `Registry_Register` in `FUN_088ea7bc`); what that leaves
//! behind for the next normal race is untraced.

use oag_raceplay::settings::Race;

use crate::app::picker_stage::LiveryAxis;

/// The screen opened on `variant`, the selected row's id: a bare Confirm races it, until the
/// player has picked a model of their own.
pub(crate) fn opened(race: &mut Race, axis: LiveryAxis, variant: Option<&str>, fixed: bool) {
    if fixed || axis != LiveryAxis::Variant || race.variant_chosen {
        return;
    }
    if let Some(id) = variant {
        race.variant = id.to_string();
    }
}

/// The player stepped to another team. Wipeout HD/Fury's screen keeps the model row across the
/// step (`across`, `Picker::land_on`) and every other picker restarts the livery.
pub(crate) fn stepped(
    title: &oag_title::Title,
    race: &mut Race,
    axis: LiveryAxis,
    kept: Option<String>,
    across: bool,
    fixed: bool,
) {
    if fixed {
        return;
    }
    match (axis, kept) {
        (LiveryAxis::Skin, _) => {
            race.skin = String::new();
            oag_raceplay::ship_select::livery_row::clear_hull(title, race);
        }
        (LiveryAxis::Variant, Some(id)) if across => race.variant = id,
        (LiveryAxis::Variant, _) => race.variant = String::new(),
    }
}

/// The player stepped the livery where the mode paints every craft (an Eliminator): their own
/// picture is stored as their pick, the mode's paint only takes a stored picture back out.
pub(crate) fn forced_pick(race: &mut Race, id: &str) {
    if oag_title::player_skin::is_player_skin(id) {
        race.skin = id.to_string();
    } else if oag_title::player_skin::is_player_skin(&race.skin) {
        race.skin.clear();
    }
}

/// The player confirmed: the livery on screen is now their pick. Not on a title with a
/// fresh-profile model (`fresh_row`, HD): keeping what the screen opened on picks nothing
/// there, and stepping the model marks the pick itself, so a network room can still start
/// that player on the classic hull. Nor on a skin screen, which picks no model: `[race]` is
/// shared by every title and HD reads the flag.
pub(crate) fn confirmed(race: &mut Race, axis: LiveryAxis, fixed: bool, fresh_row: bool) {
    if axis == LiveryAxis::Variant && !fixed && !fresh_row {
        race.variant_chosen = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A profile that picked its Fury Concept model and a Pulse skin before the Zone race.
    fn saved() -> Race {
        Race {
            variant: "_c1".to_string(),
            variant_chosen: true,
            skin: "Alternative".to_string(),
            ..Race::default()
        }
    }

    /// **The regression this module is for.** One Zone race through Ship Select must leave the
    /// saved model and skin alone, on both axes: the open, a team step and the confirm.
    #[test]
    fn a_fixed_row_leaves_the_saved_livery_alone() {
        for axis in [LiveryAxis::Variant, LiveryAxis::Skin] {
            for across in [false, true] {
                let mut race = saved();
                opened(&mut race, axis, Some(""), true);
                stepped(
                    oag_pulse::TITLE,
                    &mut race,
                    axis,
                    Some(String::new()),
                    across,
                    true,
                );
                confirmed(&mut race, axis, true, false);
                assert_eq!(race.variant, "_c1", "{axis:?} across {across}");
                assert_eq!(race.skin, "Alternative", "{axis:?} across {across}");
                assert!(race.variant_chosen);
            }
        }
        let mut fresh = Race::default();
        confirmed(&mut fresh, LiveryAxis::Variant, true, false);
        assert!(!fresh.variant_chosen, "a fixed row is not a model pick");
    }

    #[test]
    fn an_eliminator_row_stores_a_picture_and_never_the_modes_paint() {
        let mut race = saved();
        forced_pick(&mut race, "Eliminator");
        assert_eq!(race.skin, "Alternative", "the mode's paint is not a pick");
        forced_pick(&mut race, "user:Loud");
        assert_eq!(race.skin, "user:Loud");
        forced_pick(&mut race, "Eliminator");
        assert_eq!(race.skin, "");
    }

    /// A team step on Pulse's skin row resets to `Classic`: the picked hull goes with the skin,
    /// another title's model stays.
    #[test]
    fn a_team_step_takes_the_picked_hull_back_out() {
        for (stored, after) in [("extra", ""), ("zone01", ""), ("_c1", "_c1")] {
            let mut race = Race {
                variant: stored.to_string(),
                ..Race::default()
            };
            stepped(
                oag_pulse::TITLE,
                &mut race,
                LiveryAxis::Skin,
                None,
                false,
                false,
            );
            assert_eq!(race.variant, after, "{stored}");
        }
    }

    /// And the open row's own rules still hold where the player picks the livery.
    #[test]
    fn a_picked_row_writes_as_it_always_did() {
        let mut fresh = Race::default();
        opened(&mut fresh, LiveryAxis::Variant, Some("_n1"), false);
        assert_eq!(fresh.variant, "_n1", "what the screen opened on");
        let mut chosen = saved();
        opened(&mut chosen, LiveryAxis::Variant, Some("_n1"), false);
        assert_eq!(chosen.variant, "_c1", "a model the player picked wins");

        let mut stepping = saved();
        stepped(
            oag_hd::TITLE,
            &mut stepping,
            LiveryAxis::Variant,
            Some("_n1".to_string()),
            true,
            false,
        );
        assert_eq!(stepping.variant, "_n1", "HD keeps the model row");
        stepped(
            oag_hd::TITLE,
            &mut stepping,
            LiveryAxis::Variant,
            Some("_n1".to_string()),
            false,
            false,
        );
        assert_eq!(stepping.variant, "", "every other picker restarts it");
        stepped(
            oag_pulse::TITLE,
            &mut stepping,
            LiveryAxis::Skin,
            None,
            false,
            false,
        );
        assert_eq!(stepping.skin, "");

        let mut confirming = Race::default();
        confirmed(&mut confirming, LiveryAxis::Variant, false, false);
        assert!(confirming.variant_chosen);
        let mut skin = Race {
            variant: "_c1".to_string(),
            ..Race::default()
        };
        confirmed(&mut skin, LiveryAxis::Skin, false, false);
        let room = skin.in_a_room(oag_hd::TITLE, |_| false);
        assert_eq!(
            room.opening_variant(oag_hd::TITLE),
            "",
            "a Pulse confirm must not make HD's model a pick"
        );
        let mut kept = Race::default();
        confirmed(&mut kept, LiveryAxis::Variant, false, true);
        assert!(!kept.variant_chosen, "a bare confirm of HD's fresh model");
    }
}
