use std::collections::BTreeMap;

use super::*;

const DEFINITION: &str = r#"<Screen name="Top">
<PI_Track name="Vineta K"><Values type="Race" location="Data\Environments\01_Vineta_K"></Values></PI_Track>
<PI_Track name="Karbonis"><Values type="Classic" location="Data\ClassicsNS\01_Karbonis"></Values>
<Unlock MedalCount="1"></Unlock></PI_Track>
<PI_League name="Alpha"><Entry track="Vineta K"></Entry></PI_League>
<PI_League name="Classic"><Entry track="Karbonis"></Entry><Unlock MedalCount="1"></Unlock></PI_League>
<PI_Tournament name="Alpha"><Entry track="Vineta K"></Entry></PI_Tournament>
<PI_Tournament name="Classic"><Entry track="Karbonis"></Entry><Unlock MedalCount="3"></Unlock></PI_Tournament>
</Screen>"#;

const STATS: &str = r#"<Stats>
<RaceTimes Bronze="6" Flash="124" Phantom="122" Rapier="109" Silver="3" Vector="124" Venom="105"/>
<ZoneMedals Bronze="20" Gold="30" Silver="25"/></Stats>"#;

fn campaign() -> PureCampaign {
    let figures = pure_campaign::parse_stats(STATS).unwrap();
    PureCampaign {
        definition: pure_campaign::parse(DEFINITION).unwrap(),
        stats: ["Vineta K", "Karbonis"]
            .into_iter()
            .map(|name| (name.to_string(), figures))
            .collect::<BTreeMap<_, _>>(),
    }
}

type Held<'a> = &'a [(&'a str, Medal)];

fn between(before: Held<'_>, after: Held<'_>, raced: PureClass) -> Vec<(Kind, String)> {
    let of = |held: Held<'_>| {
        let held: Vec<(String, Medal)> = held.iter().map(|(n, m)| ((*n).to_string(), *m)).collect();
        move |name: &str| held.iter().find(|(n, _)| n == name).map(|(_, m)| *m)
    };
    opened_since(&campaign(), &of(before), &of(after), raced, "Championship")
        .into_iter()
        .map(|entry| (entry.kind, entry.name))
        .collect()
}

const GOLD_AT_VINETA: Held<'static> = &[("race/Vineta K/Venom", Medal::Gold)];

#[test]
fn a_gold_that_meets_a_count_lists_the_league_before_the_circuit_it_opens() {
    assert_eq!(
        between(&[], GOLD_AT_VINETA, PureClass::Venom),
        [
            (Kind::League, "Classic".to_string()),
            (Kind::Track, "Karbonis".to_string()),
        ]
    );
}

#[test]
fn a_silver_or_a_gold_already_held_opens_nothing() {
    let silver: Held<'_> = &[("race/Vineta K/Venom", Medal::Silver)];
    assert!(between(&[], silver, PureClass::Venom).is_empty());
    assert!(between(GOLD_AT_VINETA, GOLD_AT_VINETA, PureClass::Venom).is_empty());
}

#[test]
fn a_new_championship_medal_names_the_class_after_the_one_raced() {
    for (raced, next) in [
        (PureClass::Venom, PureClass::Flash),
        (PureClass::Rapier, PureClass::Phantom),
    ] {
        let name = format!("tournament/Championship/{}", raced.title());
        let held: Held<'_> = &[(name.as_str(), Medal::Bronze)];
        assert_eq!(
            between(&[], held, raced),
            [(Kind::Class(next), String::new())]
        );
        assert!(between(held, held, raced).is_empty(), "already held");
    }
}

#[test]
fn flash_opens_the_liveries_and_then_rapier() {
    let held: Held<'_> = &[("tournament/Championship/Flash", Medal::Silver)];
    assert_eq!(
        between(&[], held, PureClass::Flash),
        [
            (Kind::Liveries, String::new()),
            (Kind::Class(PureClass::Rapier), String::new()),
        ]
    );
}

#[test]
fn vector_opens_no_class_and_other_tournaments_open_none() {
    let vector: Held<'_> = &[("tournament/Championship/Vector", Medal::Gold)];
    assert!(between(&[], vector, PureClass::Vector).is_empty());
    let alpha: Held<'_> = &[("tournament/Alpha/Venom", Medal::Silver)];
    assert!(between(&[], alpha, PureClass::Venom).is_empty());
    let elsewhere: Held<'_> = &[("tournament/Championship/Phantom", Medal::Gold)];
    assert!(
        between(&[], elsewhere, PureClass::Venom).is_empty(),
        "only the class just raced is checked"
    );
}
