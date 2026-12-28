use super::*;

/// Pulse's flip set (`oag_pulse::TITLE.campaign.counting_modes`); this crate cannot name a title.
const PULSE: &[&str] = &["Zone", "Elimination"];

const DEFINITION: &str = r#"<Screen name="Top">
<PI_Track name="Vineta K"><Values type="Race" location="Data\Environments\01_Vineta_K"></Values></PI_Track>
<PI_Track name="Karbonis"><Values type="Classic" location="Data\ClassicsNS\01_Karbonis"></Values>
<Unlock MedalCount="10"></Unlock></PI_Track>
<PI_Track name="Zone 1"><Values type="Zone" location="Data\Zone\01_Zone"></Values></PI_Track>
<PI_Track name="Zone 2"><Values type="Zone" location="Data\Zone\02_Zone"></Values>
<Unlock Track="Zone 1" medal="bronze"></Unlock></PI_Track>
<PI_Team name="Medievil"><Values location="Data\Ships\Medievil"></Values><Unlock MedalCount="70"></Unlock></PI_Team>
<PI_League name="Alpha"><Entry track="Vineta K"></Entry></PI_League>
<PI_League name="Classic"><Entry track="Karbonis"></Entry><Unlock MedalCount="10"></Unlock></PI_League>
<PI_Tournament name="Alpha"><Entry track="Vineta K"></Entry></PI_Tournament>
<PI_Tournament name="Beta"><Entry track="Vineta K"></Entry>
<Unlock Tournament="Alpha" class="asSelected" medal="Any"></Unlock></PI_Tournament>
<PI_Tournament name="Classic"><Entry track="Karbonis"></Entry><Unlock MedalCount="60"></Unlock></PI_Tournament>
</Screen>"#;

const STATS: &str = r#"<Stats>
<RaceTimes Bronze="6" Flash="124" Phantom="122" Rapier="109" Silver="3" Vector="124" Venom="105"/>
<ZoneMedals Bronze="20" Gold="30" Silver="25"/></Stats>"#;

fn stats() -> BTreeMap<String, Stats> {
    let figures = parse_stats(STATS).unwrap();
    ["Vineta K", "Karbonis", "Zone 1", "Zone 2"]
        .into_iter()
        .map(|name| (name.to_string(), figures))
        .collect()
}

#[test]
fn a_league_and_a_tournament_of_one_name_keep_their_own_gate() {
    let definition = parse(DEFINITION).unwrap();
    let gate = |series: &[Series]| {
        series.iter().find(|s| s.name == "Classic").unwrap().unlocks[0].medal_count
    };
    assert_eq!(gate(&definition.leagues), Some(10));
    assert_eq!(gate(&definition.tournaments), Some(60));
}

#[test]
fn medal_casing_and_any_are_matched_whatever_the_file_spells() {
    let definition = parse(DEFINITION).unwrap();
    let zone2 = definition
        .tracks
        .iter()
        .find(|t| t.name == "Zone 2")
        .unwrap();
    assert_eq!(
        zone2.unlocks[0].medal,
        Some(MedalWanted::AtLeast(Medal::Bronze))
    );
    let beta = &definition.tournaments[1];
    assert_eq!(beta.unlocks[0].medal, Some(MedalWanted::Any));
    assert_eq!(beta.unlocks[0].class, Some(ClassRef::AsSelected));
}

#[test]
fn an_unlock_this_reader_does_not_model_is_refused_by_name() {
    let xml = DEFINITION.replace(r#"MedalCount="70""#, r#"Loyalty="5""#);
    let error = parse(&xml).unwrap_err();
    assert!(
        matches!(error, Error::Unmodelled(ref what) if what.contains("loyalty")),
        "{error}"
    );
}

/// A pack tournament's row names a circuit and `asSelected`: its race or time trial at the class
/// being played opens it, and another class's does not.
#[test]
fn a_track_row_reads_the_circuits_race_or_time_trial_at_the_class_played() {
    let row = Unlock {
        track: Some("Iridia".to_string()),
        class: Some(ClassRef::AsSelected),
        medal: Some(MedalWanted::Any),
        ..Unlock::default()
    };
    let held = |name: &'static str| move |asked: &str| (asked == name).then_some(Medal::Bronze);
    for name in ["race/Iridia/Venom", "timetrial/Iridia/Venom", "zone/Iridia"] {
        let medal_of = held(name);
        let progress = Progress {
            class: "Venom",
            medal_count: 0,
            medal_of: &medal_of,
        };
        assert!(row.met(&progress), "{name}");
    }
    for name in [
        "race/Iridia/Flash",
        "tournament/Iridia/Venom",
        "race/Koltiwa/Venom",
    ] {
        let medal_of = held(name);
        let progress = Progress {
            class: "Venom",
            medal_count: 0,
            medal_of: &medal_of,
        };
        assert!(!row.met(&progress), "{name}");
    }
}

#[test]
fn a_packs_entries_are_appended_and_the_discs_win_a_name() {
    let mut definition = parse(DEFINITION).unwrap();
    let pack = parse(
        r#"<Screen name="Top">
<PI_Track name="Iridia"><Values type="Race" location="Data\Environments\Iridia"></Values></PI_Track>
<PI_League name="Delta"><Entry track="Iridia"></Entry></PI_League>
<PI_League name="Alpha"><Entry track="Iridia"></Entry></PI_League>
</Screen>"#,
    )
    .unwrap();
    definition.extend_with(pack);
    let leagues: Vec<&str> = definition.leagues.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(leagues, ["Alpha", "Classic", "Delta"]);
    assert_eq!(definition.leagues[0].tracks, ["Vineta K"]);
}

#[test]
fn a_tier_or_better_passes_a_better_medal_and_a_class_is_the_one_played() {
    let definition = parse(DEFINITION).unwrap();
    let zone2 = &definition.tracks[3].unlocks;
    let silver = |name: &str| (name == "zone/Zone 1").then_some(Medal::Silver);
    let progress = |class, count| Progress {
        class,
        medal_count: count,
        medal_of: &silver,
    };
    assert!(
        all_met(zone2, &progress("Venom", 0)),
        "silver clears bronze"
    );
    let none = |_: &str| None;
    assert!(!all_met(
        zone2,
        &Progress {
            class: "Venom",
            medal_count: 0,
            medal_of: &none
        }
    ));
    let beta = &definition.tournaments[1].unlocks;
    let alpha_venom = |name: &str| (name == "tournament/Alpha/Venom").then_some(Medal::Bronze);
    let at = |class| Progress {
        class,
        medal_count: 0,
        medal_of: &alpha_venom,
    };
    assert!(all_met(beta, &at("Venom")));
    assert!(
        !all_met(beta, &at("Flash")),
        "a Venom medal does not open Flash"
    );
}

#[test]
fn the_list_is_tournaments_then_races_then_time_trials_then_zone() {
    let definition = parse(DEFINITION).unwrap();
    let list = events(&definition, &stats(), PureClass::Venom);
    let kinds: Vec<EventKind> = list.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            EventKind::Tournament,
            EventKind::Tournament,
            EventKind::Tournament,
            EventKind::Race,
            EventKind::Race,
            EventKind::TimeTrial,
            EventKind::TimeTrial,
            EventKind::Zone,
            EventKind::Zone,
        ]
    );
    let race = list
        .iter()
        .find(|e| e.name == "race/Karbonis/Venom")
        .unwrap();
    assert_eq!(race.unlocks.len(), 2, "its league's gate and its own");
}

#[test]
fn the_medal_law_is_the_executables_for_each_mode() {
    let definition = parse(DEFINITION).unwrap();
    let list = events(&definition, &stats(), PureClass::Venom);
    let by = |name: &str| list.iter().find(|e| e.name == name).unwrap();
    let race = &by("race/Vineta K/Venom").cell;
    assert_eq!(race.evaluate_medal(1, PULSE), Some(Medal::Gold));
    assert_eq!(race.evaluate_medal(3, PULSE), Some(Medal::Bronze));
    assert_eq!(race.evaluate_medal(4, PULSE), None);
    let trial = &by("timetrial/Vineta K/Venom").cell;
    assert_eq!(
        (trial.gold, trial.silver, trial.bronze),
        (10_500, 10_800, 11_100)
    );
    assert_eq!(trial.evaluate_medal(10_500, PULSE), Some(Medal::Gold));
    assert_eq!(trial.evaluate_medal(10_501, PULSE), Some(Medal::Silver));
    assert_eq!(trial.evaluate_medal(11_101, PULSE), None);
    let zone = &by("zone/Zone 1").cell;
    assert_eq!(zone.evaluate_medal(30, PULSE), Some(Medal::Gold));
    assert_eq!(zone.evaluate_medal(20, PULSE), Some(Medal::Bronze));
    assert_eq!(zone.evaluate_medal(19, PULSE), None);
    let class_time = |class: PureClass| {
        let list = events(&definition, &stats(), class);
        list.iter()
            .find(|e| e.name == format!("timetrial/Vineta K/{}", class.title()))
            .unwrap()
            .cell
            .gold
    };
    assert_eq!(
        class_time(PureClass::Rapier),
        10_900,
        "each class has its own gold time"
    );
}

#[test]
fn a_circuit_without_stats_gets_no_invented_time_or_zone_target() {
    let definition = parse(DEFINITION).unwrap();
    let list = events(&definition, &BTreeMap::new(), PureClass::Venom);
    assert!(
        list.iter()
            .all(|e| e.kind != EventKind::TimeTrial && e.kind != EventKind::Zone)
    );
}

#[test]
fn a_race_outside_an_event_is_judged_on_the_targets_the_events_use() {
    let figures = parse_stats(STATS).unwrap();
    let definition = parse(DEFINITION).unwrap();
    let list = events(&definition, &stats(), PureClass::Venom);
    let by = |name: &str| &list.iter().find(|e| e.name == name).unwrap().cell;
    let targets = |cell: &Cell| (cell.gold, cell.silver, cell.bronze);
    for (mode, name) in [
        (Mode::Race, "race/Vineta K/Venom"),
        (Mode::TimeTrial, "timetrial/Vineta K/Venom"),
        (Mode::Zone, "zone/Zone 1"),
    ] {
        let free = unrecorded_cell(&mode, "venom", Some(&figures)).unwrap();
        assert_eq!(targets(&free), targets(by(name)), "{mode:?}");
        assert_eq!(free.mode, mode);
    }
    let head_to_head = unrecorded_cell(&Mode::Head2Head, "Venom", None).unwrap();
    assert_eq!(targets(&head_to_head), (1, 2, 3));
    assert!(unrecorded_cell(&Mode::Tournament, "Venom", Some(&figures)).is_none());
    assert!(unrecorded_cell(&Mode::TimeTrial, "Venom", None).is_none());
    assert!(unrecorded_cell(&Mode::Zone, "Venom", None).is_none());
    assert!(unrecorded_cell(&Mode::TimeTrial, "Zone", Some(&figures)).is_none());
}
