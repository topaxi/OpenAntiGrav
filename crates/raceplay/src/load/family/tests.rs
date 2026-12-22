use crate::Options;
use crate::load::roster::teams;

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

fn grid(
    title: &'static oag_title::Title,
    player: &str,
    available: &[&str],
    seed: u64,
) -> Vec<String> {
    let options = Options {
        seed: Some(seed),
        ..Options::default()
    };
    teams(title, &options, player, &ids(available), &mut Vec::new())
}

const PSP_TEAMS: [&str; 8] = [
    "AG_Systems",
    "Assegai",
    "EGX",
    "Feisar",
    "Goteki",
    "Piranha",
    "Qirex",
    "Triakis",
];

/// 2048's and Omega's teams definition as the loader reads it: the five bare
/// 2048-era ids beside the HD-derived twelve.
fn two_rosters() -> Vec<&'static str> {
    let mut all = oag_2048::race::NATIVE_TEAMS.to_vec();
    all.extend(oag_2048::race::GUEST_TEAMS);
    all
}

/// The draw of one id per team is pinned slot for slot: the titles with one
/// roster, and a split grid's HD-derived side.
#[test]
fn a_title_with_one_roster_draws_the_grid_it_always_drew() {
    let hd = oag_2048::race::GUEST_TEAMS;
    for (title, player, list, seed, expected) in [
        (
            oag_pulse::TITLE,
            "Assegai",
            &PSP_TEAMS[..],
            1,
            "Assegai Qirex Goteki EGX Triakis Feisar Piranha AG_Systems",
        ),
        (
            oag_pulse::TITLE,
            "Assegai",
            &PSP_TEAMS[..],
            9,
            "Assegai Qirex Feisar EGX Goteki Piranha AG_Systems Triakis",
        ),
        (
            oag_pure::TITLE,
            "Feisar",
            &PSP_TEAMS[..],
            1,
            "Feisar Qirex Goteki Assegai Triakis EGX Piranha AG_Systems",
        ),
        (
            oag_hd::TITLE,
            "Feisar",
            &hd[..],
            1,
            "Feisar Harimau Triakis Piranha EGX Icaras Mirage Auricom",
        ),
        (
            oag_hd::TITLE,
            "Feisar_c1",
            &hd[..],
            9,
            "Feisar_c1 Harimau_c1 Assegai_c1 Goteki_c1 EGX_c1 Qirex_c1 Mirage_c1 Icaras_c1",
        ),
        (
            oag_2048::TITLE,
            "Feisar",
            &hd[..],
            1,
            "Feisar Harimau Triakis Piranha EGX Icaras Mirage Auricom",
        ),
        (
            oag_2048::TITLE,
            "Feisar_c1",
            &hd[..],
            9,
            "Feisar_c1 Harimau_c1 Assegai_c1 Goteki_c1 EGX_c1 Qirex_c1 Mirage_c1 Icaras_c1",
        ),
        (
            oag_omega::TITLE,
            "FEISAR_C1",
            &hd[..],
            1,
            "FEISAR_C1 Harimau_c1 Triakis_c1 Piranha_c1 EGX_c1 Icaras_c1 Mirage_c1 Auricom_c1",
        ),
    ] {
        assert_eq!(
            grid(title, player, list, seed).join(" "),
            expected,
            "{} seed {seed}",
            title.name
        );
    }
}

fn assert_numbered_field(slots: &[String], what: &str) {
    let base_of = |id: &str| id.split('\\').next().unwrap_or(id).to_ascii_lowercase();
    let mut first: Vec<String> = slots[1..5].iter().map(|id| base_of(id)).collect();
    first.sort();
    first.dedup();
    assert_eq!(
        first.len(),
        4,
        "{what}: four distinct teams lead: {slots:?}"
    );
    assert!(
        !first.contains(&base_of(&slots[0])),
        "{what}: the player's team repeats only after the other four: {slots:?}"
    );
    assert!(
        !slots[1..]
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&slots[0])),
        "{what}: the player's own craft is flown twice: {slots:?}"
    );
    for team in &slots[1..] {
        let (base, craft) = team
            .split_once('\\')
            .unwrap_or_else(|| panic!("{what}: {team} names no craft: {slots:?}"));
        assert!(
            oag_2048::race::NATIVE_TEAMS.contains(&base),
            "{what}: {team} is not a 2048-era team: {slots:?}"
        );
        assert!(
            ["1", "2", "3"].contains(&craft),
            "{what}: {team}: no authored grid fields a prototype"
        );
    }
    let mut unique = slots[1..].to_vec();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 7, "{what}: {slots:?}");
}

/// A 2048-era pick meets 2048-era craft, from either list a caller hands in:
/// the loader's own read of the definition, and the front end's, which leaves
/// the bare 2048-era ids out.
#[test]
fn a_2048_era_pick_meets_only_2048_era_craft() {
    let front_end = oag_2048::race::GUEST_TEAMS;
    let definition = two_rosters();
    let omega = two_rosters();
    let mut team_mates = 0;
    for seed in 0..32 {
        for (what, title, list) in [
            ("2048 definition", oag_2048::TITLE, &definition[..]),
            ("2048 front end", oag_2048::TITLE, &front_end[..]),
            ("omega definition", oag_omega::TITLE, &omega[..]),
        ] {
            let slots = grid(title, r"feisar2048\3", list, seed);
            assert_numbered_field(&slots, what);
            team_mates += slots[1..]
                .iter()
                .filter(|team| team.starts_with("Feisar2048"))
                .count();
        }
    }
    assert!(
        team_mates > 0,
        "the player's own team races a 2048-era grid"
    );
}

/// An authored campaign grid is flown as authored, repeats and all.
#[test]
fn an_authored_2048_grid_is_flown_as_authored() {
    let authored = [
        r"Feisar2048\1",
        r"Feisar2048\2",
        r"Feisar2048\2",
        r"Feisar2048\3",
        r"Feisar2048\3",
        r"Feisar2048\1",
        r"Feisar2048\3",
    ];
    for seed in 0..32 {
        let options = Options {
            seed: Some(seed),
            grid_teams: authored.iter().map(|id| Some((*id).to_string())).collect(),
            ..Options::default()
        };
        let slots = teams(
            oag_2048::TITLE,
            &options,
            r"Feisar2048\3",
            &ids(&two_rosters()),
            &mut Vec::new(),
        );
        assert_eq!(slots[1..], authored, "seed {seed}");
    }
}

/// An event that authors only its first slot (`SP.xml`'s `2050 - Event 3-4`
/// and `6-4`): no drawn slot takes that craft, and teams stay evenly spread
/// with the authored one counted.
#[test]
fn a_part_authored_2048_grid_draws_round_the_authored_craft() {
    let base_of = |id: &str| id.split('\\').next().unwrap_or(id).to_ascii_lowercase();
    for team in oag_2048::race::NATIVE_TEAMS {
        for craft in ["1", "2", "3"] {
            let authored = format!("{team}\\{craft}");
            if authored.eq_ignore_ascii_case(r"feisar2048\3") {
                continue;
            }
            for seed in 0..16 {
                let options = Options {
                    seed: Some(seed),
                    grid_teams: vec![Some(authored.clone())],
                    ..Options::default()
                };
                let slots = teams(
                    oag_2048::TITLE,
                    &options,
                    r"feisar2048\3",
                    &ids(&two_rosters()),
                    &mut Vec::new(),
                );
                assert_eq!(slots[1], authored);
                let mut unique: Vec<String> =
                    slots.iter().map(|id| id.to_ascii_lowercase()).collect();
                unique.sort();
                unique.dedup();
                assert_eq!(unique.len(), 8, "{authored} seed {seed}: {slots:?}");
                let counts: Vec<usize> = oag_2048::race::NATIVE_TEAMS
                    .iter()
                    .map(|team| {
                        slots
                            .iter()
                            .filter(|id| base_of(id) == team.to_ascii_lowercase())
                            .count()
                    })
                    .collect();
                let spread = counts.iter().max().unwrap() - counts.iter().min().unwrap();
                assert!(spread <= 1, "{authored} seed {seed}: {slots:?}");
            }
        }
    }
}

/// 2048's HD and Fury Campaigns: HD-derived rivals only, on the player's
/// variant.
#[test]
fn an_hd_pick_on_2048_meets_only_hd_craft_in_its_own_variant() {
    for seed in 0..32 {
        for (player, suffix) in [("Feisar", ""), ("Feisar_c1", "_c1")] {
            let slots = grid(oag_2048::TITLE, player, &two_rosters(), seed);
            for team in &slots[1..] {
                let (base, worn) = oag_2048::race::GUEST_TEAM_VARIANTS
                    .split(team)
                    .unwrap_or_else(|| panic!("{team} is not HD-derived: {slots:?}"));
                assert_eq!(worn, suffix, "{slots:?}");
                assert_ne!(base, "Feisar", "{slots:?}");
            }
        }
    }
}

/// Omega's HD-era pick, spelled in capitals: no 2048-era id, not its own team,
/// and every rival on the player's variant.
#[test]
fn an_hd_era_pick_on_omega_meets_no_2048_era_craft() {
    for seed in 0..32 {
        let slots = grid(oag_omega::TITLE, "FEISAR_C1", &two_rosters(), seed);
        for team in &slots[1..] {
            let (base, worn) = oag_omega::race::TEAM_VARIANTS
                .split_ignore_case(team)
                .unwrap_or_else(|| panic!("{team} is not HD-era: {slots:?}"));
            assert_eq!(worn, "_c1", "{slots:?}");
            assert_ne!(base, "Feisar", "{slots:?}");
        }
    }
}

fn drawn(
    title: &'static oag_title::Title,
    options: &Options,
    player: &str,
    available: &[&str],
) -> Vec<String> {
    teams(title, options, player, &ids(available), &mut Vec::new())
}

fn racebox(seed: u64, ai_prototypes: bool) -> Options {
    Options {
        mode: oag_race::Mode::SingleRace,
        seed: Some(seed),
        ai_prototypes,
        ..Options::default()
    }
}

fn prototypes(slots: &[String]) -> Vec<usize> {
    (0..slots.len())
        .filter(|&slot| slots[slot].ends_with(r"\4"))
        .collect()
}

/// About one race in three fields a prototype, never more than one, never the player's slot,
/// and the rest of the grid is the one the same seed deals with the row off.
#[test]
fn a_prototype_is_drawn_into_at_most_one_opponent_slot() {
    let player = r"Feisar2048\3";
    let title = oag_2048::TITLE;
    {
        let mut races = 0;
        for seed in 0..300 {
            let off = drawn(title, &racebox(seed, false), player, &two_rosters());
            let on = drawn(title, &racebox(seed, true), player, &two_rosters());
            assert!(prototypes(&off).is_empty(), "{off:?}");
            let slots = prototypes(&on);
            assert!(slots.len() <= 1 && !slots.contains(&0), "{on:?}");
            let changed = (0..on.len()).filter(|&slot| on[slot] != off[slot]);
            assert_eq!(changed.collect::<Vec<_>>(), slots, "{off:?} {on:?}");
            races += slots.len();
        }
        assert!((70..=130).contains(&races), "{races} of 300");
    }
}

/// Every team's prototype comes up but Piranha's, which this project's driver cannot get round.
#[test]
fn every_prototype_is_drawn_but_piranhas() {
    let mut teams = std::collections::BTreeSet::new();
    for seed in 0..600 {
        for player in [r"Feisar2048\3", r"Qirex2048\1"] {
            let grid = drawn(
                oag_2048::TITLE,
                &racebox(seed, true),
                player,
                &two_rosters(),
            );
            teams.extend(prototypes(&grid).into_iter().map(|slot| grid[slot].clone()));
        }
    }
    let expected = [
        r"AG_Systems2048\4",
        r"Auricom2048\4",
        r"Feisar2048\4",
        r"Qirex2048\4",
    ];
    assert_eq!(teams.into_iter().collect::<Vec<_>>(), expected);
}

/// No prototype for a pick from the HD-derived roster, a mode with no field, a slot an event
/// authors or one a person sits in.
#[test]
fn no_prototype_where_one_may_not_fly() {
    let title = oag_2048::TITLE;
    for seed in 0..100 {
        for (title, pick) in [
            (title, "Feisar"),
            (oag_omega::TITLE, "FEISAR_C1"),
            (oag_omega::TITLE, r"Feisar2048\3"),
        ] {
            let hd = drawn(title, &racebox(seed, true), pick, &two_rosters());
            assert!(prototypes(&hd).is_empty(), "{hd:?}");
        }

        let player = r"Feisar2048\3";
        let trial = Options {
            mode: oag_race::Mode::TimeTrial,
            ..racebox(seed, true)
        };
        let trial = drawn(title, &trial, player, &two_rosters());
        assert!(prototypes(&trial).is_empty(), "{trial:?}");

        let event = Options {
            grid_teams: vec![Some(r"Qirex2048\2".to_string()); 7],
            ..racebox(seed, true)
        };
        let event = drawn(title, &event, player, &two_rosters());
        assert!(prototypes(&event).is_empty(), "{event:?}");

        let seated = Options {
            seat_picks: vec![
                crate::SeatPick {
                    team: r"Qirex2048\1".to_string(),
                    hull_variant: None,
                    skin: None,
                    livery: None,
                };
                7
            ],
            ..racebox(seed, true)
        };
        let seated = drawn(title, &seated, player, &two_rosters());
        assert!(prototypes(&seated).is_empty(), "{seated:?}");
    }
}
