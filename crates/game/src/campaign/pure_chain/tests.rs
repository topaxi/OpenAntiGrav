use std::collections::BTreeMap;

use super::*;
use oag_raceplay::campaign::pure_list::Words;
use oag_tables::pure_campaign;

const DEFINITION: &str = r#"<Screen name="Top">
<PI_Track name="Vineta K"><Values type="Race" location="Data\Environments\01_Vineta_K"></Values></PI_Track>
<PI_Track name="Karbonis"><Values type="Classic" location="Data\ClassicsNS\01_Karbonis"></Values>
<Unlock MedalCount="2"></Unlock></PI_Track>
<PI_Track name="Zone 1"><Values type="Zone" location="Data\Zone\01_Zone"></Values></PI_Track>
<PI_Track name="Zone 2"><Values type="Zone" location="Data\Zone\02_Zone"></Values>
<Unlock Track="Zone 1" medal="bronze"></Unlock></PI_Track>
<PI_League name="Alpha"><Entry track="Vineta K"></Entry></PI_League>
<PI_League name="Classic"><Entry track="Karbonis"></Entry><Unlock MedalCount="1"></Unlock></PI_League>
<PI_Tournament name="Alpha"><Entry track="Vineta K"></Entry></PI_Tournament>
<PI_Tournament name="Beta"><Entry track="Vineta K"></Entry>
<Unlock Tournament="Alpha" class="asSelected" medal="Any"></Unlock></PI_Tournament>
</Screen>"#;

const STATS: &str = r#"<Stats>
<RaceTimes Bronze="6" Flash="124" Phantom="122" Rapier="109" Silver="3" Vector="124" Venom="105"/>
<ZoneMedals Bronze="20" Gold="30" Silver="25"/></Stats>"#;

const SKIN: &str = r#"
<Screen name="Main Menu"><Menu name="Mode"><Entry idstring="Single Player"/><Entry idstring="Multiplayer"/><Entry idstring="Profile"/><Entry idstring="On Line"/><noEntry idstring="Teasers"/></Menu></Screen>
<Screen name="Single Player">
  <Menu name="Mode"><Entry idstring="Arcade"/><Entry idstring="Tournament"/><Entry idstring="Time Trial"/><Entry idstring="Zone"/><Entry idstring="Free Play"/></Menu>
  <Redirect>
    <Entry item="Mode" equals="Arcade" goto="Class Selection"/>
    <Entry item="Mode" equals="Tournament" goto="Class Selection"/>
    <Entry item="Mode" equals="Time Trial" goto="Class Selection"/>
    <Entry item="Mode" equals="Zone" goto="Zone Track Selection"/>
    <Entry item="Mode" equals="Free Play" goto="Class Selection"/>
    <Default goto="To Be Done"/>
  </Redirect>
</Screen>"#;

const SELECTION: &str = r#"
<Screen name="Class Selection">
  <Menu name="Class"><Entry idstring="Vector"/><Entry idstring="Venom"/><Entry idstring="Flash"/><Entry idstring="Rapier"/><Entry idstring="Phantom"/></Menu>
  <Redirect name="Single Player Redirect">
    <Entry item="Single Player->Mode" equals="Tournament" goto="Tournament Selection"/>
    <Default goto="League Selection"/>
  </Redirect>
</Screen>
<Screen name="League Selection"><Redirect><Default goto="Track Selection"/></Redirect></Screen>
<Screen name="Tournament Selection"><Redirect><Default goto="Team Selection"/></Redirect></Screen>
<Screen name="Track Selection"><Redirect><Default goto="Team Selection"/></Redirect></Screen>
<Screen name="Zone Track Selection"><Redirect><Default goto="Launch Game"/></Redirect></Screen>
<Screen name="Team Selection"><Redirect><Default goto="Launch Game"/></Redirect></Screen>"#;

const START: oag_title::ClassGate = oag_title::ClassGate {
    at_start: &["Vector", "Venom"],
    opened_by: "Championship",
};

fn chain() -> Chain {
    let figures = pure_campaign::parse_stats(STATS).unwrap();
    let campaign = PureCampaign {
        definition: pure_campaign::parse(DEFINITION).unwrap(),
        stats: ["Vineta K", "Karbonis", "Zone 1", "Zone 2"]
            .into_iter()
            .map(|name| (name.to_string(), figures))
            .collect::<BTreeMap<_, _>>(),
    };
    Chain::new(
        campaign,
        oag_tables::pure_flow::parse(SKIN, SELECTION).unwrap(),
        PureClass::Vector,
    )
}

fn names() -> (Words, impl Fn(&str) -> String) {
    let words = Words {
        gold: "GOLD".into(),
        silver: "SILVER".into(),
        bronze: "BRONZE".into(),
    };
    (words, |name: &str| name.to_uppercase())
}

fn view(chain: &Chain, held: &[(&str, Medal)], unlock_all: bool) -> View {
    let (words, say) = names();
    let medal_of = |name: &str| held.iter().find(|(n, _)| *n == name).map(|(_, m)| *m);
    chain.view(
        &Profile {
            medal_of: &medal_of,
            unlock_all,
            classes_at_start: Some(START),
        },
        &Names {
            name_of: &say,
            words: &words,
            describe: &|screen, item, value| format!("{screen}>{item}>{value}"),
        },
    )
}

fn pick(chain: &mut Chain, tag: usize, held: &[(&str, Medal)]) -> Chosen {
    let medal_of = |name: &str| held.iter().find(|(n, _)| *n == name).map(|(_, m)| *m);
    chain.choose(
        tag,
        &Profile {
            medal_of: &medal_of,
            unlock_all: false,
            classes_at_start: Some(START),
        },
    )
}

fn labels(view: &View) -> Vec<&str> {
    view.rows.iter().map(|r| r.label.as_str()).collect()
}

#[test]
fn single_player_lists_the_modes_the_disc_authors() {
    let chain = chain();
    let view = view(&chain, &[], false);
    assert_eq!(view.title, "SINGLE PLAYER");
    assert_eq!(
        labels(&view),
        ["ARCADE", "TOURNAMENT", "TIME TRIAL", "ZONE", "FREE PLAY"]
    );
}

#[test]
fn single_player_rows_carry_the_disc_s_description_of_each_mode() {
    let chain = chain();
    let view = view(&chain, &[], false);
    let described: Vec<&str> = view.rows.iter().map(|r| r.description.as_str()).collect();
    assert_eq!(
        described,
        [
            "Single Player>Mode>Arcade",
            "Single Player>Mode>Tournament",
            "Single Player>Mode>Time Trial",
            "Single Player>Mode>Zone",
            "Single Player>Mode>Free Play"
        ]
    );
}

#[test]
fn the_main_menu_is_the_discs_own_four_rows_each_described_under_its_screen() {
    let chain = chain();
    let (words, say) = names();
    let view = chain.main_view(&Names {
        name_of: &say,
        words: &words,
        describe: &|screen, item, value| format!("{screen}>{item}>{value}"),
    });
    assert_eq!(view.title, "MAIN MENU");
    assert_eq!(
        labels(&view),
        ["SINGLE PLAYER", "MULTIPLAYER", "PROFILE", "ON LINE"]
    );
    assert_eq!(view.rows[2].description, "Main Menu>Mode>Profile");
    assert!(view.context.is_empty());
}

#[test]
fn a_fresh_profile_offers_vector_and_venom_only() {
    let mut chain = chain();
    pick(&mut chain, 0, &[]);
    assert_eq!(labels(&view(&chain, &[], false)), ["VECTOR", "VENOM"]);
    assert_eq!(
        labels(&view(&chain, &[], true)),
        ["VECTOR", "VENOM", "FLASH", "RAPIER", "PHANTOM"],
        "--unlock-all offers every class"
    );
    assert_eq!(
        pick(&mut chain, 2, &[]),
        Chosen::Refused,
        "Flash is not offered, so it cannot be chosen by number either"
    );
}

const CHAIN_OF_CLASSES: [(&str, &str, &str); 3] = [
    ("Venom", "FLASH", "Flash"),
    ("Flash", "RAPIER", "Rapier"),
    ("Rapier", "PHANTOM", "Phantom"),
];

#[test]
fn a_medal_in_alpha_or_beta_opens_no_class() {
    let mut chain = chain();
    pick(&mut chain, 0, &[]);
    for (before, _, _) in CHAIN_OF_CLASSES {
        for tournament in ["Alpha", "Beta"] {
            let name = format!("tournament/{tournament}/{before}");
            let held = [(name.as_str(), Medal::Bronze)];
            let offered = labels(&view(&chain, &held, false)).len();
            assert_eq!(offered, 2, "{name} opens nothing");
        }
    }
}

#[test]
fn any_championship_medal_opens_the_next_class_and_only_that_one() {
    let mut chain = chain();
    pick(&mut chain, 0, &[]);
    for (index, (before, opens, _)) in CHAIN_OF_CLASSES.iter().enumerate() {
        for medal in [Medal::Bronze, Medal::Silver, Medal::Gold] {
            let name = format!("tournament/Championship/{before}");
            let held = [(name.as_str(), medal)];
            let shown = view(&chain, &held, false);
            let got = labels(&shown);
            if index == 0 {
                assert_eq!(got, ["VECTOR", "VENOM", *opens], "{name} {medal:?}");
            } else {
                assert!(
                    !got.contains(opens),
                    "{name} alone does not skip the class before it"
                );
            }
        }
    }
    let all = [
        ("tournament/Championship/Venom", Medal::Bronze),
        ("tournament/Championship/Flash", Medal::Silver),
        ("tournament/Championship/Rapier", Medal::Gold),
    ];
    assert_eq!(
        labels(&view(&chain, &all, false)),
        ["VECTOR", "VENOM", "FLASH", "RAPIER", "PHANTOM"]
    );
    let vector = [("tournament/Championship/Vector", Medal::Gold)];
    assert_eq!(
        labels(&view(&chain, &vector, false)),
        ["VECTOR", "VENOM"],
        "Vector's medal opens Venom, which is open already"
    );
}

fn classic_league_listed(held: &[(String, Medal)]) -> bool {
    let chain = chain();
    let medal_of = |name: &str| held.iter().find(|(n, _)| n == name).map(|(_, m)| *m);
    let (words, say) = names();
    let mut chain = chain;
    pick(&mut chain, 0, &[]);
    pick(&mut chain, 1, &[]);
    let shown = chain.view(
        &Profile {
            medal_of: &medal_of,
            unlock_all: false,
            classes_at_start: Some(START),
        },
        &Names {
            name_of: &say,
            words: &words,
            describe: &|_, _, _| String::new(),
        },
    );
    let _ = &words;
    labels(&shown).contains(&"CLASSIC")
}

#[test]
fn only_golds_count_toward_a_medal_count_gate() {
    let held = |medal| {
        vec![
            ("zone/Zone 1".to_string(), medal),
            ("race/Vineta K/Venom".to_string(), medal),
        ]
    };
    assert!(!classic_league_listed(&held(Medal::Bronze)));
    assert!(!classic_league_listed(&held(Medal::Silver)));
    assert!(classic_league_listed(&[(
        "race/Vineta K/Venom".to_string(),
        Medal::Gold
    )]));
}

#[test]
fn arcade_walks_class_league_circuit_and_starts_the_single_race_event() {
    let mut chain = chain();
    assert_eq!(pick(&mut chain, 0, &[]), Chosen::Advanced);
    assert_eq!(chain.at(), Step::Class);
    assert_eq!(pick(&mut chain, 1, &[]), Chosen::Advanced);
    assert_eq!(chain.at(), Step::League);
    let leagues = view(&chain, &[], false);
    assert_eq!(
        labels(&leagues),
        ["ALPHA"],
        "the league that wants a medal is not offered, as on the original's fresh profile"
    );
    assert_eq!(leagues.context, "ARCADE  -  VENOM");
    assert_eq!(
        pick(&mut chain, 1, &[]),
        Chosen::Refused,
        "nor chosen by number"
    );
    assert_eq!(pick(&mut chain, 0, &[]), Chosen::Advanced);
    assert_eq!(chain.at(), Step::Track);
    let Chosen::Start(event) = pick(&mut chain, 0, &[]) else {
        panic!("the circuit starts the event");
    };
    assert_eq!(event.name, "race/Vineta K/Venom");
}

#[test]
fn a_gold_opens_the_league_and_the_circuit_it_gates() {
    let mut chain = chain();
    pick(&mut chain, 0, &[]);
    pick(&mut chain, 1, &[]);
    let bronzes = [
        ("zone/Zone 1", Medal::Bronze),
        ("tournament/Alpha/Venom", Medal::Silver),
    ];
    assert_eq!(labels(&view(&chain, &bronzes, false)), ["ALPHA"]);
    let one = [("zone/Zone 1", Medal::Gold)];
    assert_eq!(labels(&view(&chain, &one, false)), ["ALPHA", "CLASSIC"]);
    assert_eq!(pick(&mut chain, 1, &one), Chosen::Advanced);
    assert_eq!(
        labels(&view(&chain, &one, false)),
        Vec::<&str>::new(),
        "Karbonis wants two medals and one is held"
    );
    let two = [
        ("zone/Zone 1", Medal::Gold),
        ("tournament/Alpha/Venom", Medal::Gold),
    ];
    assert_eq!(labels(&view(&chain, &two, false)), ["KARBONIS"]);
}

#[test]
fn a_time_trial_circuit_starts_the_time_trial_and_shows_that_events_medal() {
    let mut chain = chain();
    pick(&mut chain, 2, &[]);
    pick(&mut chain, 1, &[]);
    pick(&mut chain, 0, &[]);
    let held = [
        ("timetrial/Vineta K/Venom", Medal::Silver),
        ("race/Vineta K/Venom", Medal::Gold),
    ];
    let tracks = view(&chain, &held, false);
    assert_eq!(tracks.rows[0].status, Status::Medal(Medal::Silver));
    let Chosen::Start(event) = pick(&mut chain, 0, &held) else {
        panic!("started");
    };
    assert_eq!(event.name, "timetrial/Vineta K/Venom");
}

#[test]
fn a_tournament_skips_the_league_and_lists_only_what_is_open() {
    let mut chain = chain();
    pick(&mut chain, 1, &[]);
    pick(&mut chain, 1, &[]);
    assert_eq!(chain.at(), Step::Tournament);
    assert_eq!(labels(&view(&chain, &[], false)), ["ALPHA"]);
    assert_eq!(pick(&mut chain, 1, &[]), Chosen::Refused);
    let held = [("tournament/Alpha/Venom", Medal::Bronze)];
    let tournaments = view(&chain, &held, false);
    assert_eq!(labels(&tournaments), ["ALPHA", "BETA"]);
    assert_eq!(tournaments.rows[0].status, Status::Medal(Medal::Bronze));
    let Chosen::Start(event) = pick(&mut chain, 1, &held) else {
        panic!("Beta opens on an Alpha medal in the class being played");
    };
    assert_eq!(event.name, "tournament/Beta/Venom");
}

#[test]
fn zone_has_no_class_and_lists_only_the_circuits_it_has_opened() {
    let mut chain = chain();
    assert_eq!(pick(&mut chain, 3, &[]), Chosen::Advanced);
    assert_eq!(chain.at(), Step::ZoneTrack);
    assert_eq!(labels(&view(&chain, &[], false)), ["ZONE 1"]);
    assert_eq!(pick(&mut chain, 1, &[]), Chosen::Refused);
    let bronze = [("zone/Zone 1", Medal::Bronze)];
    assert_eq!(labels(&view(&chain, &bronze, false)), ["ZONE 1", "ZONE 2"]);
    let Chosen::Start(event) = pick(&mut chain, 0, &[]) else {
        panic!("started");
    };
    assert_eq!(event.name, "zone/Zone 1");
}

#[test]
fn free_play_picks_a_circuit_and_starts_no_event() {
    let mut chain = chain();
    pick(&mut chain, 4, &[]);
    pick(&mut chain, 1, &[]);
    pick(&mut chain, 0, &[]);
    let held = [("race/Vineta K/Venom", Medal::Gold)];
    assert_eq!(
        view(&chain, &held, false).rows[0].status,
        Status::Open,
        "no medal is shown for a mode that awards none"
    );
    let Chosen::Start(event) = pick(&mut chain, 0, &[]) else {
        panic!("started");
    };
    assert_eq!(event.name, "freeplay/Vineta K/Venom");
    assert_eq!(event.cell.mode, oag_tables::race_campaign::Mode::Race);
    assert_eq!(
        [1, 2, 3, 8].map(|place| event
            .cell
            .evaluate_medal(place, oag_pure::TITLE.campaign.counting_modes)),
        [None; 4],
        "no place earns a medal"
    );
    assert!(pure_campaign::is_free_play(&event.name));
    assert_eq!(
        pure_campaign::free_play_parts(&event.name),
        Some(("Vineta K", PureClass::Venom))
    );
    chain.return_to(&event);
    assert_eq!(chain.at(), Step::Track);
    assert_eq!(chain.mode_name(), "Free Play");
}

#[test]
fn back_steps_to_the_screen_before_and_closes_from_the_first() {
    let mut chain = chain();
    pick(&mut chain, 0, &[]);
    pick(&mut chain, 0, &[]);
    assert_eq!(chain.at(), Step::League);
    assert!(chain.back());
    assert_eq!(chain.at(), Step::Class);
    assert!(chain.back());
    assert_eq!(chain.at(), Step::Mode);
    assert!(!chain.back());
}

#[test]
fn coming_back_from_a_race_lands_on_the_screen_that_picked_it() {
    let mut chain = chain();
    let event = chain
        .campaign()
        .events(PureClass::Venom)
        .into_iter()
        .find(|e| e.name == "timetrial/Vineta K/Venom")
        .unwrap();
    chain.return_to(&event);
    assert_eq!(chain.at(), Step::Track);
    assert_eq!(chain.class(), PureClass::Venom);
    assert_eq!(chain.tag_of(&event), Some(0));
    assert!(chain.back());
    assert_eq!(chain.at(), Step::League);
}

#[test]
fn every_mode_the_flow_names_is_one_this_chain_knows() {
    for mode in chain().modes() {
        assert!(ModeKind::of(mode).is_some(), "{mode}");
    }
}

#[test]
fn each_screens_rows_carry_the_disc_description_keyed_by_screen_item_and_value() {
    let mut chain = chain();
    let descriptions = |chain: &Chain| {
        view(chain, &[], false)
            .rows
            .into_iter()
            .map(|row| row.description)
            .collect::<Vec<_>>()
    };
    assert_eq!(pick(&mut chain, 0, &[]), Chosen::Advanced);
    assert_eq!(
        descriptions(&chain),
        [
            "Class Selection>Class>Vector",
            "Class Selection>Class>Venom"
        ]
    );
    assert_eq!(pick(&mut chain, 1, &[]), Chosen::Advanced);
    assert_eq!(descriptions(&chain), ["League Selection>League>Alpha"]);
    assert_eq!(pick(&mut chain, 0, &[]), Chosen::Advanced);
    assert_eq!(descriptions(&chain), ["Track Selection>Track>Vineta K"]);
}
