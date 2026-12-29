use super::*;

#[test]
fn show_total_is_false_only_for_speed_lap_and_zone() {
    for mode in oag_race::Mode::ALL {
        let expected = !matches!(mode, oag_race::Mode::SpeedLap | oag_race::Mode::Zone);
        assert_eq!(show_total(mode), expected, "{mode:?}");
    }
}

const CLASS_TABLE_TRACK: &str = r"data\environments\16_track\track.vex";

fn class_table_observation(
    finished: bool,
    tick: u64,
    best_lap_ticks: Option<u32>,
) -> oag_records::Observation {
    oag_records::Observation {
        finished,
        place: Some(1),
        laps_completed: 3,
        tick,
        best_lap_ticks,
        campaign_medal: None,
        campaign_difficulty: None,
        zone: None,
    }
}

/// A finished mode (Time Trial here) reads `best_total_ticks`: recorded for
/// the class that raced, a dash for the class that never has.
#[test]
fn class_table_reads_the_total_for_a_finished_mode() {
    let mut store = oag_records::Store::default();
    store.record(
        oag_records::Key::new(
            "wipeout pulse",
            Some(CLASS_TABLE_TRACK),
            "time_trial",
            "venom",
        ),
        class_table_observation(true, 6042, Some(1987)),
    );
    let classes = [
        menu::Choice::labelled("venom", "VENOM"),
        menu::Choice::labelled("flash", "FLASH"),
    ];
    let table = class_table(
        "wipeout pulse",
        CLASS_TABLE_TRACK,
        oag_race::Mode::TimeTrial,
        &classes,
        &store,
    );
    assert_eq!(
        table,
        vec![
            (
                "VENOM".to_string(),
                format_lap_time(6042, Precision::Hundredths)
            ),
            ("FLASH".to_string(), "-".to_string()),
        ]
    );
}

/// Speed Lap never finishes - `records`'s own module doc names it by name -
/// so its column is the best *lap*, not the (permanently absent) total.
#[test]
fn class_table_reads_the_lap_for_speed_lap() {
    let mut store = oag_records::Store::default();
    store.record(
        oag_records::Key::new(
            "wipeout pulse",
            Some(CLASS_TABLE_TRACK),
            "speed_lap",
            "venom",
        ),
        class_table_observation(false, 5000, Some(1987)),
    );
    let classes = [menu::Choice::labelled("venom", "VENOM")];
    let table = class_table(
        "wipeout pulse",
        CLASS_TABLE_TRACK,
        oag_race::Mode::SpeedLap,
        &classes,
        &store,
    );
    assert_eq!(
        table,
        vec![(
            "VENOM".to_string(),
            format_lap_time(1987, Precision::Hundredths)
        )]
    );
}

/// A row this store has never seen at all draws a dash, the same "no time"
/// convention [`draw_list`] already uses for a craft that never crossed.
#[test]
fn class_table_draws_a_dash_for_a_class_never_raced() {
    let store = oag_records::Store::default();
    let classes = [menu::Choice::labelled("phantom", "PHANTOM")];
    let table = class_table(
        "wipeout pulse",
        CLASS_TABLE_TRACK,
        oag_race::Mode::TimeTrial,
        &classes,
        &store,
    );
    assert_eq!(table, vec![("PHANTOM".to_string(), "-".to_string())]);
}

mod records_table_tests {
    use oag_ui::language::StringTable;

    use super::*;

    /// A minimal two-row page - MODE and TRACK, exactly what the RECORDS
    /// page's own definition carries - so [`records_table`] can be
    /// exercised with no real window, GPU or disc. The same fixture shape
    /// `pilots::tests::fixture_menu_on_axis` uses for the AI PILOTS page.
    fn fixture_menu(page_id: &str) -> menu::Menu {
        let text = format!(
            "toml-schema = {{ location = \"https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd\", version = \"1.0.0\" }}\n\
             root = \"{page_id}\"\n\
             [[page]]\n\
             id = \"{page_id}\"\n\
             [[page.entry]]\n\
             kind = \"choice\"\n\
             label = \"MODE\"\n\
             setting = \"race.mode\"\n\
             values_from = \"race_modes\"\n\
             [[page.entry]]\n\
             kind = \"choice\"\n\
             label = \"TRACK\"\n\
             setting = \"race.track\"\n\
             values_from = \"tracks\"\n"
        );
        let strings = StringTable::default();
        let definition = menu::Definition::parse(&text, &strings).expect("a tiny valid definition");
        let mut model = menu::Menu::new(definition);
        model.supply(
            menu::ValueSource::RaceModes,
            &[
                menu::Choice::labelled("time_trial", "TIME TRIAL"),
                menu::Choice::labelled("speed_lap", "SPEED LAP"),
            ],
        );
        model.supply(
            menu::ValueSource::Tracks,
            &[menu::Choice::labelled("16_Track", "TALON'S JUNCTION")],
        );
        model
    }

    const TRACK: &str = r"data\environments\16_track\track.vex";

    #[test]
    fn held_text_reads_the_row_a_setting_names() {
        let model = fixture_menu("records");
        assert_eq!(
            held_text(&model, "race.mode").as_deref(),
            Some("time_trial")
        );
        assert_eq!(held_text(&model, "race.track").as_deref(), Some("16_Track"));
    }

    /// A setting no row on this page edits - the guard [`records_table`]
    /// relies on to draw nothing rather than a stale key built from a row
    /// that is not there.
    #[test]
    fn held_text_is_none_for_a_setting_no_row_edits() {
        let model = fixture_menu("records");
        assert_eq!(held_text(&model, "race.class"), None);
    }

    /// A host's names for the held circuit are the rows' labels, and each row still reads the
    /// record under its rung's own name.
    #[test]
    fn a_circuits_own_class_names_label_the_rows() {
        let model = fixture_menu("records");
        let mut store = oag_records::Store::default();
        store.record(
            oag_records::Key::new(oag_pulse::TITLE.name, Some(TRACK), "time_trial", "venom"),
            class_table_observation(true, 6042, Some(1987)),
        );
        let table = records_table(
            &model,
            oag_pulse::TITLE,
            &store,
            &Default::default(),
            |circuit| {
                assert_eq!(circuit, TRACK);
                vec![menu::Choice::labelled("venom", "D CLASS")]
            },
            |_, _| Some(TRACK.to_string()),
        )
        .expect("a class table");
        let time = format_lap_time(6042, Precision::Hundredths);
        assert_eq!(table, vec![("D CLASS".to_string(), time)]);
    }

    /// Pulse's race-page classes, as the hosts hand them to [`records_table`].
    fn pulse_classes() -> Vec<menu::Choice> {
        let ladder = oag_pulse::TITLE
            .race
            .speed_classes
            .expect("Pulse's classes");
        class_choices(ladder.race_page().collect())
    }

    #[test]
    fn none_off_any_page_but_records() {
        let model = fixture_menu("race");
        let store = oag_records::Store::default();
        assert!(
            records_table(
                &model,
                oag_pulse::TITLE,
                &store,
                &Default::default(),
                |_| pulse_classes(),
                |_, _| Some(TRACK.to_string())
            )
            .is_none()
        );
    }

    /// A Zone page is the circuit's bests, not a class table of lap times.
    #[test]
    fn a_zone_mode_shows_zones_and_score_and_no_time() {
        let mut model = fixture_menu("records");
        model.supply(
            menu::ValueSource::RaceModes,
            &[menu::Choice::labelled("zone", "ZONE")],
        );
        let (store, _) = oag_records::parse(
            "[[records]]\ntitle = \"wipeout pulse\"\ntrack = 'data\\environments\\16_track\\track.vex'\n\
             mode = \"zone\"\nclass = \"venom\"\nbest_lap_ticks = 1500\nbest_zone = 26\n\
             best_score = 24014\n",
        )
        .expect("parses");
        let table = records_table(
            &model,
            oag_pulse::TITLE,
            &store,
            &Default::default(),
            |_| pulse_classes(),
            |_, _| Some(TRACK.to_string()),
        )
        .expect("a Zone table");
        assert_eq!(
            table,
            [
                ("ZONES".to_string(), "26".to_string()),
                ("PERFECT ZONES".to_string(), "-".to_string()),
                ("SCORE".to_string(), "24014".to_string()),
            ]
        );
    }

    /// Mirrors what a capture whose track lookup has no Zone list sees when
    /// `race.mode` is seeded to `zone`: no table, not one built from the
    /// wrong list - see [`records_table`]'s own doc.
    #[test]
    fn none_when_track_entry_cannot_resolve_the_held_track() {
        let model = fixture_menu("records");
        let store = oag_records::Store::default();
        assert!(
            records_table(
                &model,
                oag_pulse::TITLE,
                &store,
                &Default::default(),
                |_| pulse_classes(),
                |_, _| None
            )
            .is_none()
        );
    }

    #[test]
    fn builds_one_row_per_class_off_the_held_mode_and_track() {
        let model = fixture_menu("records");
        let mut store = oag_records::Store::default();
        store.record(
            oag_records::Key::new("wipeout pulse", Some(TRACK), "time_trial", "venom"),
            class_table_observation(true, 6042, Some(1987)),
        );
        let table = records_table(
            &model,
            oag_pulse::TITLE,
            &store,
            &Default::default(),
            |_| pulse_classes(),
            |_, _| Some(TRACK.to_string()),
        )
        .expect("MODE and TRACK are both held on this fixture's records page");
        let (_, venom_time) = table
            .iter()
            .find(|(label, _)| label == "VENOM")
            .expect("Pulse's ladder ships Venom");
        assert_eq!(*venom_time, format_lap_time(6042, Precision::Hundredths));
        assert!(
            table.iter().any(|(_, value)| value == "-"),
            "a class this store never saw should still draw a dash, not be left out: {table:?}"
        );
    }
}

/// REPLAYS keeps its first line empty for the note of a replay that cannot be watched. A band
/// drawn there would cover the note.
#[test]
fn an_empty_line_draws_nothing_and_keeps_its_place() {
    let definition = menu::Definition::parse(
        r#"
        toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/menu.tosd", version = "1.0.0" }
        root = "replays"
        [[page]]
        id = "replays"
        title = "REPLAYS"
        [[page.entry]]
        kind = "back"
        label = "BACK"
        "#,
        &oag_ui::language::StringTable::default(),
    )
    .expect("parses");
    let model = menu::Menu::new(definition);
    let skin = Skin::new(
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        22.0,
    );
    let row = |label: &str, value: &str| (label.to_string(), value.to_string());
    let full = lines(
        &model,
        &skin,
        None,
        &[row("PLACE", "1"), row("CIRCUIT", "ALTIMA")],
    );
    let held = lines(
        &model,
        &skin,
        None,
        &[row("", ""), row("CIRCUIT", "ALTIMA")],
    );
    assert_eq!(full.len() % 2, 0);
    assert_eq!(
        format!("{held:?}"),
        format!("{:?}", &full[full.len() / 2..]),
        "the second line alone, where it always stands"
    );
}
