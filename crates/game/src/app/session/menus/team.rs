//! Which team, variant and livery a launched race flies: the team the player
//! last picked (`settings.race`), resolved against what this source offers.
//!
//! Shared by the RACE page's own launch ([`super::Session::launch_from_settings`])
//! and a campaign cell's launch (`Session::launch_campaign_race`), because both
//! end on the same `Team Selection` screen, and that screen writes its pick
//! into `settings.race` and nowhere else. Before this was shared, the campaign
//! path skipped it entirely, so a campaign race flew whatever `race_options.team`
//! already held: `None` on a session's first race (no loyalty row, no loyalty
//! banked, and `race::load`'s own default team), or the previous RACE-page
//! team after one. See `docs/ui/endrace-screens.md`.

use oag_raceplay as race;
use oag_ui::menu;

use super::super::Session;
use super::combine_variant;
use log::warn;

/// Drops what a downloadable campaign's launch left in `options`: its own roster's craft and its
/// layouts belong to that race, and a launch that names no craft of its own would otherwise fly
/// them.
pub(crate) fn forget_add_on_craft(options: &mut race::Options) {
    if options.add_on_campaign.take().is_some() {
        options.team = None;
        options.hull_variant = None;
        options.livery = None;
        options.skin = None;
    }
}

/// Writes `race`'s team, its combined variant, its hull variant and its skin
/// into `options`, when `teams` offers that team.
///
/// Returns warnings to log. A team this source does not offer (a stored
/// team only a missing pack carried) leaves `options` exactly as it was and
/// says so, the same way the RACE page always has - `Menu::supply` resets
/// the row silently, so without the warning the menu would show one team and
/// the race would attempt another.
pub(crate) fn apply_race_team(
    title: &'static oag_title::Title,
    teams: &[menu::Choice],
    race: &oag_raceplay::settings::Race,
    options: &mut race::Options,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let stored = race.team_on(title.race);
    let Some(team) = offered_team(title, teams, stored) else {
        warnings.push(format!(
            "this source does not offer team {:?}, racing as {} instead",
            race.team,
            options
                .team
                .as_deref()
                .unwrap_or("this source's own default"),
        ));
        return warnings;
    };
    let (combined, hull_variant, warning) = combine_variant(title, team, &race.variant);
    warnings.extend(warning);
    options.team = Some(combined);
    options.hull_variant = hull_variant.map(str::to_string);
    // The livery Ship Select picked, by the skin's declared name - what
    // `--skin` takes, resolved against the team's own `PI_ModelSkin`s at
    // load. Empty is the baseline paint.
    options.skin = Some(race.skin.clone()).filter(|skin| !skin.trim().is_empty());
    options.livery = oag_title::race::split_livery(&race.variant)
        .1
        .map(str::to_string);
    warnings
}

/// The stored `team` when `teams` offers it: as a row of its own, or, on a title whose rows are
/// a team's numbered craft (2048's `Feisar2048\3`), as the team those rows belong to. The
/// Team screen stores the bare team and its craft apart, so a stored `Feisar2048` is offered
/// by any of its craft's rows.
fn offered_team<'a>(
    title: &'static oag_title::Title,
    teams: &'a [menu::Choice],
    team: &'a str,
) -> Option<&'a str> {
    let by_craft = title.race.team_variants_for(team);
    teams
        .iter()
        .any(|choice| {
            choice.value == team
                || by_craft.is_some_and(|variants| {
                    variants
                        .variants
                        .iter()
                        .any(|variant| variants.join.combine(team, variant.suffix) == choice.value)
                })
        })
        .then_some(team)
}

impl Session {
    /// Writes the team, variant and livery `Team Selection` last picked
    /// (`settings.race`) into `race_options`, and logs why when this source
    /// does not offer that team. A no-op with no shell (the `--race` path,
    /// which has no menus to have picked anything). See
    /// [`apply_race_team`].
    pub(crate) fn apply_race_team(&self, race_options: &mut oag_raceplay::Options) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let race = shell.title.race;
        // A campaign flies the title's own craft: a stored pack guest gives way to the native
        // craft it replaced, and one left on the options by an earlier race goes.
        let mut stored = self.settings.race.clone();
        if race.is_pack_guest(&stored.team) {
            stored.team.clone_from(&stored.native_team);
            stored.variant.clone_from(&stored.native_variant);
        }
        if race_options
            .team
            .as_deref()
            .is_some_and(|team| race.is_pack_guest(team))
        {
            race_options.team = None;
            race_options.hull_variant = None;
            race_options.livery = None;
            race_options.skin = None;
        }
        race_options.opponent_teams = self.opponent_ids(false);
        for warning in apply_race_team(shell.title, &self.native_teams(), &stored, race_options) {
            warn!("{warning}");
        }
    }

    pub(super) fn apply_team_of(
        &self,
        race: &oag_raceplay::settings::Race,
        race_options: &mut oag_raceplay::Options,
    ) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let guest = shell
            .title
            .race
            .is_pack_guest(race.team_on(shell.title.race));
        race_options.opponent_teams = self.opponent_ids(guest);
        for warning in apply_race_team(shell.title, &self.room_teams(), race, race_options) {
            warn!("{warning}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teams(ids: &[&str]) -> Vec<menu::Choice> {
        ids.iter()
            .map(|id| menu::Choice::labelled(*id, *id))
            .collect()
    }

    fn picked(team: &str) -> oag_raceplay::settings::Race {
        oag_raceplay::settings::Race {
            team: team.to_string(),
            variant: String::new(),
            skin: String::new(),
            ..oag_raceplay::settings::Race::default()
        }
    }

    /// A team Omega offers only through its numbered craft (a 2048-era one) is
    /// picked bare and raced as the combined id: the menu path's last step.
    #[test]
    fn a_2048_era_team_launches_as_its_numbered_craft() {
        let mut options = race::Options::default();
        let race = oag_raceplay::settings::Race {
            team: "Feisar2048".to_string(),
            variant: "3".to_string(),
            ..oag_raceplay::settings::Race::default()
        };
        let warnings = apply_race_team(
            oag_omega::TITLE,
            &teams(&["Assegai", "Feisar2048"]),
            &race,
            &mut options,
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(options.team.as_deref(), Some(r"Feisar2048\3"));
    }

    /// **The campaign bug's first shape.** A session's first race carries
    /// `race_options.team = None` (no `--team`); the team Team Selection
    /// picked must land, or the EndRace loyalty row is omitted.
    #[test]
    fn an_unset_team_takes_the_picked_one() {
        let mut options = race::Options {
            team: None,
            ..race::Options::default()
        };
        apply_race_team(
            oag_pulse::TITLE,
            &teams(&["Feisar", "Goteki45"]),
            &picked("Goteki45"),
            &mut options,
        );
        assert_eq!(options.team.as_deref(), Some("Goteki45"));
    }

    /// **Its second shape.** After a RACE-page race, `race_options.team`
    /// still names that race's team; a campaign race must fly the one
    /// picked since, not the stale one.
    #[test]
    fn a_stale_team_is_replaced_by_the_picked_one() {
        let mut options = race::Options {
            team: Some("Feisar".to_string()),
            ..race::Options::default()
        };
        apply_race_team(
            oag_pulse::TITLE,
            &teams(&["Feisar", "Goteki45"]),
            &picked("Goteki45"),
            &mut options,
        );
        assert_eq!(options.team.as_deref(), Some("Goteki45"));
    }

    /// **A Zone race keys its loyalty credit on the picked team like any other mode** (the maintainer,
    /// 2026-10-26: "the team matters for loyalty"). The EndRace row and `Records::record_loyalty`
    /// read `options.team`, so a launch that left a stale team there would credit the wrong one;
    /// nothing about the Zone hull (shared by every craft) reaches it.
    #[test]
    fn a_zone_race_takes_the_picked_team_too() {
        let mut options = race::Options {
            mode: oag_race::Mode::Zone,
            team: Some("Feisar".to_string()),
            ..race::Options::default()
        };
        apply_race_team(
            oag_pulse::TITLE,
            &teams(&["Feisar", "Goteki45"]),
            &picked("Goteki45"),
            &mut options,
        );
        assert_eq!(options.mode, oag_race::Mode::Zone);
        assert_eq!(options.team.as_deref(), Some("Goteki45"));
    }

    /// The livery rides with the team: an empty skin is the baseline paint
    /// (`None`), a named one is carried by name.
    #[test]
    fn the_picked_skin_rides_with_the_team() {
        let mut options = race::Options::default();
        let mut race = picked("Feisar");
        race.skin = "Gold".to_string();
        apply_race_team(oag_pulse::TITLE, &teams(&["Feisar"]), &race, &mut options);
        assert_eq!(options.skin.as_deref(), Some("Gold"));

        race.skin = "  ".to_string();
        apply_race_team(oag_pulse::TITLE, &teams(&["Feisar"]), &race, &mut options);
        assert_eq!(options.skin, None);
    }

    /// A team this source does not offer changes nothing and says why.
    #[test]
    fn an_unoffered_team_leaves_the_options_alone_and_warns() {
        let mut options = race::Options {
            team: Some("Feisar".to_string()),
            ..race::Options::default()
        };
        let warnings = apply_race_team(
            oag_pulse::TITLE,
            &teams(&["Feisar"]),
            &picked("Mantis"),
            &mut options,
        );
        assert_eq!(options.team.as_deref(), Some("Feisar"));
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("Mantis"), "{warnings:?}");
    }
}
