use oag_ui::language::StringTable;
use oag_ui::menu::Choice;

use super::*;

const OWN_2048: &str = r"Data\art\published\environments\altima\track.vex";
const HD_ON_2048: &str = r"Data\art\published\DLC1\environments\anulpha\track.vex";
const OWN_OMEGA: &str = r"Data\environments2048\altima\fe\Track01.vex";
const HD_ON_OMEGA: &str = r"Data\Environments\01_Track\track.vex";

fn rows() -> Vec<Choice> {
    ["VENOM", "FLASH", "RAPIER", "PHANTOM", "SUPERPHANTOM"]
        .iter()
        .map(|name| Choice::labelled(name.to_lowercase(), *name))
        .collect()
}

fn labels(title: &'static oag_title::Title, circuit: &str) -> Vec<String> {
    let mut rows = rows();
    relabel(&mut rows, title, Some(circuit), &StringTable::default());
    let values: Vec<_> = rows.iter().map(|row| row.value.as_str()).collect();
    assert_eq!(
        values,
        ["venom", "flash", "rapier", "phantom", "superphantom"],
        "only what is shown changes"
    );
    rows.into_iter().map(|row| row.label).collect()
}

#[test]
fn twenty_forty_eights_circuits_take_its_names_in_both_games() {
    let classes = ["D CLASS", "C CLASS", "B CLASS", "A CLASS", "A+ CLASS"];
    assert_eq!(labels(oag_2048::TITLE, OWN_2048), classes);
    assert_eq!(labels(oag_omega::TITLE, OWN_OMEGA), classes);
}

#[test]
fn hd_and_fury_circuits_keep_their_own_names() {
    let own = ["VENOM", "FLASH", "RAPIER", "PHANTOM", "SUPERPHANTOM"];
    assert_eq!(labels(oag_2048::TITLE, HD_ON_2048), own);
    assert_eq!(labels(oag_omega::TITLE, HD_ON_OMEGA), own);
    assert_eq!(labels(oag_hd::TITLE, HD_ON_OMEGA), own);
    assert_eq!(labels(oag_pulse::TITLE, HD_ON_OMEGA), own);
}

#[test]
fn the_games_own_language_wins_over_the_english() {
    let strings = StringTable::from_xml(
        r#"<Strings><Entry ID="Speed_Class_D_0" String="CLASSE D"/></Strings>"#,
    );
    assert_eq!(
        shown(oag_2048::TITLE, OWN_2048, "Venom", &strings).as_deref(),
        Some("CLASSE D")
    );
    assert_eq!(
        shown_or_own(Some(oag_hd::TITLE), HD_ON_OMEGA, "venom", &strings),
        "VENOM"
    );
}

#[test]
fn a_title_is_named_by_the_name_a_room_holds() {
    assert_eq!(
        title_named("wipeout 2048").map(|title| title.name),
        Some(oag_2048::TITLE.name)
    );
    assert!(title_named("Wipeout 9").is_none());
}

#[test]
fn a_campaign_event_is_named_for_its_own_circuit() {
    let folders = std::collections::HashMap::from([
        (
            "altima".to_string(),
            r"Data\art\published\environments\altima".to_string(),
        ),
        (
            "Vineta_K".to_string(),
            r"Data\art\published\DLC1\environments\Vineta_K".to_string(),
        ),
    ]);
    let mut cell = oag_tables::race_campaign::Cell {
        name: "c".into(),
        track: Some("altima".into()),
        mode: oag_tables::race_campaign::Mode::Race,
        class: "Venom".into(),
        weapons: true,
        damage: true,
        locked: None,
        status: None,
        ai_count: None,
        skill: None,
        skill_easy: None,
        skill_hard: None,
        laps: None,
        ship: None,
        ship_choice: None,
        gold: 1,
        silver: 2,
        bronze: 3,
        tournament_tracks: Vec::new(),
        difficulty_targets: None,
        nitro_elimination_targets: None,
    };
    let strings = StringTable::default();
    let word = |cell: &_| event_word(oag_2048::TITLE, &folders, cell, &strings);
    assert_eq!(word(&cell).as_deref(), Some("D CLASS"));
    cell.track = Some("Vineta_K".into());
    assert_eq!(word(&cell), None);
}

/// RECORDS on a 2048 circuit names its classes as 2048 does, under the rungs' own values.
#[test]
fn a_2048_circuits_records_are_listed_by_its_class_names() {
    let strings = StringTable::default();
    let classes = on_circuit(oag_2048::TITLE, &strings);
    let named = classes(r"Data\art\published\environments\altima\track.vex");
    let first = &named[0];
    assert_eq!(
        (first.value.as_str(), first.label.as_str()),
        ("venom", "D CLASS")
    );
    assert!(
        named.iter().all(|class| class.label.ends_with("CLASS")),
        "{named:?}"
    );
}
