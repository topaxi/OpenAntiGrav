//! The menu definition this build ships: that it parses, that every page can
//! be left, and that every row on it offers only values the game will accept.
//!
//! Split out of `oag-ui`'s own `menu/tests.rs` under the file-length rule in
//! `scripts/check-file-size.py` - and, unlike its siblings that stayed there,
//! moved to the composition root's own integration tests rather than with it:
//! checking the shipped definition against `oag_game::settings`/`perf`/`audio`
//! is an assertion that both crates state the same values, which only a
//! crate that can see both can make.

use oag_ui::menu::*;

/// The definition this build actually ships. Every test that can use it
/// does, so the file is exercised rather than a fixture standing in for it.
fn built_in() -> Definition {
    Definition::built_in(&oag_ui::language::StringTable::default())
        .expect("the built-in menu must parse")
}

/// The check that runs in CI. Unlike most of this repository's interesting
/// tests it needs no disc image, because the thing under test is ours.
#[test]
fn the_shipped_definition_is_internally_consistent() {
    let definition = built_in();
    assert!(!definition.pages.is_empty(), "a menu with no pages");
    definition.check().expect("reachability");

    for page in &definition.pages {
        assert!(!page.entries.is_empty(), "page {:?} has no rows", page.id);
        for entry in &page.entries {
            assert!(
                !entry.label().is_empty(),
                "page {:?} has an unlabelled row",
                page.id
            );
        }
    }
}

/// A row that names a `string_id` gets the table's answer, and its own
/// `label` when the table has nothing.
///
/// **The second half of this used to assert the opposite** - that a missing
/// id showed the *id* - on the argument that the id space is the disc's own.
/// The pilot editor's rows are the first in this build to name an id, those
/// ids are ours, and only `english.toml` carries them: under that rule a
/// French player read `OAG_PILOT_RENAME` off a row whose `label` says
/// `RENAME`. See `resolve`'s own comment for the whole reversal.
#[test]
fn a_string_id_is_resolved_against_the_table_parse_is_given() {
    let text = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"
[[page]]
id = "main"
[[page.entry]]
kind = "back"
label = "IGNORED"
string_id = "MENU_BACK"
"#;
    let found = oag_ui::language::StringTable::from_xml(
        r#"<StringTable><Entry ID="MENU_BACK" String="RETOUR"></Entry></StringTable>"#,
    );
    let definition = Definition::parse(text, &found).expect("parse");
    assert_eq!(definition.pages[0].entries[0].label(), "RETOUR");

    let absent = oag_ui::language::StringTable::default();
    let definition = Definition::parse(text, &absent).expect("parse");
    assert_eq!(
        definition.pages[0].entries[0].label(),
        "IGNORED",
        "no table has this id, so the row's own label is what a player sees - \
         showing the id would put OAG_PILOT_RENAME on screen in every language \
         but English"
    );
}

/// A page's own `title_string_id` is resolved the same way a row's
/// `string_id` is - one shared fallback rule, `resolved`, for both.
#[test]
fn a_title_string_id_is_resolved_against_the_table_parse_is_given() {
    let text = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
root = "main"
[[page]]
id = "main"
title = "IGNORED"
title_string_id = "PAGE_TITLE"
[[page.entry]]
kind = "back"
label = "BACK"
"#;
    let found = oag_ui::language::StringTable::from_xml(
        r#"<StringTable><Entry ID="PAGE_TITLE" String="TITRE"></Entry></StringTable>"#,
    );
    let definition = Definition::parse(text, &found).expect("parse");
    assert_eq!(definition.pages[0].title, "TITRE");

    let absent = oag_ui::language::StringTable::default();
    let definition = Definition::parse(text, &absent).expect("parse");
    assert_eq!(
        definition.pages[0].title, "IGNORED",
        "no table has this id, so the page's own title is what a player sees"
    );
}

/// Every page except the root must offer a way out, or a player who opens
/// it with a keyboard that has no cancel key is stuck in it. The root's way
/// out is `quit`, which is an action rather than a `back`.
#[test]
fn every_page_can_be_left_from_its_own_rows() {
    let definition = built_in();
    for (index, page) in definition.pages.iter().enumerate() {
        let leaves = page.entries.iter().any(|entry| {
            matches!(entry, Entry::Back { .. })
                || matches!(entry, Entry::Run { action, .. } if *action == Action::Quit)
        });
        assert!(
            leaves || index == definition.root,
            "page {:?} has no way back",
            page.id
        );
    }
}

/// The one class of mistake the format check cannot see: a `choice` whose
/// values are spelled by hand and drift from the list the game will accept.
/// Both of these fail at *race load*, deep inside an archive lookup, with a
/// message about a missing WAD entry - so they are pinned here, where the
/// message names the menu.
///
/// **Every matching row, not the first.** This used to `find_map`, which only
/// ever reached the RACE page's `race.class` row and left a two-title race page's own
/// copy of the same setting unchecked - so a change to one and not the other
/// passed silently. `race.class` is authored twice on purpose, with two
/// different value sources, which is exactly the shape that needs all of them
/// looked at.
#[test]
fn the_race_page_offers_only_teams_and_classes_the_game_accepts() {
    let definition = built_in();
    let rows = |setting: &str| -> Vec<Vec<String>> {
        let found: Vec<Vec<String>> = definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter_map(|entry| match entry {
                Entry::Choice {
                    setting: key,
                    values,
                    ..
                } if key == setting => {
                    Some(values.iter().map(|value| value.value.clone()).collect())
                }
                _ => None,
            })
            .collect();
        assert!(!found.is_empty(), "no choice edits {setting:?}");
        found
    };

    for values in rows("race.team") {
        assert!(
            values.is_empty(),
            "the team row must be supplied, not spelled: the roster is what \
             the source offers plus what a mounted pack adds, and no list in \
             this repository can know either"
        );
    }

    // The same argument, reached later and for a different reason: the ladder
    // is a property of the *release*. Wipeout Pure's per-team
    // `handlingstats.xml` authors five `<Class>` rungs where Pulse's authors
    // four, so a hand-spelled list would be either wrong for Pure or silently
    // reused as if someone had measured it.
    //
    // The row is supplied rather than spelled: the RACE page offers the booted
    // title's own ladder (a mod page's `speed_classes_union` row offers the union
    // across every title this machine can open). It may not carry a hand-written
    // list again.
    let class_rows = rows("race.class");
    assert_eq!(
        class_rows.len(),
        1,
        "the RACE page authors a race.class row"
    );
    for values in class_rows {
        assert!(
            values.is_empty(),
            "the speed-class row must be supplied, not spelled: the ladder is \
             the title's own, and Pure authors five rungs where Pulse authors \
             four"
        );
    }
}

/// The RACE page's VARIANT row exists for a title with a variant axis and is
/// dropped for one without. **Wipeout Pure authors neither `team_variants`
/// nor `guest_roster` nor `hull_variants` on any team**, so the row would
/// draw permanently empty and unusable there. **Wipeout Pulse authors none of
/// the first two, but does author the third** - see
/// `oag_title::race::HullVariant`'s own doc comment for the evidence - so its
/// row stays.
#[test]
fn the_race_variant_row_is_dropped_for_a_title_with_no_variant_axis() {
    let variant_rows = |definition: &Definition, page_id: &str, setting: &str| {
        definition
            .pages
            .iter()
            .filter(|page| page.id == page_id)
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some(setting))
            .count()
    };

    let mut pulse = built_in();
    pulse.drop_unavailable_race_variant(oag_pulse::TITLE);
    assert_eq!(
        variant_rows(&pulse, "race", "race.variant"),
        1,
        "Wipeout Pulse authors a real Normal/Concept hull_variants axis"
    );

    let mut pure = built_in();
    pure.drop_unavailable_race_variant(oag_pure::TITLE);
    assert_eq!(
        variant_rows(&pure, "race", "race.variant"),
        0,
        "Wipeout Pure has no variant axis on any team"
    );

    let mut hd = built_in();
    hd.drop_unavailable_race_variant(oag_hd::TITLE);
    assert_eq!(
        variant_rows(&hd, "race", "race.variant"),
        1,
        "Wipeout HD/Fury's twelve teams carry a variant axis"
    );
}

/// The BOOST ZOOM row is offered where HD's ring can be borrowed - Pulse and Pure - and
/// absent on HD (its own ring is always on) and on 2048 and Omega (unread).
#[test]
fn the_boost_zoom_row_is_dropped_where_the_ring_cannot_be_borrowed() {
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some("graphics.boost_zoom"))
            .count()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, 1),
        (oag_pure::TITLE, 1),
        (oag_hd::TITLE, 0),
    ] {
        let mut definition = built_in();
        assert_eq!(rows(&definition), 1, "the definition ships the row");
        definition.drop_unavailable_boost_zoom(title);
        assert_eq!(rows(&definition), offered, "{}", title.name);
    }
}

/// The WINGTIP CONTRAILS row is offered on the titles with no contrails of their own (Pulse,
/// Pure) and dropped on those that lay them (HD, 2048, Omega).
#[test]
fn the_wingtip_contrails_row_is_offered_only_where_the_original_has_none() {
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some("graphics.wingtip_contrails"))
            .count()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, 1),
        (oag_pure::TITLE, 1),
        (oag_hd::TITLE, 0),
        (oag_omega::TITLE, 0),
        (oag_2048::TITLE, 0),
    ] {
        let mut definition = built_in();
        assert_eq!(rows(&definition), 1, "the definition ships the row");
        definition.drop_unavailable_wingtip_contrails(title);
        assert_eq!(rows(&definition), offered, "{}", title.name);
    }
}

/// The OWN SHIELD row is offered on the titles whose original draws a shield of another look
/// (Pulse, Pure) and dropped on those that draw the HD-style one (HD, 2048, Omega).
#[test]
fn the_own_shield_row_is_offered_only_where_the_original_draws_another_look() {
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some("graphics.own_shield"))
            .count()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, 1),
        (oag_pure::TITLE, 1),
        (oag_hd::TITLE, 0),
        (oag_omega::TITLE, 0),
        (oag_2048::TITLE, 0),
    ] {
        let mut definition = built_in();
        assert_eq!(rows(&definition), 1, "the definition ships the row");
        definition.drop_unavailable_own_shield(title);
        assert_eq!(rows(&definition), offered, "{}", title.name);
    }
}

/// The CHASE CAMERA row is offered where the original's far rig sinks its eye (Pulse, Pure),
/// directly under CAMERA VIEW, and dropped where it does not (HD, Omega, 2048).
#[test]
fn the_chase_camera_row_is_offered_only_where_the_originals_far_eye_sinks() {
    let settings_on_graphics = |definition: &Definition| -> Vec<String> {
        definition
            .page("graphics")
            .expect("graphics page")
            .entries
            .iter()
            .filter_map(|entry| entry.setting().map(str::to_string))
            .collect()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, true),
        (oag_pure::TITLE, true),
        (oag_hd::TITLE, false),
        (oag_omega::TITLE, false),
        (oag_2048::TITLE, false),
    ] {
        let mut definition = built_in();
        definition.drop_unavailable_chase_camera(title);
        let settings = settings_on_graphics(&definition);
        let view = settings
            .iter()
            .position(|s| s == "graphics.camera_view")
            .expect("CAMERA VIEW");
        assert_eq!(
            settings
                .get(view + 1)
                .is_some_and(|s| s == "graphics.chase_camera"),
            offered,
            "{}",
            title.name
        );
    }
}

/// The TRAIL ORDER row is offered where the ribbon is the PSP preset (Pulse, Pure)
/// and dropped where it is not (HD, Omega, 2048), and it offers every order.
#[test]
fn the_trail_order_row_is_offered_only_on_the_psp_ribbon() {
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some("graphics.trail_order"))
            .count()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, 1),
        (oag_pure::TITLE, 1),
        (oag_hd::TITLE, 0),
        (oag_omega::TITLE, 0),
        (oag_2048::TITLE, 0),
    ] {
        let mut definition = built_in();
        assert_eq!(rows(&definition), 1, "the definition ships the row");
        definition.drop_unavailable_trail_order(title);
        assert_eq!(rows(&definition), offered, "{}", title.name);
    }
}

/// The SCENERY SORT row is offered where the circuit is the PSP preset (Pulse, Pure)
/// and dropped where it is not (HD, Omega, 2048).
#[test]
fn the_scenery_sort_row_is_offered_only_on_the_psp_circuit() {
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some("graphics.scenery_sort"))
            .count()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, 1),
        (oag_pure::TITLE, 1),
        (oag_hd::TITLE, 0),
        (oag_omega::TITLE, 0),
        (oag_2048::TITLE, 0),
    ] {
        let mut definition = built_in();
        assert_eq!(rows(&definition), 1, "the definition ships the row");
        definition.drop_unavailable_scenery_sort(title);
        assert_eq!(rows(&definition), offered, "{}", title.name);
    }
}

/// The TRAIL LENGTH row is offered where the ribbon is the PSP preset (Pulse, Pure)
/// and dropped where it is not (HD, Omega, 2048).
#[test]
fn the_trail_length_row_is_offered_only_on_the_psp_ribbon() {
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some("graphics.trail_length"))
            .count()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, 1),
        (oag_pure::TITLE, 1),
        (oag_hd::TITLE, 0),
        (oag_omega::TITLE, 0),
        (oag_2048::TITLE, 0),
    ] {
        let mut definition = built_in();
        assert_eq!(rows(&definition), 1, "the definition ships the row");
        definition.drop_unavailable_trail_length(title);
        assert_eq!(rows(&definition), offered, "{}", title.name);
    }
}

/// The WEATHER row is offered where the weather is played (Pulse) and dropped
/// elsewhere, and it offers every setting.
#[test]
fn the_weather_row_is_offered_only_where_the_weather_is_played() {
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some("graphics.weather"))
            .count()
    };
    for (title, offered) in [
        (oag_pulse::TITLE, 1),
        (oag_pure::TITLE, 0),
        (oag_hd::TITLE, 0),
        (oag_omega::TITLE, 0),
        (oag_2048::TITLE, 0),
    ] {
        let mut definition = built_in();
        assert_eq!(rows(&definition), 1, "the definition ships the row");
        definition.drop_unavailable_weather(title);
        assert_eq!(rows(&definition), offered, "{}", title.name);
    }
}

/// The RUMBLE row offers `original` only where the original plays patterns (HD and
/// Omega), and every other value everywhere. Its values are `oag_input::rumble::Mode`.
#[test]
fn the_rumble_row_offers_original_only_where_the_original_plays_patterns() {
    let values = |definition: &Definition| -> Vec<String> {
        let mut found = Vec::new();
        for entry in definition.pages.iter().flat_map(|page| page.entries.iter()) {
            if let oag_ui::menu::Entry::Choice {
                setting, values, ..
            } = entry
                && setting == "controls.rumble"
            {
                found.extend(values.iter().map(|choice| choice.value.clone()));
            }
        }
        found
    };
    let every: Vec<String> = oag_input::rumble::Mode::ALL
        .iter()
        .map(|mode| mode.name().to_string())
        .collect();
    let without: Vec<String> = every
        .iter()
        .filter(|name| *name != "original")
        .cloned()
        .collect();
    for (title, offered) in [
        (oag_pulse::TITLE, &without),
        (oag_pure::TITLE, &without),
        (oag_hd::TITLE, &every),
        (oag_omega::TITLE, &every),
        (oag_2048::TITLE, &without),
    ] {
        let mut definition = built_in();
        assert_eq!(
            values(&definition),
            every,
            "the definition ships every value"
        );
        definition.drop_unavailable_rumble_original(title);
        assert_eq!(&values(&definition), offered, "{}", title.name);
    }
}

/// The HUD STYLE row is offered on every title but Pulse, whose DYNAMIC HUD already hides
/// the HUD, and holds the title's skins and then `OFF`.
#[test]
fn the_hud_style_row_offers_each_titles_skins_and_off() {
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| entry.setting() == Some("display.hud_style"))
            .count()
    };
    let retro = ["2097", "WIP3OUT", "OFF"];
    for (title, offered) in [
        (oag_pulse::TITLE, vec![]),
        (oag_pure::TITLE, vec!["PURE", "OFF"]),
        (oag_2048::TITLE, [&["2048"][..], &retro].concat()),
        (oag_hd::TITLE, [&["HD"][..], &retro].concat()),
        (oag_omega::TITLE, [&["HD"][..], &retro].concat()),
    ] {
        let mut definition = built_in();
        assert_eq!(rows(&definition), 1, "the definition ships the row");
        definition.drop_unavailable_hud_style(title);
        assert_eq!(
            rows(&definition),
            usize::from(!offered.is_empty()),
            "{}",
            title.name
        );
        let values: Vec<_> = oag_ui::menu::hud_style_choices(title, &Default::default(), |_| true)
            .into_iter()
            .map(|choice| choice.value)
            .collect();
        assert_eq!(values, offered, "{}", title.name);
    }
}

/// The DYNAMIC HUD row holds Pulse's four entries on Pulse, whose options list them, and
/// `default` and `concave` on every other title (Pulse's warp offered on every HUD).
#[test]
fn the_dynamic_hud_row_offers_the_disc_list_on_pulse_and_concave_everywhere() {
    let values = |definition: &Definition| -> Vec<String> {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter_map(|entry| match entry {
                oag_ui::menu::Entry::Choice {
                    setting, values, ..
                } if setting == "display.dynamic_hud" => Some(values),
                _ => None,
            })
            .flat_map(|values| values.iter().map(|choice| choice.value.clone()))
            .collect()
    };
    for title in [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_omega::TITLE,
        oag_2048::TITLE,
    ] {
        let mut definition = built_in();
        definition.drop_unavailable_dynamic_hud(title);
        let expected: &[&str] = if title.hud_art.dynamic_hud.is_some() {
            &["default", "concave", "flat", "off"]
        } else {
            &["default", "concave"]
        };
        assert_eq!(values(&definition), expected, "{}", title.name);
    }
    let list = oag_pulse::TITLE
        .hud_art
        .dynamic_hud
        .expect("Pulse's list")
        .value;
    assert!(list.default_bends_in_cockpit);
    for (choice, entry) in oag_display::display::DynamicHud::ALL
        .into_iter()
        .zip(list.entries)
    {
        assert_eq!(
            entry.trim_start_matches("FE_").to_ascii_lowercase(),
            choice.name(),
            "the disc's list order"
        );
    }
    assert_eq!(list.off, "FE_OFF");
}

/// Android drops QUIT (a phone app is left, not quit); every other row stays.
#[test]
fn drop_quit_removes_only_the_quit_rows() {
    let quits = |definition: &Definition| {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| {
                matches!(
                    entry,
                    Entry::Run {
                        action: Action::Quit,
                        ..
                    }
                )
            })
            .count()
    };
    let rows = |definition: &Definition| {
        definition
            .pages
            .iter()
            .map(|page| page.entries.len())
            .sum::<usize>()
    };
    let full = built_in();
    let mut android = built_in();
    android.drop_quit();
    assert!(quits(&full) > 0, "the built-in menu offers QUIT");
    assert_eq!(quits(&android), 0);
    assert_eq!(rows(&full) - rows(&android), quits(&full));
}

/// The mode row is supplied rather than spelled, so what it must agree with
/// is `mode_choices`, not a list in the definition file.
#[test]
fn the_supplied_mode_rows_are_exactly_the_modes_the_game_has() {
    let strings = oag_ui::language::StringTable::default();
    // HD names every mode's data, Detonator's included; where it all resolves it offers them all.
    let (every, none) = (|_: &str| true, |_: &str| false);
    let offered = oag_raceplay::catalogue::modes::offered_where(oag_hd::TITLE, &every);
    let stored: Vec<String> = mode_choices(&strings, &offered)
        .into_iter()
        .map(|choice| choice.value)
        .collect();
    assert_eq!(
        stored,
        oag_race::Mode::ALL
            .iter()
            .map(|mode| mode.name().to_string())
            .collect::<Vec<_>>(),
        "the supplied rows and Mode::ALL must be one list, in the same order"
    );
    // Pure ships no Detonator and names none, so its row never offers one. Pulse names its own
    // (`docs/gameplay/detonator-pulse.md`), offered only where that data resolves.
    let detonator = |title, holds: &dyn Fn(&str) -> bool| {
        oag_raceplay::catalogue::modes::offered_where(title, holds)
            .contains(&oag_race::Mode::Detonator)
    };
    assert!(detonator(oag_pulse::TITLE, &every));
    assert!(!detonator(oag_pulse::TITLE, &none));
    assert!(!detonator(oag_pure::TITLE, &every));
}

#[test]
fn a_mode_label_is_the_head_of_the_discs_event_text() {
    let strings = oag_ui::language::StringTable::from_xml(
        r#"<StringTable>
             <Entry ID="MSC_EVENT_ZONE" String="Zone: your ship accelerates automatically and the top speed increases."></Entry>
           </StringTable>"#,
    );
    assert_eq!(mode_label(oag_race::Mode::Zone, &strings), "Zone");
}

/// Three ways the disc can fail to yield a label, all of which have to end
/// with a readable row rather than a paragraph or a blank.
#[test]
fn a_mode_label_falls_back_rather_than_printing_prose() {
    let absent = oag_ui::language::StringTable::default();
    assert_eq!(
        mode_label(oag_race::Mode::TimeTrial, &absent),
        oag_race::Mode::TimeTrial.fallback_label()
    );

    let no_colon = oag_ui::language::StringTable::from_xml(
        r#"<StringTable>
             <Entry ID="MSC_EVENT_TT" String="Beat the clock in this solo race and make every corner count"></Entry>
           </StringTable>"#,
    );
    assert_eq!(
        mode_label(oag_race::Mode::TimeTrial, &no_colon),
        oag_race::Mode::TimeTrial.fallback_label(),
        "a description with no colon put its whole first clause in the row"
    );

    let empty = oag_ui::language::StringTable::from_xml(
        r#"<StringTable>
             <Entry ID="MSC_EVENT_SL" String=": focus all your efforts"></Entry>
           </StringTable>"#,
    );
    assert_eq!(
        mode_label(oag_race::Mode::SpeedLap, &empty),
        oag_race::Mode::SpeedLap.fallback_label()
    );
}

/// `oag_race::Mode::fallback_label` is hardcoded English, and the invented-UI-text
/// thread names that as a gap - but `mode_label` already reads through the
/// same merged table [`oag_ui::strings::overlay`] writes a project override
/// into, so naming [`oag_race::Mode::string_id`] in a project file already
/// overrides the fallback with no further wiring, even with no disc entry at
/// all. `oag_ui::language::load::load_strings` is what performs the merge at boot; this proves
/// the read side alone, beside the disc-absent case the test above proves.
#[test]
fn a_project_override_of_a_mode_id_wins_over_the_hardcoded_fallback() {
    let mut strings = oag_ui::language::StringTable::default();
    strings.merge(std::collections::HashMap::from([(
        oag_race::Mode::TimeTrial.string_id().to_string(),
        "AGAINST THE CLOCK".to_string(),
    )]));
    assert_eq!(
        mode_label(oag_race::Mode::TimeTrial, &strings),
        "AGAINST THE CLOCK"
    );
}

/// `every_settings_row_is_one_the_game_seeds` skips any page that is not
/// `display` or `graphics`, so the race rows are not covered by it. The mode
/// row is the one that would break silently: a `choice` whose setting nothing
/// seeds opens on whatever the file happens to hold rather than on the saved
/// value.
#[test]
fn the_mode_row_is_seeded_by_the_settings_module() {
    let settings = oag_game::settings::Settings::default();
    let seeds = oag_game::settings::menu_seeds(
        &settings,
        oag_mesh_render::mesh_render::Anisotropy::default(),
        oag_pulse::TITLE,
        oag_disc::Platform::Psp,
    );
    assert!(
        seeds.iter().any(|(key, _)| *key == "race.mode"),
        "nothing seeds race.mode, so the menu cannot open on the saved mode"
    );
}

/// Every row on the CONTROLS page is seeded, for the same reason the mode row
/// above needs its own test: `every_settings_row_is_one_the_game_seeds` sweeps
/// `display` and `graphics` and nothing else.
///
/// Written as a sweep of the page rather than as two named rows so that a row
/// added later is covered the day it lands. TRIGGER SENSITIVITY is the one that
/// would break quietly - an unseeded `choice` opens on its list's *first* value,
/// so it would read 50 whatever the file said, and the first press would move a
/// player at 100 straight to 75.
#[test]
fn every_controls_row_is_seeded_by_the_settings_module() {
    let definition = built_in();
    let page = definition
        .pages
        .iter()
        .find(|page| page.id == "controls")
        .expect("a controls page");
    let seeds = oag_game::settings::menu_seeds(
        &oag_game::settings::Settings::default(),
        oag_mesh_render::mesh_render::Anisotropy::default(),
        oag_pulse::TITLE,
        oag_disc::Platform::Psp,
    );

    for entry in &page.entries {
        let Some(setting) = entry.setting() else {
            continue;
        };
        assert!(
            seeds.iter().any(|(seeded, _)| *seeded == setting),
            "{setting} is on the controls page and is not seeded"
        );
    }
}

/// The sensitivity row offers exactly the percentages the type does.
///
/// The list is in `assets/ui/menu.toml` and the values it must agree with are
/// `settings::TriggerSensitivity::OFFERED`. A spare value in the row is a
/// choice that fails to apply, and a missing one is a setting a player cannot
/// reach from the menus at all.
#[test]
fn the_sensitivity_row_offers_what_the_type_offers() {
    let definition = built_in();
    let page = definition
        .pages
        .iter()
        .find(|page| page.id == "controls")
        .expect("a controls page");
    let offered: Vec<String> = oag_game::settings::TriggerSensitivity::OFFERED
        .iter()
        .map(ToString::to_string)
        .collect();

    let values: Vec<String> = page
        .entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Choice {
                setting, values, ..
            } if setting == "controls.trigger_sensitivity" => {
                Some(values.iter().map(|v| v.value.clone()).collect())
            }
            _ => None,
        })
        .expect("a trigger sensitivity row");
    assert_eq!(values, offered);
}

/// The RACE page opens on a time trial, and that is what the row's *first*
/// value plus the settings default together have to say. Either one alone
/// would leave the other free to drift.
#[test]
fn the_mode_row_starts_on_the_time_trial() {
    let definition = built_in();
    let race = definition
        .pages
        .iter()
        .find(|page| page.id == "race")
        .expect("a race page");
    let source = race
        .entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Choice {
                setting, source, ..
            } if setting == "race.mode" => Some(*source),
            _ => None,
        })
        .expect("a mode row");
    assert_eq!(
        source,
        Some(ValueSource::RaceModes),
        "the mode row spells its values instead of taking them off the disc"
    );

    let strings = oag_ui::language::StringTable::default();
    assert_eq!(
        mode_choices(
            &strings,
            &oag_raceplay::catalogue::modes::offered_where(oag_pulse::TITLE, &|_| false)
        )
        .first()
        .map(|choice| choice.value.clone()),
        Some(oag_race::Mode::TimeTrial.name().to_string())
    );
    assert_eq!(
        oag_raceplay::settings::Race::default().mode,
        oag_race::Mode::TimeTrial.name(),
        "the row opens on a time trial but the saved default is something else"
    );
}

/// Anisotropy's values have to be exactly what `Anisotropy` parses - a typo
/// here would persist a setting the next run refuses to load.
#[test]
fn the_anisotropy_row_offers_only_levels_that_parse() {
    let definition = built_in();
    let Some(Entry::Choice { values, .. }) = definition
        .pages
        .iter()
        .flat_map(|page| page.entries.iter())
        .find(|entry| entry.setting() == Some("graphics.anisotropy"))
    else {
        panic!("nothing edits graphics.anisotropy");
    };
    for option in values {
        option
            .value
            .parse::<oag_mesh_render::mesh_render::Anisotropy>()
            .unwrap_or_else(|e| panic!("{:?}: {e}", option.value));
    }
}

/// The same drift guard as the one above, for every row on DISPLAY and
/// GRAPHICS. A value here that `display` cannot parse would be ignored at
/// runtime with a message, which is the failure a player meets as "this row
/// does nothing".
#[test]
fn the_two_settings_pages_offer_only_values_that_parse() {
    use oag_display::display::{
        Aspect, BoostFovKick, Brightness, CameraView, ChaseCamera, Fov, Gamma, WindowMode,
    };
    let definition = built_in();
    let values = |setting: &str| -> Vec<String> {
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .find(|entry| entry.setting() == Some(setting))
            .and_then(|entry| match entry {
                Entry::Choice { values, .. } => {
                    Some(values.iter().map(|v| v.value.clone()).collect())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no choice edits {setting:?}"))
    };

    let aspects = values("display.aspect");
    for name in &aspects {
        name.parse::<Aspect>().unwrap_or_else(|e| panic!("{e}"));
    }
    assert_eq!(
        aspects.len(),
        Aspect::ALL.len(),
        "every aspect should be offerable"
    );

    let modes = values("display.window_mode");
    for name in &modes {
        name.parse::<WindowMode>().unwrap_or_else(|e| panic!("{e}"));
    }
    assert_eq!(modes.len(), WindowMode::ALL.len());

    let scales: Vec<oag_display::display::Scale> = values("graphics.render_scale")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        scales,
        oag_display::display::Scale::OFFERED,
        "the render-scale rows and `Scale::OFFERED` must be one list"
    );

    let reconstructions: Vec<oag_display::display::Reconstruction> =
        values("graphics.reconstruction")
            .iter()
            .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
            .collect();
    assert_eq!(
        reconstructions,
        oag_display::display::Reconstruction::ALL,
        "the reconstruction rows and `Reconstruction::ALL` must be one list"
    );

    let sharpness: Vec<oag_display::display::Sharpness> = values("graphics.upscale_sharpness")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        sharpness,
        oag_display::display::Sharpness::OFFERED,
        "the sharpness rows and `Sharpness::OFFERED` must be one list"
    );

    // Supplied per device rather than spelled, so the row is pinned to the
    // levels an adapter with every count would be offered.
    assert_eq!(
        oag_display::display::Msaa::offered(&[1, 2, 4, 8, 16]),
        oag_display::display::Msaa::ALL,
        "every MSAA level needs a sample count an adapter can report"
    );

    let texture_detail: Vec<oag_mesh_render::mesh_render::TextureDetail> =
        values("graphics.texture_detail")
            .iter()
            .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
            .collect();
    assert_eq!(
        texture_detail,
        oag_mesh_render::mesh_render::TextureDetail::ALL,
        "the TEXTURE DETAIL rows and `TextureDetail::ALL` must be one list"
    );

    let trail_order: Vec<oag_display::display::TrailOrder> = values("graphics.trail_order")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        trail_order,
        oag_display::display::TrailOrder::ALL,
        "the TRAIL ORDER rows and `TrailOrder::ALL` must be one list"
    );

    let scenery_sort: Vec<oag_display::display::ScenerySort> = values("graphics.scenery_sort")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        scenery_sort,
        oag_display::display::ScenerySort::ALL,
        "the SCENERY SORT rows and `ScenerySort::ALL` must be one list"
    );

    let trail_length: Vec<oag_display::display::TrailLength> = values("graphics.trail_length")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        trail_length,
        oag_display::display::TrailLength::ALL,
        "the TRAIL LENGTH rows and `TrailLength::ALL` must be one list"
    );

    let weather: Vec<oag_display::display::Weather> = values("graphics.weather")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        weather,
        oag_display::display::Weather::ALL,
        "the WEATHER rows and `Weather::ALL` must be one list"
    );

    let overlays: Vec<oag_present::perf::Overlay> = values("graphics.perf_overlay")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        overlays,
        oag_present::perf::Overlay::ALL,
        "the overlay rows and `Overlay::ALL` must be one list"
    );

    let limits: Vec<oag_present::perf::FrameLimit> = values("display.frame_limit")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    let mut offered = oag_present::perf::FrameLimit::OFFERED.to_vec();
    offered.push(oag_present::perf::FrameLimit::FOLLOW_DISPLAY);
    assert_eq!(
        limits, offered,
        "the frame-limit rows are `FrameLimit::OFFERED` then `refresh_rate`"
    );

    let vsync: Vec<oag_present::perf::Vsync> = values("display.vsync")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        vsync,
        oag_present::perf::Vsync::ALL,
        "the vsync rows and `Vsync::ALL` must be one list"
    );

    let brightness: Vec<Brightness> = values("display.brightness")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        brightness,
        Brightness::OFFERED,
        "the brightness rows and `Brightness::OFFERED` must be one list"
    );

    let gamma: Vec<Gamma> = values("display.gamma")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        gamma,
        Gamma::OFFERED,
        "the gamma rows and `Gamma::OFFERED` must be one list"
    );

    let music: Vec<oag_sound::Volume> = values("audio.music_volume")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        music,
        oag_sound::Volume::OFFERED,
        "the music-volume rows and `Volume::OFFERED` must be one list"
    );

    let fov: Vec<Fov> = values("graphics.fov")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        fov,
        Fov::OFFERED,
        "the field-of-view rows and `Fov::OFFERED` must be one list"
    );

    let boost_fov_kick: Vec<BoostFovKick> = values("graphics.boost_fov_kick")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        boost_fov_kick,
        BoostFovKick::OFFERED,
        "the boost-fov-kick rows and `BoostFovKick::OFFERED` must be one list"
    );

    // And this one is stronger than the others in the list: `CameraView::ALL`
    // is the *recovered cycle order*, so a row list that merely held the same
    // three values in a different order would put the menu and the in-race
    // cycle button out of step. Equality of the sequences is what rules that
    // out.
    let camera_view: Vec<CameraView> = values("graphics.camera_view")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        camera_view,
        CameraView::ALL,
        "the camera-view rows and `CameraView::ALL` must be one list, in the cycle's order"
    );

    let chase_camera: Vec<ChaseCamera> = values("graphics.chase_camera")
        .iter()
        .map(|name| name.parse().unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert_eq!(
        chase_camera,
        ChaseCamera::ALL,
        "OPENANTIGRAV first, then ORIGINAL"
    );
}

/// Every row that edits a setting has to be one `apply_setting` handles and
/// `menu_seeds` fills in, or it is a row that moves and does nothing - which
/// is the failure this whole file is arranged to prevent.
///
/// Checked against the seeds rather than against `app.rs`, which this
/// crate's library half cannot see: a setting the seeds do not know would
/// also open its row on the list's first option instead of the player's
/// own value, so the two lists have to agree anyway.
///
/// **Every page, not two of them.** This swept `display` and `graphics` only
/// until 2026-08-24, and `audio.sfx_volume` sat unseeded on the AUDIO page for
/// as long as the row existed - reading `0` at every setting, because that is
/// the head of its own value list. A guard that covers the pages somebody
/// happened to be working on is a guard that lets the next page through.
#[test]
fn every_settings_row_is_one_the_game_seeds() {
    let definition = built_in();
    // With a language picked, because `menu_seeds` only offers that key once
    // one has been - and the LANGUAGE row exists whether or not it has.
    let settings = oag_game::settings::Settings {
        language: Some("English".to_string()),
        ..Default::default()
    };
    let seeded: Vec<&str> = oag_game::settings::menu_seeds(
        &settings,
        oag_mesh_render::mesh_render::Anisotropy::default(),
        oag_pulse::TITLE,
        oag_disc::Platform::Psp,
    )
    .into_iter()
    .map(|(setting, _)| setting)
    .collect();

    // The AI PILOTS page's own four rows are not settings at all - which
    // pilot and which axis are on screen is not persisted, so nothing in
    // `settings::menu_seeds` could know them (see `oag_raceplay::pilots`'s own
    // module doc on why a pilot file is not a setting). They are supplied
    // and seeded by `Session::supply_pilot_menu`/`resupply_pilot_bounds`
    // instead. Exempted by name rather than by page, so an ordinary setting
    // later added to this same page still has to earn its place here.
    const PILOT_EDITOR_ROWS: [&str; 4] =
        ["pilot.selected", "pilot.axis", "pilot.low", "pilot.high"];

    for page in &definition.pages {
        for (entry, meta) in page.entries.iter().zip(&page.meta) {
            // A row only a named host shows is that host's to seed.
            let Some(setting) = entry.setting().filter(|_| !meta.only_where_named) else {
                continue;
            };
            // The web's own rows are dropped on a desktop and seeded only there.
            // The REPLAYS page's REPLAY row only says which file the rows under it are about;
            // the files are listed each time the menus open (`Session::replay_choices`).
            // The mod detail page's MOD row only says which mod the rows under it are about, and
            // its ENABLED row is seeded from `[mods] disabled` for that mod
            // (`oag_game::mods::resupply_switch`), not from a key of its own. The MODS list's
            // template row is replaced by one row per mod, each holding that mod's switch
            // (`oag_game::mods::expand`). The ORDER row is seeded from the load order by the
            // same `resupply_switch`.
            // BENCHMARK OPTIONS rows are seeded when that page opens, and store nothing; a
            // LICENCES row only opens a text (`oag_ui_screens::licences`).
            if PILOT_EDITOR_ROWS.contains(&setting)
                || setting.starts_with("benchmark.")
                || setting == oag_game::mods::SELECTED
                || setting == oag_game::mods::ENABLED
                || setting == oag_game::mods::ORDER
                || [oag_game::mods::ITEM, oag_ui_screens::licences::ITEM].contains(&setting)
                || setting == oag_game::replays::page::SELECTED
                || setting == oag_game::music_pool::TEMPLATE
                || oag_game::settings::web::WEB_ONLY_ROWS.contains(&setting)
            {
                continue;
            }
            assert!(
                seeded.contains(&setting),
                "{setting} is on the {} page and is not seeded",
                page.id
            );
        }
    }

    // And the settings pages exist, so a rename in the definition cannot make
    // the loop above vacuous.
    for id in ["display", "graphics", "audio", "controls"] {
        assert!(
            definition.pages.iter().any(|page| page.id == id),
            "no {id} page"
        );
    }
}

/// The definition's own answer to "classic vsync makes the limiter
/// meaningless, and the other two modes do not".
///
/// Pinned here because the halves live in different files: the pairing is
/// asserted in `assets/ui/menu.toml`, and the loop that honours it is in
/// `app.rs` against `Vsync::paces_itself`. Both have to name the same
/// value or the row greys out at the wrong time, and a row that lost its
/// `disabled_by` altogether would still parse.
#[test]
fn the_frame_limit_is_disabled_by_classic_vsync_alone() {
    let definition = built_in();
    let entry = definition
        .pages
        .iter()
        .flat_map(|page| page.entries.iter())
        .find(|entry| entry.setting() == Some("display.frame_limit"))
        .expect("nothing edits graphics.frame_limit");
    let condition = entry.disabled_by().expect("the limiter has a condition");
    assert_eq!(condition.setting, "display.vsync");
    assert_eq!(condition.values, vec![Value::Text("on".to_string())]);

    // The same value from the other side, so the menu and the loop cannot
    // drift into disagreeing about which mode paces itself.
    let [Value::Text(name)] = condition.values.as_slice() else {
        panic!("the vsync row stores one text value");
    };
    let mode: oag_present::perf::Vsync = name.parse().expect("a real vsync mode");
    assert!(mode.paces_itself());
    for other in oag_present::perf::Vsync::ALL {
        assert_eq!(
            other.paces_itself(),
            other == mode,
            "{other} is the wrong side of the condition"
        );
    }
}

/// The RACE page's TEAM, VARIANT and TRACK rows exist only on a title whose
/// front end has no selection screens of its own. Wipeout Pulse's race box
/// picks all three on `Track Creation` and `Team Selection`
/// (`docs/ui/selection-screens.md`), so its RACE page keeps MODE, SPEED
/// CLASS, AI DIFFICULTY, START and BACK and nothing that those screens
/// already ask. Pure's own `Track Selection`/`Team Selection` picked up the
/// same treatment 2026-09-10, once `oag_pure::FRONT_END.race_box` was wired
/// (`docs/formats/race-setup.md`); it never authored a VARIANT row to begin
/// with (`RaceDefaults::has_team_variants`). HD authors its two screens in
/// files of their own (`FrontEnd::track_select`/`team_select`, read
/// 2026-09-29) and drops the same rows; Wipeout 2048, which reads neither,
/// keeps all three.
#[test]
fn the_rows_the_selection_screens_pick_are_dropped_on_a_title_that_has_them() {
    let settings_on_race = |definition: &Definition| -> Vec<String> {
        definition
            .pages
            .iter()
            .filter(|page| page.id == "race")
            .flat_map(|page| page.entries.iter())
            .filter_map(|entry| entry.setting().map(str::to_string))
            .collect()
    };

    let mut pulse = built_in();
    pulse.drop_rows_picked_on_screen(oag_pulse::TITLE);
    let kept = settings_on_race(&pulse);
    for gone in ["race.team", "race.variant", "race.track"] {
        assert!(
            !kept.contains(&gone.to_string()),
            "{gone} stays on Pulse: {kept:?}"
        );
    }
    for stays in ["race.mode", "race.class"] {
        assert!(
            kept.contains(&stays.to_string()),
            "{stays} dropped on Pulse: {kept:?}"
        );
    }
    // The race box's own two lists are read on Pulse alone.
    for stays in ["race.kill_target", "race.weapons"] {
        assert!(
            kept.contains(&stays.to_string()),
            "{stays} dropped on Pulse"
        );
    }
    // RECORDS and a two-title race page keep their own circuit rows.
    let elsewhere = pulse
        .pages
        .iter()
        .filter(|page| page.id != "race")
        .flat_map(|page| page.entries.iter())
        .filter(|entry| entry.setting() == Some("race.track"))
        .count();
    assert!(elsewhere >= 1, "RECORDS keeps its race.track row");

    let mut pure = built_in();
    pure.drop_rows_picked_on_screen(oag_pure::TITLE);
    let kept = settings_on_race(&pure);
    for gone in ["race.team", "race.track"] {
        assert!(
            !kept.contains(&gone.to_string()),
            "{gone} stays on Pure: {kept:?}"
        );
    }
    for stays in ["race.mode", "race.class"] {
        assert!(
            kept.contains(&stays.to_string()),
            "{stays} dropped on Pure: {kept:?}"
        );
    }

    for gone in ["race.kill_target", "race.weapons"] {
        assert!(
            !settings_on_race(&pure).contains(&gone.to_string()),
            "{gone} stays on Pure, which reads no such list"
        );
    }
    // The TARGET row is the score Eliminator's: Pure ends on kills and plays no other rule set;
    // Pulse keeps the row for its FURY rule set, which hides it until FURY is picked
    // (`oag_game::rules_row::score_targets`).
    assert!(!settings_on_race(&pure).contains(&"race.score_target".to_string()));
    assert!(settings_on_race(&pulse).contains(&"race.score_target".to_string()));

    let mut hd = built_in();
    hd.drop_rows_picked_on_screen(oag_hd::TITLE);
    let kept = settings_on_race(&hd);
    assert!(
        kept.contains(&"race.score_target".to_string()),
        "TARGET stays on HD: {kept:?}"
    );
    assert!(
        !kept.contains(&"race.kill_target".to_string()),
        "KILLS goes on HD, whose Eliminations is a slider: {kept:?}"
    );
    // ZONE TARGET is Zone Battle's, stepped on HD's own Racebox slider; Pulse and Pure have no
    // Racebox for the mode.
    assert!(
        kept.contains(&"race.zone_target".to_string()),
        "ZONE TARGET stays on HD: {kept:?}"
    );
    assert!(!settings_on_race(&pure).contains(&"race.zone_target".to_string()));
    assert!(!settings_on_race(&pulse).contains(&"race.zone_target".to_string()));
    for gone in ["race.team", "race.track", "race.variant"] {
        assert!(
            !kept.contains(&gone.to_string()),
            "{gone} stays on HD: {kept:?}"
        );
    }

    let mut vita = built_in();
    vita.drop_rows_picked_on_screen(oag_2048::TITLE);
    // 2048's own Eliminator is a fixed score and its Zone Battle has no target row, but a mixed
    // room's are HD's, which have steps.
    for stays in [
        "race.team",
        "race.track",
        "race.score_target",
        "race.zone_target",
    ] {
        assert!(
            settings_on_race(&vita).contains(&stays.to_string()),
            "{stays} dropped on 2048: {:?}",
            settings_on_race(&vita)
        );
    }
}

/// The three touch rows live on their own page under CONTROLS, and a machine
/// with no touchscreen loses only the way in.
#[test]
fn the_touch_rows_sit_on_their_own_page_and_desktop_drops_the_way_in() {
    let settings = |definition: &Definition, id: &str| -> Vec<String> {
        definition
            .pages
            .iter()
            .find(|page| page.id == id)
            .unwrap_or_else(|| panic!("no page {id}"))
            .entries
            .iter()
            .filter_map(|entry| entry.setting().map(str::to_string))
            .collect()
    };
    let full = built_in();
    for key in [
        "controls.touch_scheme",
        "controls.touch_go_zones",
        "controls.touch_opacity",
    ] {
        assert!(settings(&full, "touch_controls").iter().any(|s| s == key));
        for other in ["graphics", "controls"] {
            assert!(
                !settings(&full, other).iter().any(|s| s == key),
                "{key} on {other}"
            );
        }
    }
    let way_in = |definition: &Definition| {
        let touch = definition
            .pages
            .iter()
            .position(|page| page.id == "touch_controls")
            .expect("the page");
        definition
            .pages
            .iter()
            .flat_map(|page| page.entries.iter())
            .filter(|entry| matches!(entry, Entry::Submenu { target, .. } if *target == touch))
            .count()
    };
    assert_eq!(way_in(&full), 1);
    let mut desktop = built_in();
    desktop.drop_touch_controls();
    assert_eq!(way_in(&desktop), 0);
    assert!(desktop.pages.iter().any(|page| page.id == "touch_controls"));
}

/// Head to Head on the RACE page greys WEAPONS to `Off` and AI DIFFICULTY, as the original's
/// Racebox does (PS2, seen live): its field is two craft and the weapons are locked off. KILLS
/// is Eliminator's alone. Fails on a definition that adds the mode to the row and forgets the
/// rows that follow it.
#[test]
fn head_to_head_greys_weapons_ai_difficulty_and_kills() {
    let definition = built_in();
    let hth = Value::Text("head_to_head".to_string());
    let row = |setting: &str| {
        definition
            .pages
            .iter()
            .filter(|page| page.id == "race")
            .flat_map(|page| page.entries.iter())
            .find(|entry| entry.setting() == Some(setting))
            .unwrap_or_else(|| panic!("the RACE page has no {setting} row"))
    };
    let weapons = row("race.weapons");
    let pin = weapons
        .pins()
        .iter()
        .find(|pin| pin.when.values.contains(&hth))
        .expect("WEAPONS is pinned in Head to Head");
    assert_eq!(pin.shows, oag_ui::menu::Shows::Option("Off".to_string()));
    for setting in ["ai.difficulty", "race.kill_target"] {
        let condition = row(setting).disabled_by().expect("a condition");
        assert!(condition.values.contains(&hth), "{setting} greys");
    }
    assert!(
        oag_race::Mode::ALL.contains(&oag_race::Mode::Head2Head),
        "the MODE row offers it"
    );
}

/// **The maintainer's report, 2026-10-26**: "when doing a zone race, I'm no longer able to select
/// my team". The RACE page's TEAM row is live in Zone (a two-title race page's, in the official mod, is
/// checked in `official_remix.rs`): the team is the one the race and its loyalty credit use,
/// and on some titles the paint on the shared hull. The VARIANT row stays greyed there - the hull has no variant to pick - which is the mode turning a
/// row off, not the hide rule's "nothing to choose".
#[test]
fn zone_leaves_the_team_rows_live_and_greys_the_variant_rows() {
    let definition = built_in();
    let zone = Value::Text("zone".to_string());
    let row = |setting: &str| {
        definition
            .pages
            .iter()
            .filter(|candidate| candidate.id == "race")
            .flat_map(|candidate| candidate.entries.iter())
            .find(|entry| entry.setting() == Some(setting))
            .unwrap_or_else(|| panic!("the race page has no {setting} row"))
    };
    assert!(
        row("race.team").disabled_by().is_none(),
        "TEAM is live in Zone"
    );
    let condition = row("race.variant")
        .disabled_by()
        .expect("VARIANT has a condition");
    assert!(condition.values.contains(&zone), "VARIANT greys in Zone");
}

/// The GHOST SHIPS VISIBLE, AUTO LOAD GHOST and MULTIPLAYER TAGS rows are offered where the title's own options
/// list them (Pulse) and dropped on every other title, which behaves as the rows' default.
#[test]
fn the_ghost_rows_are_offered_only_where_the_options_list_them() {
    let rows = |definition: &Definition| {
        let count = |setting: &str| {
            definition
                .pages
                .iter()
                .flat_map(|page| page.entries.iter())
                .filter(|entry| entry.setting() == Some(setting))
                .count()
        };
        (
            count("display.ghost_ship_visible"),
            count("display.auto_load_ghost"),
            count("display.multiplayer_tags"),
        )
    };
    for (title, offered) in [
        (oag_pulse::TITLE, (1, 1, 1)),
        (oag_pure::TITLE, (0, 0, 0)),
        (oag_hd::TITLE, (1, 0, 0)),
        // Omega's pause screen authors the `FE_GHOST` list (the ghost ship's visibility), as HD's
        // does; its own options page was not read for the row.
        (oag_omega::TITLE, (1, 0, 0)),
        (oag_2048::TITLE, (0, 0, 0)),
    ] {
        let mut definition = built_in();
        assert_eq!(
            rows(&definition),
            (1, 1, 1),
            "the definition ships all three rows"
        );
        definition.drop_unavailable_game_options(title);
        assert_eq!(rows(&definition), offered, "{}", title.name);
    }
}
