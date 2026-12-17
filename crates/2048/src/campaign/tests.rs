use super::*;

#[test]
fn eclass_ordinals_round_trip() {
    for class in EClass::ALL {
        assert_eq!(EClass::from_ordinal(class.ordinal()), Some(class));
    }
    assert_eq!(EClass::from_ordinal(5), None);
    assert_eq!(EClass::from_ordinal(-1), None);
}

#[test]
fn every_event_class_is_a_named_speed_class_in_ordinal_order() {
    use oag_tables::handling::SpeedClass;
    assert_eq!(EClass::Venom.speed_class(), SpeedClass::VENOM);
    assert_eq!(EClass::Phantom.speed_class(), SpeedClass::PHANTOM);
    assert_eq!(
        EClass::SuperPhantom.speed_class(),
        SpeedClass::SUPER_PHANTOM
    );
    for class in EClass::ALL {
        assert_eq!(
            SpeedClass::named(class.as_str()),
            Some(class.speed_class()),
            "{class:?}'s file spelling parses to the same rung"
        );
    }
    assert!(
        EClass::ALL
            .windows(2)
            .all(|p| p[0].speed_class() < p[1].speed_class())
    );
}

fn race_event(kind: EventKind, typedef_id: i64, laps: Option<u32>) -> Event {
    Event {
        instance_id: 1,
        typedef_id,
        kind,
        name: String::new(),
        description: None,
        track: None,
        speed_class: None,
        laps,
        weapon_set: None,
        next_event: None,
        branch_event: None,
        required_event: None,
        pass_objective: None,
        elite_objective: None,
        x: None,
        y: None,
        rank_required: None,
        force_always_unlocked: None,
        has_ghost_capacity: false,
        skill_scale: None,
        ai_pad_tracking_skill: None,
        ai_weapon_avoidance_skill: None,
    }
}

#[test]
fn engine_mode_maps_lap_counts_and_kinds_to_modes() {
    assert_eq!(
        engine_mode(&race_event(EventKind::Race, typedef::RACE_A, Some(0))),
        Some("speed_lap")
    );
    assert_eq!(
        engine_mode(&race_event(EventKind::Race, typedef::RACE_A, Some(3))),
        Some("time_trial")
    );
    assert_eq!(
        engine_mode(&race_event(EventKind::Race, typedef::RACE_B, Some(5))),
        Some("single_race")
    );
    assert_eq!(
        engine_mode(&race_event(EventKind::Zone, typedef::ZONE, None)),
        Some("zone")
    );
    assert_eq!(
        engine_mode(&race_event(
            EventKind::Elimination,
            typedef::ELIMINATION,
            Some(1)
        )),
        Some("eliminator")
    );
}

#[test]
fn track_vex_entry_matches_default_tracks_own_spelling() {
    let altima = Track {
        instance_id: 1,
        name: "Altima".to_string(),
        track_name: "altima".to_string(),
        display_name: "ALTIMA".to_string(),
    };
    assert_eq!(
        track_vex_entry(
            crate::TITLE
                .campaign
                .event_track_dir
                .expect("2048 ships SP.xml events"),
            &altima
        ),
        crate::race::DEFAULT_TRACK,
        "must match oag_2048::race::DEFAULT_TRACK's own spelling exactly"
    );
}

/// Three chained events, shaped after the real `SP.xml` census this
/// module's own doc comments cite: a `RACE_B` opener with
/// `FINISH`/`POSITION` objectives and no gate of its own, a `RACE_A`
/// time-based follow-on reached by `M_PNEXTEVENT`, and a `ZONE` side
/// event reached by `M_PEVENTREQUIRED` alone (never chained).
const CAMPAIGN_FIXTURE: &str = r#"<mjolnir>
<instance instanceid="1" typedefid="-1353052320" name="2048 - Event 1"><DATA>
<M_PNEXTEVENT name="m_pNextEvent" type="GameModeBase" length="1" typedefid="366306753"><ARRAY value="2" typedefid="-1915183557"/></M_PNEXTEVENT>
<M_PASSOBJECTIVE name="m_passObjective" type="GameModeObjective" length="1" typedefid="380278911"><ARRAY value="10" typedefid="380278911"/></M_PASSOBJECTIVE>
<M_ELITEOBJECTIVE name="m_eliteObjective" type="GameModeObjective" length="1" typedefid="380278911"><ARRAY value="11" typedefid="380278911"/></M_ELITEOBJECTIVE>
</DATA></instance>
<instance instanceid="2" typedefid="-1915183557" name="2048 - Event 2"><DATA>
<M_PEVENTREQUIRED name="m_pEventRequired" type="GameModeBase" length="1" typedefid="366306753"><ARRAY value="1" typedefid="-1353052320"/></M_PEVENTREQUIRED>
<M_PASSOBJECTIVE name="m_passObjective" type="GameModeObjective" length="1" typedefid="380278911"><ARRAY value="20" typedefid="380278911"/></M_PASSOBJECTIVE>
<M_ELITEOBJECTIVE name="m_eliteObjective" type="GameModeObjective" length="1" typedefid="380278911"><ARRAY value="21" typedefid="380278911"/></M_ELITEOBJECTIVE>
</DATA></instance>
<instance instanceid="3" typedefid="1018671239" name="2049 - Event 1"><DATA>
<M_PEVENTREQUIRED name="m_pEventRequired" type="GameModeBase" length="1" typedefid="366306753"><ARRAY value="1" typedefid="-1353052320"/></M_PEVENTREQUIRED>
<M_PASSOBJECTIVE name="m_passObjective" type="GameModeObjective" length="1" typedefid="380278911"><ARRAY value="30" typedefid="380278911"/></M_PASSOBJECTIVE>
<M_ELITEOBJECTIVE name="m_eliteObjective" type="GameModeObjective" length="1" typedefid="380278911"><ARRAY value="31" typedefid="380278911"/></M_ELITEOBJECTIVE>
</DATA></instance>
<instance instanceid="10" typedefid="380278911" name="FinishRaceAnyPosition"><DATA>
<M_OBJECTIVETYPE name="m_ObjectiveType" type="ObjectiveValue" length="1" typedefid="-66037811"><ARRAY value="1" typedefid="-66037811"/></M_OBJECTIVETYPE>
<M_OBJECTIVETARGET name="m_ObjectiveTarget" type="u32" length="1" typedefid="-1854316044"><ARRAY value="" typedefid="-1854316044"/></M_OBJECTIVETARGET>
</DATA></instance>
<instance instanceid="11" typedefid="380278911" name="Win"><DATA>
<M_OBJECTIVETYPE name="m_ObjectiveType" type="ObjectiveValue" length="1" typedefid="-66037811"><ARRAY value="4" typedefid="-66037811"/></M_OBJECTIVETYPE>
<M_OBJECTIVETARGET name="m_ObjectiveTarget" type="u32" length="1" typedefid="-1854316044"><ARRAY value="1" typedefid="-1854316044"/></M_OBJECTIVETARGET>
</DATA></instance>
<instance instanceid="20" typedefid="380278911" name="2048 - Event 2 Pass"><DATA>
<M_OBJECTIVETYPE name="m_ObjectiveType" type="ObjectiveValue" length="1" typedefid="-66037811"><ARRAY value="2" typedefid="-66037811"/></M_OBJECTIVETYPE>
<M_OBJECTIVETARGET name="m_ObjectiveTarget" type="u32" length="1" typedefid="-1854316044"><ARRAY value="13000" typedefid="-1854316044"/></M_OBJECTIVETARGET>
</DATA></instance>
<instance instanceid="21" typedefid="380278911" name="2048 - Event 2 Elite"><DATA>
<M_OBJECTIVETYPE name="m_ObjectiveType" type="ObjectiveValue" length="1" typedefid="-66037811"><ARRAY value="2" typedefid="-66037811"/></M_OBJECTIVETYPE>
<M_OBJECTIVETARGET name="m_ObjectiveTarget" type="u32" length="1" typedefid="-1854316044"><ARRAY value="11000" typedefid="-1854316044"/></M_OBJECTIVETARGET>
</DATA></instance>
<instance instanceid="30" typedefid="380278911" name="Zone Pass"><DATA>
<M_OBJECTIVETYPE name="m_ObjectiveType" type="ObjectiveValue" length="1" typedefid="-66037811"><ARRAY value="2" typedefid="-66037811"/></M_OBJECTIVETYPE>
<M_OBJECTIVETARGET name="m_ObjectiveTarget" type="u32" length="1" typedefid="-1854316044"><ARRAY value="10" typedefid="-1854316044"/></M_OBJECTIVETARGET>
</DATA></instance>
<instance instanceid="31" typedefid="380278911" name="Zone Elite"><DATA>
<M_OBJECTIVETYPE name="m_ObjectiveType" type="ObjectiveValue" length="1" typedefid="-66037811"><ARRAY value="2" typedefid="-66037811"/></M_OBJECTIVETYPE>
<M_OBJECTIVETARGET name="m_ObjectiveTarget" type="u32" length="1" typedefid="-1854316044"><ARRAY value="20" typedefid="-1854316044"/></M_OBJECTIVETARGET>
</DATA></instance>
</mjolnir>"#;

#[test]
fn finish_and_position_objectives_grade_a_race_event() {
    let doc = parse(CAMPAIGN_FIXTURE);
    let event = events(&doc)
        .into_iter()
        .find(|e| e.name == "2048 - Event 1")
        .unwrap();
    let objectives = event_objectives(&doc, &event).unwrap();

    // Never finished: neither bar is decidable, so no tier at all.
    assert_eq!(evaluate_tier(&objectives, &EventOutcome::default()), None);
    // Finished, but outside the podium: FINISH's own bar has no target,
    // so finishing at all clears it.
    assert_eq!(
        evaluate_tier(
            &objectives,
            &EventOutcome {
                finished: true,
                place: 8,
                ..EventOutcome::default()
            }
        ),
        Some(Tier::Pass)
    );
    // First place clears Win (target 1) too.
    assert_eq!(
        evaluate_tier(
            &objectives,
            &EventOutcome {
                finished: true,
                place: 1,
                ..EventOutcome::default()
            }
        ),
        Some(Tier::Elite)
    );
}

#[test]
fn beat_value_reads_finish_time_on_a_race_and_zone_count_on_a_zone() {
    let doc = parse(CAMPAIGN_FIXTURE);

    let race = events(&doc)
        .into_iter()
        .find(|e| e.name == "2048 - Event 2")
        .unwrap();
    let race_objectives = event_objectives(&doc, &race).unwrap();
    // Slower than both bars (pass 13000cs, elite 11000cs).
    assert_eq!(
        evaluate_tier(
            &race_objectives,
            &EventOutcome {
                finished: true,
                finish_centiseconds: Some(15000),
                ..EventOutcome::default()
            }
        ),
        None
    );
    // Between the two: lower is better for a Race, so this clears Pass
    // but not Elite.
    assert_eq!(
        evaluate_tier(
            &race_objectives,
            &EventOutcome {
                finished: true,
                finish_centiseconds: Some(12000),
                ..EventOutcome::default()
            }
        ),
        Some(Tier::Pass)
    );
    // A Zone medal never applies to a Race event even if the zone field
    // happened to carry a value that would clear it.
    assert_eq!(
        evaluate_tier(
            &race_objectives,
            &EventOutcome {
                zone: 999,
                ..EventOutcome::default()
            }
        ),
        None
    );

    let zone = events(&doc)
        .into_iter()
        .find(|e| e.name == "2049 - Event 1")
        .unwrap();
    let zone_objectives = event_objectives(&doc, &zone).unwrap();
    // Higher is better for Zone, and it is graded with no `finished` at
    // all - the counter only ever grows.
    assert_eq!(
        evaluate_tier(
            &zone_objectives,
            &EventOutcome {
                zone: 5,
                ..EventOutcome::default()
            }
        ),
        None
    );
    assert_eq!(
        evaluate_tier(
            &zone_objectives,
            &EventOutcome {
                zone: 20,
                ..EventOutcome::default()
            }
        ),
        Some(Tier::Elite)
    );
}

#[test]
fn unlock_gates_collapse_a_chain_edge_and_a_required_edge_to_one_name() {
    let doc = parse(CAMPAIGN_FIXTURE);
    let gates = unlock_gates(&doc);

    let gate_of = |name: &str| {
        gates
            .iter()
            .find(|(event, _)| event == name)
            .and_then(|(_, gate)| gate.clone())
    };

    assert_eq!(
        gate_of("2048 - Event 1"),
        None,
        "no incoming edge and no M_PEVENTREQUIRED: open from the start"
    );
    assert_eq!(
        gate_of("2048 - Event 2"),
        Some("2048 - Event 1".to_string()),
        "reached by M_PNEXTEVENT alone"
    );
    assert_eq!(
        gate_of("2049 - Event 1"),
        Some("2048 - Event 1".to_string()),
        "reached by M_PEVENTREQUIRED alone, never chained"
    );
}

/// Three restricted events, shaped after the real `SP.xml`'s own
/// `"2050 - Event 3"` (no Combat/Agility), `"2050 - Event 5"` (no
/// Agility/Speed) and `"2050 - Event 7"` (no Combat/Speed), plus three
/// teams' own prototype [`ShipModel`]s carrying the real
/// `M_PROTOTYPELIVERY` values `ship_creator_scan` measured off the disc:
/// Qirex counts as Combat, Feisar as Speed, AG_Systems as Agility. One
/// unrestricted event is the control.
const RESTRICTION_FIXTURE: &str = r#"<mjolnir>
<instance instanceid="1" typedefid="-1915183557" name="No Combat Or Agility"><DATA>
<M_BPREVENTCOMBATSHIPS name="m_bPreventCombatShips" type="bool" length="1" typedefid="0"><ARRAY value="true" typedefid="0"/></M_BPREVENTCOMBATSHIPS>
<M_BPREVENTAGILITYSHIPS name="m_bPreventAgilityShips" type="bool" length="1" typedefid="0"><ARRAY value="true" typedefid="0"/></M_BPREVENTAGILITYSHIPS>
</DATA></instance>
<instance instanceid="2" typedefid="-1915183557" name="No Agility Or Speed"><DATA>
<M_BPREVENTAGILITYSHIPS name="m_bPreventAgilityShips" type="bool" length="1" typedefid="0"><ARRAY value="true" typedefid="0"/></M_BPREVENTAGILITYSHIPS>
<M_BPREVENTSPEEDSHIPS name="m_bPreventSpeedShips" type="bool" length="1" typedefid="0"><ARRAY value="true" typedefid="0"/></M_BPREVENTSPEEDSHIPS>
</DATA></instance>
<instance instanceid="3" typedefid="-1915183557" name="No Combat Or Speed"><DATA>
<M_BPREVENTCOMBATSHIPS name="m_bPreventCombatShips" type="bool" length="1" typedefid="0"><ARRAY value="true" typedefid="0"/></M_BPREVENTCOMBATSHIPS>
<M_BPREVENTSPEEDSHIPS name="m_bPreventSpeedShips" type="bool" length="1" typedefid="0"><ARRAY value="true" typedefid="0"/></M_BPREVENTSPEEDSHIPS>
</DATA></instance>
<instance instanceid="4" typedefid="-1915183557" name="Unrestricted"><DATA>
</DATA></instance>
<instance instanceid="10" typedefid="520725191" name="Qirex_Proto"><DATA>
<M_TEAM name="m_team" type="char" length="32" typedefid="0"><ARRAY value="Qirex2048" typedefid="0"/></M_TEAM>
<M_LIVERY name="m_livery" type="char" length="32" typedefid="0"><ARRAY value="prototype" typedefid="0"/></M_LIVERY>
<M_PROTOTYPELIVERY name="m_prototypeLivery" type="char" length="32" typedefid="0"><ARRAY value="Combat" typedefid="0"/></M_PROTOTYPELIVERY>
</DATA></instance>
<instance instanceid="11" typedefid="520725191" name="Feisar_Proto"><DATA>
<M_TEAM name="m_team" type="char" length="32" typedefid="0"><ARRAY value="Feisar2048" typedefid="0"/></M_TEAM>
<M_LIVERY name="m_livery" type="char" length="32" typedefid="0"><ARRAY value="prototype" typedefid="0"/></M_LIVERY>
<M_PROTOTYPELIVERY name="m_prototypeLivery" type="char" length="32" typedefid="0"><ARRAY value="Speed" typedefid="0"/></M_PROTOTYPELIVERY>
</DATA></instance>
<instance instanceid="12" typedefid="520725191" name="AG_System_Proto"><DATA>
<M_TEAM name="m_team" type="char" length="32" typedefid="0"><ARRAY value="AG_Systems2048" typedefid="0"/></M_TEAM>
<M_LIVERY name="m_livery" type="char" length="32" typedefid="0"><ARRAY value="prototype" typedefid="0"/></M_LIVERY>
<M_PROTOTYPELIVERY name="m_prototypeLivery" type="char" length="32" typedefid="0"><ARRAY value="Agility" typedefid="0"/></M_PROTOTYPELIVERY>
</DATA></instance>
</mjolnir>"#;

fn restriction_event<'a>(doc: &'a Document, name: &str) -> &'a Instance {
    doc.instance_named(name).unwrap()
}

#[test]
fn unrestricted_event_refuses_no_craft_at_all() {
    let doc = parse(RESTRICTION_FIXTURE);
    let event = restriction_event(&doc, "Unrestricted");
    assert_eq!(craft::refused_craft(&doc, event), Vec::<String>::new());
}

#[test]
fn a_prototype_craft_is_checked_by_what_it_counts_as() {
    let doc = parse(RESTRICTION_FIXTURE);

    // "No Combat Or Speed" - Qirex's own proto counts as Combat, refused;
    // AG_Systems' own proto counts as Agility, still allowed.
    let no_combat_or_speed = restriction_event(&doc, "No Combat Or Speed");
    let refused = craft::refused_craft(&doc, no_combat_or_speed);
    assert!(
        refused.contains(&"Qirex2048\\4".to_string()),
        "Qirex's own proto counts as Combat, which this event forbids: {refused:?}"
    );
    assert!(
        !refused.contains(&"AG_Systems2048\\4".to_string()),
        "AG_Systems' own proto counts as Agility, which this event allows: {refused:?}"
    );

    // "No Agility Or Speed" - Qirex's own proto (Combat) stays allowed;
    // Feisar's own proto counts as Speed, refused.
    let no_agility_or_speed = restriction_event(&doc, "No Agility Or Speed");
    let refused = craft::refused_craft(&doc, no_agility_or_speed);
    assert!(
        !refused.contains(&"Qirex2048\\4".to_string()),
        "Qirex's own proto counts as Combat, which this event allows: {refused:?}"
    );
    assert!(
        refused.contains(&"Feisar2048\\4".to_string()),
        "Feisar's own proto counts as Speed, which this event forbids: {refused:?}"
    );

    // "No Combat Or Agility" - AG_Systems' own proto counts as Agility,
    // refused.
    let no_combat_or_agility = restriction_event(&doc, "No Combat Or Agility");
    let refused = craft::refused_craft(&doc, no_combat_or_agility);
    assert!(
        refused.contains(&"AG_Systems2048\\4".to_string()),
        "AG_Systems' own proto counts as Agility, which this event forbids: {refused:?}"
    );
}

/// Three events shaped after the real `SP.xml` census `grid_craft`'s own
/// doc comment cites: one authoring all 7 `M_PGRIDSHIPMODELDATA` slots (with
/// one deliberately empty slot and one deliberately dangling reference,
/// neither observed on the real file but not assumed away either - see that
/// function's own doc comment), one authoring only its first slot (the
/// `"2050 - Event 3-4"`/`"6-4"` shape) and one authoring the field not at
/// all.
const GRID_FIXTURE: &str = r#"<mjolnir>
<instance instanceid="1" typedefid="-1915183557" name="Full Grid Event"><DATA>
<M_PGRIDSHIPMODELDATA name="m_pGridShipModelData" type="WOShipModelData" length="7" typedefid="520725191">
<ARRAY value="10" typedefid="520725191"/>
<ARRAY value="" typedefid="520725191"/>
<ARRAY value="11" typedefid="520725191"/>
<ARRAY value="999" typedefid="520725191"/>
<ARRAY value="10" typedefid="520725191"/>
<ARRAY value="11" typedefid="520725191"/>
<ARRAY value="10" typedefid="520725191"/>
</M_PGRIDSHIPMODELDATA>
</DATA></instance>
<instance instanceid="2" typedefid="-1915183557" name="Only Slot Zero"><DATA>
<M_PGRIDSHIPMODELDATA name="m_pGridShipModelData" type="WOShipModelData" length="7" typedefid="520725191">
<ARRAY value="11" typedefid="520725191"/>
</M_PGRIDSHIPMODELDATA>
</DATA></instance>
<instance instanceid="3" typedefid="-1915183557" name="No Grid At All"><DATA>
</DATA></instance>
<instance instanceid="10" typedefid="520725191" name="Feisar_Combat"><DATA>
<M_TEAM name="m_team" type="char" length="32" typedefid="0"><ARRAY value="Feisar2048" typedefid="0"/></M_TEAM>
<M_LIVERY name="m_livery" type="char" length="32" typedefid="0"><ARRAY value="combat" typedefid="0"/></M_LIVERY>
</DATA></instance>
<instance instanceid="11" typedefid="520725191" name="Qirex_Agility"><DATA>
<M_TEAM name="m_team" type="char" length="32" typedefid="0"><ARRAY value="Qirex2048" typedefid="0"/></M_TEAM>
<M_LIVERY name="m_livery" type="char" length="32" typedefid="0"><ARRAY value="agility" typedefid="0"/></M_LIVERY>
</DATA></instance>
</mjolnir>"#;

#[test]
fn grid_craft_resolves_each_slot_independently() {
    let doc = parse(GRID_FIXTURE);

    let full = restriction_event(&doc, "Full Grid Event");
    assert_eq!(
        craft::grid_craft(&doc, full),
        vec![
            Some("Feisar2048\\1".to_string()),
            None, // an authored but empty slot
            Some("Qirex2048\\2".to_string()),
            None, // a dangling reference - id 999 names no instance
            Some("Feisar2048\\1".to_string()),
            Some("Qirex2048\\2".to_string()),
            Some("Feisar2048\\1".to_string()),
        ]
    );

    let partial = restriction_event(&doc, "Only Slot Zero");
    assert_eq!(
        craft::grid_craft(&doc, partial),
        vec![Some("Qirex2048\\2".to_string())],
        "the field carries only its own single <ARRAY> child on this shape - \
         see the doc comment's own '2050 - Event 3-4' case"
    );

    let none = restriction_event(&doc, "No Grid At All");
    assert_eq!(
        craft::grid_craft(&doc, none),
        Vec::<Option<String>>::new(),
        "no M_PGRIDSHIPMODELDATA field at all: nothing to override with"
    );
}

#[test]
fn a_guest_team_id_is_never_refused() {
    let doc = parse(RESTRICTION_FIXTURE);
    // Every restricted fixture event's own refused set is drawn from
    // `crate::race::NATIVE_TEAMS` alone - a guest (HD-roster) team id never
    // appears, matching `GameModeBase_IsShipTypeAllowed`'s own fallthrough
    // `return true` for a livery that matches none of the four native ones.
    for name in [
        "No Combat Or Agility",
        "No Agility Or Speed",
        "No Combat Or Speed",
    ] {
        let event = restriction_event(&doc, name);
        let refused = craft::refused_craft(&doc, event);
        assert!(
            refused.iter().all(|id| id.starts_with("AG_Systems2048")
                || id.starts_with("Auricom2048")
                || id.starts_with("Feisar2048")
                || id.starts_with("Piranha2048")
                || id.starts_with("Qirex2048")),
            "{name}: refused set named something outside the five native teams: {refused:?}"
        );
    }
}

#[test]
fn the_nine_named_events_get_their_years_elite_trophy_in_order() {
    use super::trophy::{NAMED, art_for};
    let art = art_for("2049 - Event 5-3", Some(1)).expect("named");
    assert_eq!(art.header_id, "TROPHY_2049_2_1");
    assert_eq!(art.callout_id, "TROPHY_2049_2_2");
    assert!(art.texture.ends_with(r"trophy\2049_elite_02.gtf"));
    for (i, name) in NAMED.iter().enumerate() {
        let art = art_for(name, None).expect("a named event needs no shape");
        assert!(
            art.texture
                .ends_with(&format!("{}_elite_{:02}.gtf", 2048 + i / 3, i % 3 + 1))
        );
    }
}

#[test]
fn a_cup_shape_draws_that_years_cup_and_other_shapes_draw_nothing() {
    use super::trophy::{art_for, has_page};
    let cup = art_for("2050 - Event 9", Some(11)).expect("shape 11 is the 2050 cup");
    assert_eq!(cup.header_id, "Cup_Name_2050");
    assert_eq!(cup.callout_id, "Cup_Callout_2050");
    assert!(cup.texture.ends_with(r"trophy\Cup2050.gtf"));
    assert_eq!(art_for("2048 - Event 1", Some(2)), None);
    assert!(has_page(Some(2)) && has_page(Some(9)) && !has_page(Some(5)) && !has_page(None));
}

#[test]
fn the_weapon_callout_follows_the_executables_decision_tree() {
    use super::callout::{Callout, DEFAULT_BITS, DEFAULT_PADS, law};
    // Every weapon on offer, both pad kinds: nothing to say.
    assert_eq!(
        law(DEFAULT_BITS, DEFAULT_PADS, false, false),
        Callout::Nothing
    );
    // `EliminatorWeapons` (1959) is all-offensive and has the elimination's
    // three defensive bits.
    assert_eq!(law(1959, 12, true, false), Callout::Nothing);
    // No pads, or the disable flag: weapons off.
    assert_eq!(law(DEFAULT_BITS, 0, false, false), Callout::WeaponsOff);
    assert_eq!(law(DEFAULT_BITS, 3, false, true), Callout::WeaponsOff);
    // One pad kind and every offensive weapon: the defensive icon.
    assert_eq!(law(DEFAULT_BITS, 1, false, false), Callout::DefensiveOff);
    // The other pad kind with every defensive weapon: the offensive icon.
    assert_eq!(law(DEFAULT_BITS, 2, false, false), Callout::OffensiveOff);
    // A partial set is listed, in bit order.
    assert_eq!(law(34, 3, false, false), Callout::Weapons(vec![1, 5]));
    assert_eq!(
        law(931, 12, true, false),
        Callout::Weapons(vec![0, 1, 5, 7, 8, 9])
    );
    // A set that names none of the eleven falls back to weapons off.
    assert_eq!(law(0, 3, false, false), Callout::WeaponsOff);
}

#[test]
fn the_callout_icons_and_names_run_in_weapon_type_bit_order() {
    use super::callout::{ICONS, NAME_IDS};
    assert_eq!(ICONS.len(), NAME_IDS.len());
    assert_eq!((ICONS[3], NAME_IDS[3]), ("speedup", "FE_TURBO"));
    assert_eq!((ICONS[8], NAME_IDS[8]), ("bomb", "FE_BOMB"));
    assert_eq!((ICONS[9], NAME_IDS[9]), ("mine", "FE_MINES"));
}

#[test]
fn map_roles_walk_the_chain_then_the_branches_and_leave_the_rest_alone() {
    use oag_title::MapRole;
    let doc = parse(
        r#"<mjolnir>
<instance instanceid="1" typedefid="-1353052320" name="2048 - Event 1"><DATA>
<M_PNEXTEVENT name="m_pNextEvent" type="GameModeBase" length="1" typedefid="366306753"><ARRAY value="2" typedefid="-1915183557"/></M_PNEXTEVENT>
</DATA></instance>
<instance instanceid="2" typedefid="-1915183557" name="2048 - Event 2"><DATA>
<M_PBRANCHEVENT name="m_pBranchEvent" type="GameModeBase" length="1" typedefid="366306753"><ARRAY value="3" typedefid="-1915183557"/></M_PBRANCHEVENT>
</DATA></instance>
<instance instanceid="3" typedefid="-1915183557" name="2048 - Event 2-1"><DATA>
<M_PNEXTEVENT name="m_pNextEvent" type="GameModeBase" length="1" typedefid="366306753"><ARRAY value="4" typedefid="-1915183557"/></M_PNEXTEVENT>
</DATA></instance>
<instance instanceid="4" typedefid="-1915183557" name="2048 - Event 2-2"><DATA>
<M_PNEXTEVENT name="m_pNextEvent" type="GameModeBase" length="1" typedefid="366306753"><ARRAY value="3" typedefid="-1915183557"/></M_PNEXTEVENT>
</DATA></instance>
<instance instanceid="5" typedefid="-1915183557" name="Mall Speed Lap - Flash"><DATA></DATA></instance>
<instance instanceid="6" typedefid="1018671239" name="Feisar - P Ship Challenge"><DATA></DATA></instance>
</mjolnir>"#,
    );
    let roles = map_roles(&doc);
    let role_of = |name: &str| roles.iter().find(|(n, _)| n == name).map(|(_, r)| *r);
    assert_eq!(role_of("2048 - Event 1"), Some(MapRole::Chain));
    assert_eq!(role_of("2048 - Event 2"), Some(MapRole::Chain));
    assert_eq!(
        role_of("2048 - Event 2-1"),
        Some(MapRole::Branch),
        "a chain event's branch"
    );
    assert_eq!(
        role_of("2048 - Event 2-2"),
        Some(MapRole::Branch),
        "the branch's own successor; the cycle back to Event 2-1 ends the walk"
    );
    assert_eq!(
        role_of("Mall Speed Lap - Flash"),
        Some(MapRole::SpeedLap),
        "a name of the speed-lap table's shape on no chain"
    );
    assert_eq!(role_of("Feisar - P Ship Challenge"), Some(MapRole::Side));
}

#[test]
fn an_elimination_score_bar_is_the_players_score() {
    let rule = |target| ObjectiveRule {
        objective_type: Some(objective_type::BEAT_VALUE),
        target: Some(target),
    };
    let objectives = EventObjectives {
        kind: EventKind::Elimination,
        pass: rule(50),
        elite: rule(100),
    };
    let tier = |score| {
        evaluate_tier(
            &objectives,
            &EventOutcome {
                score,
                ..EventOutcome::default()
            },
        )
    };
    assert_eq!(
        (tier(49), tier(50), tier(100)),
        (None, Some(Tier::Pass), Some(Tier::Elite))
    );
}

/// `2050 - Event 3-4`'s shape: pass Win, elite Kill1Opponent. A kill in fifth earns nothing (the
/// grader at `0x812b0ad2` writes progress 4 only with the pass met), a win with a kill is Elite.
#[test]
fn an_elite_without_the_pass_earns_nothing() {
    let objectives = EventObjectives {
        kind: EventKind::Race,
        pass: ObjectiveRule {
            objective_type: Some(objective_type::POSITION),
            target: Some(1),
        },
        elite: ObjectiveRule {
            objective_type: Some(objective_type::KILLS),
            target: Some(1),
        },
    };
    let tier = |place, kills| {
        evaluate_tier(
            &objectives,
            &EventOutcome {
                finished: true,
                place,
                kills,
                ..EventOutcome::default()
            },
        )
    };
    assert_eq!(
        (tier(5, 1), tier(1, 0), tier(1, 1)),
        (None, Some(Tier::Pass), Some(Tier::Elite))
    );
}

/// A destroyed craft is placed but has not finished: a finish bar fails, a position bar grades
/// the place.
#[test]
fn a_wreck_meets_a_position_bar_only() {
    let rule = |objective_type, target| ObjectiveRule {
        objective_type: Some(objective_type),
        target,
    };
    let wreck = EventOutcome {
        wrecked: true,
        place: 3,
        ..EventOutcome::default()
    };
    let with_pass = |pass| EventObjectives {
        kind: EventKind::Race,
        pass,
        elite: rule(objective_type::POSITION, Some(1)),
    };
    let top3 = with_pass(rule(objective_type::POSITION, Some(3)));
    assert_eq!(evaluate_tier(&top3, &wreck), Some(Tier::Pass));
    let top2 = with_pass(rule(objective_type::POSITION, Some(2)));
    assert_eq!(evaluate_tier(&top2, &wreck), None);
    let finish = with_pass(rule(objective_type::FINISH, None));
    assert_eq!(evaluate_tier(&finish, &wreck), None);
}

/// Fails if the HUD keeps counting to the pass bar of an event that is passed already.
#[test]
fn the_zone_goal_moves_from_the_pass_bar_to_the_elite_bar_to_the_best() {
    let rule = |target| ObjectiveRule {
        objective_type: Some(objective_type::BEAT_VALUE),
        target: Some(target),
    };
    let bars = EventObjectives {
        kind: EventKind::Zone,
        pass: rule(10),
        elite: rule(20),
    };
    assert_eq!(bars.zone_goal(None, Some(8)), Some(10));
    assert_eq!(
        bars.zone_goal(Some(oag_tables::race_campaign::Medal::Silver), Some(12)),
        Some(20)
    );
    assert_eq!(
        bars.zone_goal(Some(oag_tables::race_campaign::Medal::Gold), Some(31)),
        Some(31)
    );
}
