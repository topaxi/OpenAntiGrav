use oag_raceplay::campaign::pure_list::*;
use oag_tables::pure_ai_stats::PureClass;
use oag_tables::pure_campaign::{self};
use oag_tables::race_campaign::Medal;
use std::collections::BTreeMap;

const DEFINITION: &str = r#"<Screen name="Top">
<PI_Track name="Vineta K"><Values type="Race" location="Data\Environments\01_Vineta_K"></Values></PI_Track>
<PI_Track name="Karbonis"><Values type="Classic" location="Data\ClassicsNS\01_Karbonis"></Values>
<Unlock MedalCount="2"></Unlock></PI_Track>
<PI_Track name="Zone 1"><Values type="Zone" location="Data\Zone\01_Zone"></Values></PI_Track>
<PI_Track name="Zone 2"><Values type="Zone" location="Data\Zone\02_Zone"></Values>
<Unlock Track="Zone 1" medal="bronze"></Unlock></PI_Track>
<PI_League name="Alpha"><Entry track="Vineta K"></Entry></PI_League>
<PI_League name="Classic"><Entry track="Karbonis"></Entry></PI_League>
<PI_Tournament name="Alpha"><Entry track="Vineta K"></Entry></PI_Tournament>
<PI_Tournament name="Beta"><Entry track="Vineta K"></Entry>
<Unlock Tournament="Alpha" class="asSelected" medal="Any"></Unlock></PI_Tournament>
</Screen>"#;

const STATS: &str = r#"<Stats>
<RaceTimes Bronze="6" Flash="124" Phantom="122" Rapier="109" Silver="3" Vector="124" Venom="105"/>
<ZoneMedals Bronze="20" Gold="30" Silver="25"/></Stats>"#;

fn campaign() -> PureCampaign {
    let figures = pure_campaign::parse_stats(STATS).unwrap();
    PureCampaign {
        definition: pure_campaign::parse(DEFINITION).unwrap(),
        stats: ["Vineta K", "Karbonis", "Zone 1", "Zone 2"]
            .into_iter()
            .map(|name| (name.to_string(), figures))
            .collect(),
    }
}

#[test]
fn classic_circuits_resolve_through_the_campaigns_own_locations() {
    let campaign = campaign();
    assert_eq!(
        campaign.track_entry("Karbonis").as_deref(),
        Some(r"Data\ClassicsNS\01_Karbonis\track.vex")
    );
    assert_eq!(
        campaign.track_entry("Zone 1"),
        None,
        "Zone circuits go the Zone way"
    );
}

#[test]
fn a_vector_event_races_in_vector_and_a_zone_event_races_venom() {
    use oag_raceplay::campaign::launch::{plan_cell, plan_cell_for};
    let ladder = oag_pure::TITLE.race.speed_classes.unwrap().names;
    let campaign = campaign();
    let entry = |id: &str| {
        campaign
            .track_entry(id)
            .or_else(|| Some(format!("zone {id}")))
    };
    let by = |class: PureClass, name: &str| {
        campaign
            .events(class)
            .into_iter()
            .find(|e| e.name == name)
            .unwrap()
    };
    let race = by(PureClass::Vector, "race/Vineta K/Vector");
    let plan = plan_cell_for(&race.cell, "Phantom", ladder, |_, id| entry(id)).unwrap();
    assert_eq!(
        (plan.class.as_str(), plan.class_is_fallback),
        ("Vector", false)
    );
    let plan = plan_cell(&race.cell, "Phantom", |_, id| entry(id)).unwrap();
    assert_eq!(
        (plan.class.as_str(), plan.class_is_fallback),
        ("Phantom", true),
        "a title with the four-rung ladder falls back, as it always did"
    );
    let zone = by(PureClass::Vector, "zone/Zone 1");
    let plan = plan_cell_for(&zone.cell, "Phantom", ladder, |_, id| entry(id)).unwrap();
    assert_eq!(
        (plan.class.as_str(), plan.class_is_fallback),
        ("venom", false),
        "a Zone cell races Venom whatever class the RACE page holds"
    );
    let tournament = by(PureClass::Flash, "tournament/Alpha/Flash");
    let plan = plan_cell_for(&tournament.cell, "Phantom", ladder, |_, id| entry(id)).unwrap();
    assert_eq!(plan.class, "Flash");
}

#[test]
fn a_gated_team_is_locked_until_the_disc_says_otherwise() {
    let xml = DEFINITION.replace(
        "<PI_League name=\"Alpha\">",
        r#"<PI_Team name="Zone"><Values location="Data\Ships\Zone"></Values>
<Unlock Track="Zone 1" medal="Gold"></Unlock></PI_Team>
<PI_Team name="Feisar"><Values location="Data\Ships\Feisar"></Values></PI_Team>
<PI_League name="Alpha">"#,
    );
    let campaign = PureCampaign {
        definition: pure_campaign::parse(&xml).unwrap(),
        stats: BTreeMap::new(),
    };
    let none = |_: &str| None;
    assert_eq!(locked_teams(&campaign, &none, "Venom"), ["Zone"]);
    let bronze = |name: &str| (name == "zone/Zone 1").then_some(Medal::Bronze);
    assert_eq!(
        locked_teams(&campaign, &bronze, "Venom"),
        ["Zone"],
        "bronze is not gold"
    );
    let gold = |name: &str| (name == "zone/Zone 1").then_some(Medal::Gold);
    assert!(locked_teams(&campaign, &gold, "Venom").is_empty());
}

/// The race box hides what the chain would not list: a Classic circuit behind a medal total, a
/// Beta circuit behind a tournament medal at the class being raced, and the classes past Venom.
#[test]
fn the_race_box_hides_what_the_profile_has_not_opened() {
    use crate::unlock;
    use oag_raceplay::campaign::unlock::{Gate, Raced};
    use std::sync::Arc;

    let xml = DEFINITION.replace(
        "<PI_Tournament name=\"Alpha\">",
        r#"<PI_League name="Beta"><Entry track="Sol 2"></Entry>
<Unlock Tournament="Alpha" class="asSelected" medal="Any"></Unlock></PI_League>
<PI_Track name="Sol 2"><Values type="Race" location="Data\Environments\02_Sol"></Values></PI_Track>
<PI_Tournament name="Alpha">"#,
    );
    let campaign = PureCampaign {
        definition: pure_campaign::parse(&xml).unwrap(),
        stats: BTreeMap::new(),
    };
    let tracks = ["Race", "Classic", "Zone"]
        .into_iter()
        .flat_map(|kind| oag_raceplay::catalogue::tracks_of_kind(&xml, kind))
        .collect::<Vec<_>>();
    let gate = Gate::on_list(Arc::new(PureDisc {
        campaign,
        root_screens: None,
    }));
    let title = oag_pure::TITLE;
    let offered = |store: &oag_records::Store, class| {
        let raced = Raced {
            mode: oag_race::Mode::SingleRace,
            class,
        };
        gate.offered(&tracks, store, title.name, raced)
            .into_iter()
            .map(|track| track.id)
            .collect::<Vec<_>>()
    };
    let classes = |store: &oag_records::Store| {
        unlock::race_page_classes(title, store)
            .into_iter()
            .map(|choice| choice.label)
            .collect::<Vec<_>>()
    };

    let mut store = oag_records::Store::default();
    assert_eq!(offered(&store, "venom"), ["Vineta K", "Zone 1"]);
    assert_eq!(classes(&store), ["VECTOR", "VENOM"]);
    assert_eq!(
        oag_raceplay::campaign::unlock::open_class(title, &store, "phantom"),
        "vector"
    );

    for cell in [
        "race/Vineta K/Venom",
        "tournament/Alpha/Venom",
        "zone/Zone 1",
    ] {
        store.record_campaign(title.name, cell, Some(oag_records::Medal::Gold), None);
    }
    assert_eq!(
        offered(&store, "venom"),
        ["Vineta K", "Sol 2", "Karbonis", "Zone 1", "Zone 2"]
    );
    assert_eq!(
        offered(&store, "flash"),
        ["Vineta K", "Karbonis", "Zone 1", "Zone 2"],
        "Beta's row names the class being raced"
    );
    assert_eq!(
        classes(&store),
        ["VECTOR", "VENOM"],
        "Championship opens a class, not Alpha"
    );
    store.record_campaign(
        title.name,
        "tournament/Championship/Venom",
        Some(oag_records::Medal::Bronze),
        None,
    );
    assert_eq!(classes(&store), ["VECTOR", "VENOM", "FLASH"]);
}

/// Only Pure gates classes: every other title's race page lists its whole ladder.
#[test]
fn no_other_title_cuts_its_race_page_classes() {
    let fresh = oag_records::Store::default();
    for title in [
        oag_pulse::TITLE,
        oag_hd::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ] {
        assert_eq!(
            crate::unlock::race_page_classes(title, &fresh),
            crate::scoreboard::speed_class_choices(title),
            "{}",
            title.name
        );
        assert_eq!(
            oag_raceplay::campaign::unlock::open_class(title, &fresh, "phantom"),
            "phantom",
            "{}",
            title.name
        );
    }
}
