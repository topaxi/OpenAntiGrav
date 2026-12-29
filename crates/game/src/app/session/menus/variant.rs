//! What launching with the RACE page's VARIANT row's pick means; the row's own
//! choices are `oag_raceplay::ship_select::livery_row`. Shared with the two-title race pickers - see `super::queries`.
//!
//! Split out of `menus.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use oag_ui::menu;

use super::super::queries;
use oag_raceplay::ship_select::livery_row::{gated_variant_choices, mode_choices};

/// Combines `team` with whichever variant `stored` names, for launching.
///
/// Two different things a title's own axis can mean, so two different halves
/// of the return value: [`oag_title::RaceDefaults::team_variants_for`]
/// combines into a **new team identity** (the first `String`, unchanged from
/// `team` when the axis is absent or is [`oag_title::race::HullVariant`]'s
/// instead); that axis, when it is the one present, names a hull-file
/// override instead (the `Option<&str>`) with the team's own identity left
/// alone - see [`oag_title::race::HullVariant`]'s own doc comment for why the
/// two cannot share one channel. The third value is a warning to log when
/// `stored` no longer matches one of the offered choices and the first one
/// was raced instead - `Menu::supply` resets what the row *shows* without
/// touching what `self.settings` holds until the player next moves it, so
/// `stored` can be stale the moment `team` changes underneath it, the same
/// way an unrecognised `race.track`/`race.team` already can be.
pub(crate) fn combine_variant(
    title: &'static oag_title::Title,
    team: &str,
    stored: &str,
) -> (String, Option<&'static str>, Option<String>) {
    // A model in another livery of the same directory (`"@livery2"`) races out of that directory:
    // the livery is `Options::livery`'s, set by `apply_race_team`.
    let (stored, _) = oag_title::race::split_livery(stored);
    if let Some(team_variants) = title.race.team_variants_for(team) {
        let (suffix, warning) = match team_variants.variants.iter().find(|v| v.suffix == stored) {
            Some(variant) => (variant.suffix, None),
            None => (
                team_variants
                    .variants
                    .first()
                    .map_or("", |variant| variant.suffix),
                Some(format!(
                    "{team} does not offer variant {stored:?}; racing the first one it does offer"
                )),
            ),
        };
        return (team_variants.join.combine(team, suffix), None, warning);
    }
    let Some(hull_variants) = title.race.hull_variants else {
        return (team.to_string(), None, None);
    };
    // No stored pick: the ordinary hull, nothing to report.
    if stored.is_empty() {
        return (team.to_string(), None, None);
    }
    let (stem, warning) = match hull_variants.iter().find(|v| v.stem == stored) {
        Some(variant) => (variant.stem, None),
        None => (
            hull_variants.first().map_or("", |variant| variant.stem),
            Some(format!(
                "{team} does not offer variant {stored:?}; racing the first one it does offer"
            )),
        ),
    };
    (team.to_string(), Some(stem), warning)
}

impl super::super::Session {
    /// Re-supplies the RACE page's own VARIANT row from the booted title's
    /// [`oag_title::RaceDefaults::team_variants`], scoped to whichever team
    /// `race.team` currently names. A no-op when the menus are not open or
    /// nothing has loaded a shell yet - see [`Self::resupply_tracks_for_mode`].
    pub(crate) fn resupply_race_variant(&mut self) {
        let Some(shell) = &self.shell else { return };
        let choices = gated_variant_choices(
            shell.title,
            self.settings.race.team_on(shell.title.race),
            &shell.team_details,
            &self.records,
            &shell.model_gate,
        );
        let offered = mode_choices(
            shell.title,
            self.settings.race.team_on(shell.title.race),
            self.race_mode(),
            choices.clone(),
        );
        // Not settled against the narrowed list: the stored pick stays the player's for the
        // next mode.
        queries::settle(&mut self.settings.race.variant, &choices);
        if let Some(stage) = self.stack.menus_mut() {
            stage.menu.supply(menu::ValueSource::RaceVariant, &offered);
        }
    }
}

#[cfg(test)]
mod tests;
