//! The RACE page's own lists for a `--menu-page` capture: what a live session
//! supplies in `Session::open_menus`, so a captured row draws its value.
//! The HUD page's front-end styles are supplied here too.
//!
//! A row whose list is never supplied draws its label and nothing on the right,
//! which reads as a blank value rather than as a missing list. SPEED CLASS did
//! exactly that in a capture until this module named it - the live menus
//! supplied it, this path did not.

/// Supplies every list the RACE page's rows read, off the same sources the live
/// menus use.
///
/// The VARIANT list is not cut by the craft unlocks here: the titles whose model rows would cut
/// it (HD, Omega) pick on Ship Select, so their RACE page has no VARIANT row
/// (`no_title_that_gates_models_has_a_variant_row`), and no other title gates a model.
pub(super) fn supply(
    model: &mut oag_ui::menu::Menu,
    title: &'static oag_title::Title,
    (tracks, circuit): (&[oag_ui::menu::Choice], Option<&str>),
    teams: &[oag_raceplay::catalogue::Team],
    race_setup: &crate::boot::RaceSetup,
    strings: &oag_ui::language::StringTable,
    settings: &crate::settings::Settings,
) {
    let race = &settings.race;
    let (team, mode) = (race.team.as_str(), race.page_mode().unwrap_or_default());
    model.supply(oag_ui::menu::ValueSource::Tracks, tracks);
    model.supply(
        oag_ui::menu::ValueSource::FrontEndStyles,
        &crate::front_end_style::choices(title.loading),
    );
    model.supply(
        oag_ui::menu::ValueSource::Teams,
        &teams
            .iter()
            .map(|team| oag_ui::menu::Choice::labelled(&team.id, team.label(strings)))
            .collect::<Vec<_>>(),
    );
    model.supply(
        oag_ui::menu::ValueSource::RaceVariant,
        &oag_raceplay::ship_select::livery_row::gated_variant_choices(
            title,
            team,
            teams,
            &crate::records::load(),
            &oag_raceplay::campaign::unlock::model_gate::ModelGate::none(),
        ),
    );
    let drivers = oag_raceplay::ai_driver::driver_choices(title, mode, &race.class);
    let ours = !drivers.is_empty()
        && crate::ai_choice::racebox_ours(crate::ai_choice::AiChoice::Unset, &settings.ai.driver);
    model.supply(oag_ui::menu::ValueSource::AiDrivers, &drivers);
    model.supply(
        oag_ui::menu::ValueSource::AiPrototypes,
        &crate::ai_choice::prototype_choices(title, team, mode, ours),
    );
    model.supply(
        oag_ui::menu::ValueSource::RaceModes,
        &oag_ui::menu::mode_choices(strings, &race_setup.modes(title)),
    );
    let mut classes = crate::unlock::race_page_classes(title, &crate::records::load());
    crate::class_names::relabel(&mut classes, title, circuit, strings);
    model.supply(oag_ui::menu::ValueSource::SpeedClasses, &classes);
    let rules = race.eliminator_rules(mode);
    let plain = |list: &[String]| {
        list.iter()
            .map(oag_ui::menu::Choice::plain)
            .collect::<Vec<_>>()
    };
    model.supply(
        oag_ui::menu::ValueSource::KillTargets,
        &crate::rules_row::kill_targets(title, mode, rules, &plain(&race_setup.kill_targets)),
    );
    model.supply(
        oag_ui::menu::ValueSource::ScoreTargets,
        &crate::rules_row::score_targets(title, mode, rules, &plain(&race_setup.score_targets)),
    );
    if race.score_target.is_empty()
        && let Some(opens_on) = &race_setup.score_target_default
    {
        let value = oag_ui::menu::Value::Text(opens_on.clone());
        model.seed("race.score_target", &value);
    }
    model.supply(
        oag_ui::menu::ValueSource::ZoneTargets,
        &crate::rules_row::zone_targets(title, mode, &plain(&race_setup.zone_targets)),
    );
    if race.zone_target.is_empty()
        && let Some(opens_on) = &race_setup.zone_target_default
    {
        let value = oag_ui::menu::Value::Text(opens_on.clone());
        model.seed("race.zone_target", &value);
    }
    model.supply(
        oag_ui::menu::ValueSource::EliminatorRules,
        &crate::rules_row::choices(title, mode),
    );
    // A still is of no network game, so the row is left out.
    model.supply(
        oag_ui::menu::ValueSource::TournamentRaces,
        &crate::rules_row::tournament_races(title, false, false),
    );
    model.supply(
        oag_ui::menu::ValueSource::Weapons,
        &race_setup.weapon_choices(strings),
    );
    model.supply(
        oag_ui::menu::ValueSource::SafeAreas,
        &oag_ui::menu::safe_area_choices(title),
    );
    model.supply(
        oag_ui::menu::ValueSource::HudStyles,
        &oag_ui::menu::hud_style_choices(title, strings, |skin| {
            let records = crate::records::load();
            oag_raceplay::campaign::unlock::hud_skin_unlocked(skin, &records, title)
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Pulse RACE page the way a capture or a live session builds it: the
    /// title's own trims, the disc's own lists (Pulse's authored `Eliminations`
    /// and `Weapons`), a strings table with `FE_ON`/`FE_OFF`.
    fn pulse_page() -> oag_ui::menu::Menu {
        pulse_page_in(oag_race::Mode::SingleRace)
    }

    fn pulse_page_in(mode: oag_race::Mode) -> oag_ui::menu::Menu {
        let mut strings = oag_ui::language::StringTable::default();
        strings.merge(
            [("FE_ON", "ON"), ("FE_OFF", "OFF")]
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .into(),
        );
        let title = oag_pulse::TITLE;
        let mut definition = oag_ui::menu::Definition::built_in(&strings).unwrap();
        definition.drop_unavailable_race_variant(title);
        definition.drop_rows_picked_on_screen(title);
        let setup = crate::boot::RaceSetup {
            kill_targets: ["5", "10", "15", "20", "25"].map(String::from).to_vec(),
            score_targets: Vec::new(),
            score_target_default: None,
            zone_targets: Vec::new(),
            zone_target_default: None,
            weapons: vec![
                ("FE_ON".into(), "On".into()),
                ("FE_OFF".into(), "Off".into()),
            ],
            mode_data_held: Vec::new(),
            network_modes_withheld: Vec::new(),
        };
        let mut model = oag_ui::menu::Menu::new(definition);
        let settings = crate::settings::Settings {
            race: oag_raceplay::settings::Race {
                team: "Assegai".to_string(),
                mode: mode.name().to_string(),
                ..oag_raceplay::settings::Race::default()
            },
            ..crate::settings::Settings::default()
        };
        supply(
            &mut model,
            title,
            (&[], None),
            &[],
            &setup,
            &strings,
            &settings,
        );
        model.open("race");
        model
    }

    fn shown(model: &oag_ui::menu::Menu, setting: &str) -> String {
        let entry = model
            .page()
            .entries
            .iter()
            .find(|entry| entry.setting() == Some(setting))
            .unwrap_or_else(|| panic!("no {setting} row"));
        match model.shown(entry) {
            Some(oag_ui::menu::Value::Text(text)) => text,
            other => panic!("{setting} shows {other:?}"),
        }
    }

    /// The SPEED CLASS row names the classes of the circuit picked: 2048's own in D to A+,
    /// stored as `venom` all the same.
    #[test]
    fn the_speed_class_row_is_named_for_the_circuit_picked() {
        let title = oag_2048::TITLE;
        let strings = oag_ui::language::StringTable::default();
        let setup = crate::boot::RaceSetup {
            kill_targets: Vec::new(),
            score_targets: Vec::new(),
            score_target_default: None,
            zone_targets: Vec::new(),
            zone_target_default: None,
            weapons: Vec::new(),
            mode_data_held: Vec::new(),
            network_modes_withheld: Vec::new(),
        };
        let shown = |circuit| {
            let definition = oag_ui::menu::Definition::built_in(&strings).unwrap();
            let mut model = oag_ui::menu::Menu::new(definition);
            let settings = crate::settings::Settings::default();
            supply(
                &mut model,
                title,
                (&[], circuit),
                &[],
                &setup,
                &strings,
                &settings,
            );
            model.open("race");
            let entry = model
                .page()
                .entries
                .iter()
                .find(|entry| entry.setting() == Some("race.class"))
                .expect("a SPEED CLASS row");
            let text = |value| match value {
                Some(oag_ui::menu::Value::Text(text)) => text,
                other => panic!("{other:?}"),
            };
            (text(entry.chosen()), text(model.shown(entry)))
        };
        let own = r"Data\art\published\environments\altima";
        let hd = r"Data\art\published\DLC1\environments\anulpha";
        assert_eq!(shown(Some(own)), ("venom".into(), "D CLASS".into()));
        assert_eq!(shown(Some(hd)), ("venom".into(), "VENOM".into()));
    }

    /// The RACE page on a fresh profile shows a value on every row that has a
    /// list. SPEED CLASS drew blank in a `--menu-page race` still when the
    /// capture never supplied it.
    #[test]
    fn every_race_page_row_with_a_list_shows_a_value_on_a_fresh_profile() {
        let model = pulse_page();
        assert_eq!(shown(&model, "race.class"), "VENOM");
        assert_eq!(shown(&model, "race.kill_target"), "5");
        // Time Trial is the fresh profile's mode, and it pins WEAPONS to OFF.
        assert_eq!(shown(&model, "race.weapons"), "OFF");
        assert_eq!(shown(&model, "ai.difficulty"), "novice");
    }

    /// The recurrence guard for the blank SPEED CLASS: every row on the RACE
    /// page that draws its list from a source has something in it after
    /// `supply`, so a new `values_from` row the capture forgets fails here
    /// instead of drawing blank in a still.
    #[test]
    fn every_race_page_row_that_reads_a_source_is_supplied() {
        let model = pulse_page();
        for entry in &model.page().entries {
            if let oag_ui::menu::Entry::Choice {
                source: Some(source),
                values,
                label,
                ..
            } = entry
            {
                assert!(
                    !values.is_empty(),
                    "{label} reads {source:?} and the capture never supplied it"
                );
            }
        }
    }

    /// Why [`supply`] may pass [`oag_raceplay::campaign::unlock::model_gate::ModelGate::none`]: a title that gates its models
    /// and still drew the row would need the disc's campaign grids here.
    #[test]
    fn no_title_that_gates_models_has_a_variant_row() {
        let strings = oag_ui::language::StringTable::default();
        let gating = [oag_hd::TITLE, oag_omega::TITLE];
        for title in gating {
            assert!(title.campaign.model_unlocks.is_some(), "{}", title.name);
        }
        for title in [oag_pulse::TITLE, oag_pure::TITLE, oag_2048::TITLE] {
            assert!(title.campaign.model_unlocks.is_none(), "{}", title.name);
        }
        for title in gating {
            let mut definition = oag_ui::menu::Definition::built_in(&strings).unwrap();
            definition.drop_unavailable_race_variant(title);
            definition.drop_rows_picked_on_screen(title);
            let page = definition.page("race").expect("a race page");
            assert!(
                page.entries
                    .iter()
                    .all(|entry| entry.setting() != Some("race.variant")),
                "{}",
                title.name
            );
        }
    }

    /// WEAPONS is greyed and shows the mode's own answer in every mode but a
    /// single race, which `Mode::weapons_enabled` says too - the pin in
    /// `menu.toml` and the simulation cannot drift apart without this failing.
    #[test]
    fn weapons_row_shows_what_the_mode_will_actually_do() {
        let mut model = pulse_page();
        for mode in oag_race::Mode::ALL {
            model.seed("race.mode", &oag_ui::menu::Value::Text(mode.name().into()));
            let entry = model
                .page()
                .entries
                .iter()
                .find(|entry| entry.setting() == Some("race.weapons"))
                .unwrap();
            let single_race = mode == oag_race::Mode::SingleRace;
            assert_eq!(model.is_disabled(entry), !single_race, "{mode:?} greyed");
            if !single_race {
                let want = if mode.weapons_enabled() { "ON" } else { "OFF" };
                assert_eq!(shown(&model, "race.weapons"), want, "{mode:?}");
            }
        }
    }

    /// A pick made in a single race survives a visit to a pinned mode.
    #[test]
    fn the_players_pick_returns_when_the_pinned_mode_is_left() {
        let mut model = pulse_page();
        model.seed(
            "race.mode",
            &oag_ui::menu::Value::Text("single_race".into()),
        );
        model.seed("race.weapons", &oag_ui::menu::Value::Text("Off".into()));
        assert_eq!(shown(&model, "race.weapons"), "OFF");
        model.seed("race.mode", &oag_ui::menu::Value::Text("eliminator".into()));
        assert_eq!(shown(&model, "race.weapons"), "ON");
        model.seed(
            "race.mode",
            &oag_ui::menu::Value::Text("single_race".into()),
        );
        assert_eq!(shown(&model, "race.weapons"), "OFF");
    }
    /// No title's RACE page carries a NUMBER OF PLAYERS or SPLIT SCREEN row any more: the head
    /// count is the join screen's and the cut the layout screen's (LOCAL MULTIPLAYER,
    /// `session::multiplayer`), so the page is the same single-race setup everywhere.
    #[test]
    fn no_race_page_has_a_players_or_cut_row() {
        for title in [
            oag_pulse::TITLE,
            oag_pure::TITLE,
            oag_hd::TITLE,
            oag_omega::TITLE,
            oag_2048::TITLE,
        ] {
            let strings = oag_ui::language::StringTable::default();
            let mut definition = oag_ui::menu::Definition::built_in(&strings).unwrap();
            definition.drop_rows_picked_on_screen(title);
            let race = definition.page("race").expect("the RACE page");
            assert!(
                race.entries.iter().all(|entry| !matches!(
                    entry.setting(),
                    Some("race.players" | "race.split_cut")
                )),
                "{}",
                title.name
            );
        }
    }

    fn setting_rows(model: &oag_ui::menu::Menu) -> Vec<&str> {
        model
            .page()
            .entries
            .iter()
            .filter_map(oag_ui::menu::Entry::setting)
            .collect()
    }

    /// RULES is on the page only for an Eliminator and stands directly under RACE TYPE; in every
    /// other mode the row is not there at all (not greyed).
    #[test]
    fn the_rules_row_stands_under_the_mode_in_an_eliminator_and_nowhere_else() {
        let rows = |mode| {
            setting_rows(&pulse_page_in(mode))
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        };
        let eliminator = rows(oag_race::Mode::Eliminator);
        let at = eliminator
            .iter()
            .position(|row| row == "race.mode")
            .unwrap();
        assert_eq!(
            eliminator[at + 1],
            "race.eliminator_rules",
            "{eliminator:?}"
        );
        for mode in oag_race::Mode::ALL {
            if mode != oag_race::Mode::Eliminator {
                assert!(
                    !rows(mode).iter().any(|row| row == "race.eliminator_rules"),
                    "{mode:?}"
                );
            }
        }
        let model = pulse_page_in(oag_race::Mode::Eliminator);
        assert_eq!(shown(&model, "race.eliminator_rules"), "PULSE");
    }

    /// A click on the row's forward arrow steps it to FURY; KILLS then leaves the page and TARGET
    /// comes in with HD's steps (200 to 600 by 20), the first of them showing.
    #[test]
    fn a_pointer_steps_the_rules_row_and_fury_swaps_kills_for_target() {
        let mut model = pulse_page_in(oag_race::Mode::Eliminator);
        model.seed("race.mode", &oag_ui::menu::Value::Text("eliminator".into()));
        let row = model
            .page()
            .entries
            .iter()
            .position(|entry| entry.setting() == Some("race.eliminator_rules"))
            .unwrap();
        let region = oag_ui::menu::pointer::Region {
            row,
            part: oag_ui::menu::pointer::Part::StepForward,
            rect: [0.0, 0.0, 10.0, 10.0],
        };
        let click = oag_ui::pointer::Pointer {
            at: Some((5.0, 5.0)),
            moved: true,
            clicked: true,
            ..oag_ui::pointer::Pointer::default()
        };
        model.pointer(&click, &[region]);
        assert_eq!(shown(&model, "race.eliminator_rules"), "FURY");
        // What the session does when the setting changes (`Session::resupply_eliminator_rules`).
        let title = oag_pulse::TITLE;
        let mode = oag_race::Mode::Eliminator;
        let rules = oag_title::eliminator::RuleSet::Fury;
        let kills: Vec<_> = ["5", "10"].map(oag_ui::menu::Choice::plain).to_vec();
        model.supply(
            oag_ui::menu::ValueSource::KillTargets,
            &crate::rules_row::kill_targets(title, mode, rules, &kills),
        );
        model.supply(
            oag_ui::menu::ValueSource::ScoreTargets,
            &crate::rules_row::score_targets(title, mode, rules, &[]),
        );
        let rows = setting_rows(&model);
        assert!(!rows.contains(&"race.kill_target"), "{rows:?}");
        assert_eq!(shown(&model, "race.score_target"), "200");
        let target = model
            .page()
            .entries
            .iter()
            .find_map(|entry| match entry {
                oag_ui::menu::Entry::Choice {
                    setting, values, ..
                } if setting == "race.score_target" => Some(values.len()),
                _ => None,
            })
            .unwrap();
        assert_eq!(target, 21, "HD's slider: 200 to 600 by 20");
    }
}
