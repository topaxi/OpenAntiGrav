use super::*;

/// A survey row for `title`, with no real archive behind it - every field of
/// `oag_ui_screens::shell::launcher::Candidate` is `pub`, so this needs nothing a real
/// disc would have to provide.
fn candidate(title: &'static oag_title::Title) -> oag_ui_screens::shell::launcher::Candidate {
    oag_ui_screens::shell::launcher::Candidate {
        source: format!("fixture:{}", title.name),
        name: title.name.to_string(),
        platform: oag_disc::Platform::Unknown,
        serial: None,
        state: oag_ui_screens::shell::launcher::State::Playable(title),
    }
}

/// A real HD source, when present, always backs "Wipeout HD" - and is never
/// shadowed by 2048's guest roster even when 2048 is on the same machine.
#[test]
fn a_real_hd_source_wins_over_2048s_guest_roster() {
    let titles = [candidate(oag_hd::TITLE), candidate(oag_2048::TITLE)];
    let backing = resolve_craft_backing(&titles, oag_hd::TITLE.name)
        .expect("a real HD source is on the search path");
    assert_eq!(backing.title(), oag_hd::TITLE.name);
    assert_eq!(backing.source, format!("fixture:{}", oag_hd::TITLE.name));
}

/// With no real HD source, "Wipeout HD" falls back to 2048's own package -
/// the whole point of the guest roster.
#[test]
fn with_no_real_hd_source_wipeout_hd_falls_back_to_2048() {
    let titles = [candidate(oag_2048::TITLE)];
    let backing = resolve_craft_backing(&titles, oag_hd::TITLE.name)
        .expect("2048 carries HD's own roster too");
    assert_eq!(
        backing.title(),
        oag_2048::TITLE.name,
        "the real candidate backing the pick is 2048's, not a synthetic HD one"
    );
}

/// With neither on the search path, "Wipeout HD" resolves to nothing - the
/// fallback only ever reaches for 2048, never invents a source.
#[test]
fn with_neither_present_wipeout_hd_resolves_to_nothing() {
    let titles = [candidate(oag_pulse::TITLE)];
    assert!(resolve_craft_backing(&titles, oag_hd::TITLE.name).is_none());
}

/// A title that is not "Wipeout HD" never falls back - the guest-roster rule
/// is named-title-specific, not a general "try something else" fallback.
#[test]
fn a_different_title_never_falls_back_even_with_2048_present() {
    let titles = [candidate(oag_2048::TITLE)];
    assert!(
        resolve_craft_backing(&titles, oag_pure::TITLE.name).is_none(),
        "Wipeout Pure has no guest roster and no fallback to reach for"
    );
}

/// CRAFT TITLE's own list: every real title, and "Wipeout HD" is added only
/// when 2048 is present and HD is not.
#[test]
fn craft_title_choices_adds_wipeout_hd_only_when_2048_is_present_and_hd_is_not() {
    let real_hd = [candidate(oag_hd::TITLE), candidate(oag_2048::TITLE)];
    let names: Vec<String> = craft_title_choices(&real_hd)
        .iter()
        .map(|choice| choice.value.clone())
        .collect();
    assert_eq!(
        names
            .iter()
            .filter(|name| *name == oag_hd::TITLE.name)
            .count(),
        1,
        "a real HD source already offers the row; no second, synthetic one: {names:?}"
    );

    let only_2048 = [candidate(oag_2048::TITLE)];
    let names: Vec<String> = craft_title_choices(&only_2048)
        .iter()
        .map(|choice| choice.value.clone())
        .collect();
    assert!(
        names.iter().any(|name| name == oag_hd::TITLE.name),
        "2048 alone should still offer Wipeout HD as a synthetic choice: {names:?}"
    );

    let only_pulse = [candidate(oag_pulse::TITLE)];
    let names: Vec<String> = craft_title_choices(&only_pulse)
        .iter()
        .map(|choice| choice.value.clone())
        .collect();
    assert!(
        !names.iter().any(|name| name == oag_hd::TITLE.name),
        "no 2048 on this machine, so nothing to fall back to: {names:?}"
    );
}

/// Omega carries 2048's five teams as its own re-textured craft, so with no
/// 2048 disc "Wipeout 2048" is still a CRAFT TITLE, backed by Omega; a real
/// 2048 source always wins and the row is never offered twice.
#[test]
fn omegas_2048_era_craft_are_reachable_without_a_2048_disc_and_never_twice() {
    let only_omega = [candidate(oag_omega::TITLE)];
    let names: Vec<String> = craft_title_choices(&only_omega)
        .iter()
        .map(|choice| choice.value.clone())
        .collect();
    assert!(
        names.iter().any(|name| name == oag_2048::TITLE.name),
        "{names:?}"
    );
    let backing = resolve_craft_backing(&only_omega, oag_2048::TITLE.name)
        .expect("Omega carries the 2048-era craft");
    assert_eq!(backing.title(), oag_omega::TITLE.name);

    let both = [candidate(oag_omega::TITLE), candidate(oag_2048::TITLE)];
    let names: Vec<String> = craft_title_choices(&both)
        .iter()
        .map(|choice| choice.value.clone())
        .collect();
    assert_eq!(
        names
            .iter()
            .filter(|name| *name == oag_2048::TITLE.name)
            .count(),
        1,
        "{names:?}"
    );
    assert_eq!(
        resolve_craft_backing(&both, oag_2048::TITLE.name)
            .unwrap()
            .title(),
        oag_2048::TITLE.name
    );
}

fn craft_names(titles: &[oag_ui_screens::shell::launcher::Candidate]) -> Vec<String> {
    craft_title_choices(titles)
        .into_iter()
        .map(|choice| choice.value)
        .collect()
}

/// The three mount combinations of the maintainer's rule (2026-10-06): with
/// only Omega the plain "Wipeout 2048" entry, with only the Vita disc the
/// same entry unchanged, and with both a second entry naming Omega's.
#[test]
fn omegas_2048_entry_is_told_apart_only_when_the_vita_disc_is_mounted_too() {
    let omega_label = oag_omega::race::ERA_2048_ROSTER.alongside_label.unwrap();
    let only_omega = craft_names(&[candidate(oag_omega::TITLE)]);
    assert!(only_omega.iter().any(|n| n == oag_2048::TITLE.name));
    assert!(
        !only_omega.iter().any(|n| n == omega_label),
        "{only_omega:?}"
    );

    let only_vita = craft_names(&[candidate(oag_2048::TITLE)]);
    assert!(!only_vita.iter().any(|n| n == omega_label), "{only_vita:?}");

    let both = [candidate(oag_omega::TITLE), candidate(oag_2048::TITLE)];
    let names = craft_names(&both);
    let count = |wanted: &str| names.iter().filter(|n| *n == wanted).count();
    assert_eq!(count(oag_2048::TITLE.name), 1, "{names:?}");
    assert_eq!(count(omega_label), 1, "{names:?}");
}

/// Each of the two entries loads its own source and never the other's.
#[test]
fn with_both_mounted_each_2048_entry_backs_onto_its_own_source() {
    let omega_label = oag_omega::race::ERA_2048_ROSTER.alongside_label.unwrap();
    let both = [candidate(oag_omega::TITLE), candidate(oag_2048::TITLE)];
    assert_eq!(
        resolve_craft_backing(&both, oag_2048::TITLE.name)
            .unwrap()
            .title(),
        oag_2048::TITLE.name
    );
    assert_eq!(
        resolve_craft_backing(&both, omega_label).unwrap().title(),
        oag_omega::TITLE.name
    );
    let only_vita = [candidate(oag_2048::TITLE)];
    assert!(resolve_craft_backing(&only_vita, omega_label).is_none());
}

/// `settle` keeps a stored value the list still offers - a saved pick
/// survives a menu reopen, which is the whole reason the section is
/// persisted.
#[test]
fn settle_keeps_a_value_the_list_still_offers() {
    let offered = [
        menu::Choice::plain("Wipeout Pulse"),
        menu::Choice::plain("Wipeout Pure"),
    ];
    let mut stored = "Wipeout Pure".to_string();
    settle(&mut stored, &offered);
    assert_eq!(stored, "Wipeout Pure");
}

/// **The fresh-settings-file case.** a two-title race page's settings default every field
/// to empty, `Menu::supply` draws index 0 for it, and the setting has to
/// follow or START races nothing at all.
#[test]
fn settle_takes_the_first_offer_for_an_empty_setting() {
    let offered = [
        menu::Choice::plain("Wipeout Pulse"),
        menu::Choice::plain("Wipeout Pure"),
    ];
    let mut stored = String::new();
    settle(&mut stored, &offered);
    assert_eq!(
        stored, "Wipeout Pulse",
        "index 0 is what the row shows, so it is what the setting holds"
    );
}

/// A saved pick whose title has since left the search path falls to the
/// first one that has not - `Menu::supply`'s own rule for a row, applied to
/// the setting behind it.
#[test]
fn settle_replaces_a_value_the_list_no_longer_offers() {
    let offered = [menu::Choice::plain("Wipeout Pulse")];
    let mut stored = "Wipeout 2048".to_string();
    settle(&mut stored, &offered);
    assert_eq!(stored, "Wipeout Pulse");
}

/// An empty list is "this team has no second directory at all", not "pick
/// the first of none" - the row draws unusable and the setting holds
/// nothing, which is what `combine_variant` reads as "no variant applies".
#[test]
fn settle_clears_against_an_empty_list() {
    let mut stored = "_c1".to_string();
    settle(&mut stored, &[]);
    assert_eq!(stored, "");
}

/// A two-title race page's speed-class row, over the *real* title packages rather than a
/// shaped fixture - the composition the SPEED CLASS union row performs,
/// with the survey list supplied directly so no disc has to be present.
fn union_over(titles: &[&'static oag_title::Title]) -> Vec<&'static str> {
    let ladders = titles.iter().filter_map(|title| title.race.speed_classes);
    oag_title::SpeedClasses::union(ladders)
}

/// The offered row: the union, less the rungs this build cannot race.
fn offered_over(titles: &[&'static oag_title::Title]) -> Vec<&'static str> {
    union_over(titles)
        .into_iter()
        .filter(|name| oag_title::SpeedClasses::is_selectable(name))
        .collect()
}

/// **Arm one: a machine with no Pure image.** The union is Pulse's own four
/// rungs and there is no `VECTOR` anywhere in it - not filtered out, simply
/// never contributed, because the title that authors it is not here.
#[test]
fn without_pure_the_union_is_the_four_pulse_rungs() {
    let union = union_over(&[oag_pulse::TITLE]);

    assert_eq!(union, vec!["VENOM", "FLASH", "RAPIER", "PHANTOM"]);
    assert!(!union.contains(&oag_title::SpeedClasses::VECTOR));
}

/// **Arm two: the same machine with a Pure image on it.** The union grows by
/// exactly the rung Pure authors, at the front, where Pure's own file puts
/// it. This is the pair that proves the row is built from what is mounted
/// rather than from a fixed list with a filter bolted on.
#[test]
fn with_pure_the_union_gains_vector_at_the_front() {
    let without = union_over(&[oag_pulse::TITLE]);
    let with = union_over(&[oag_pulse::TITLE, oag_pure::TITLE]);

    assert_eq!(with.len(), without.len() + 1);
    assert_eq!(with[0], oag_title::SpeedClasses::VECTOR);
    assert_eq!(&with[1..], &without[..]);
}

/// The order the survey happens to list the titles in does not change the
/// row, so a machine that finds Pure first shows the same ladder as one that
/// finds Pulse first.
#[test]
fn the_union_does_not_depend_on_the_survey_order() {
    assert_eq!(
        union_over(&[oag_pulse::TITLE, oag_pure::TITLE]),
        union_over(&[oag_pure::TITLE, oag_pulse::TITLE])
    );
}

/// A title whose ladder is unread contributes nothing rather than lending the
/// union another title's measurement - Omega's `speed_classes: None`.
#[test]
fn an_unread_ladder_adds_nothing_to_the_union() {
    assert_eq!(
        union_over(&[oag_pulse::TITLE, oag_omega::TITLE]),
        union_over(&[oag_pulse::TITLE])
    );
    assert!(union_over(&[oag_omega::TITLE]).is_empty());
}

/// A two-title race page offers **every class any mounted title authors**: Pure's
/// `VECTOR` first, 2048's `SUPERPHANTOM` last, in whichever order the survey
/// lists them; the ordinary page of Pulse and 2048 stays at four, Pure's offers all five.
#[test]
fn the_union_offers_vector_below_and_super_phantom_above_with_both_titles_mounted() {
    let want = vec![
        "VECTOR",
        "VENOM",
        "FLASH",
        "RAPIER",
        "PHANTOM",
        "SUPERPHANTOM",
    ];
    assert_eq!(
        offered_over(&[oag_pulse::TITLE, oag_pure::TITLE, oag_2048::TITLE]),
        want
    );
    assert_eq!(
        offered_over(&[oag_2048::TITLE, oag_pure::TITLE, oag_pulse::TITLE]),
        want
    );
    assert_eq!(
        offered_over(&[oag_pulse::TITLE, oag_2048::TITLE]),
        ["VENOM", "FLASH", "RAPIER", "PHANTOM", "SUPERPHANTOM"]
    );
    for title in [oag_pulse::TITLE, oag_2048::TITLE] {
        assert_eq!(
            oag_ui_screens::records::speed_class_choices(title).len(),
            4,
            "{}: the ordinary page keeps its four",
            title.name
        );
    }
    assert_eq!(
        oag_ui_screens::records::speed_class_choices(oag_pure::TITLE).len(),
        5,
        "Pure's ordinary page offers VECTOR"
    );
}

/// **The third arm, and the one that bites**: a machine whose only playable
/// source is Omega unions to *nothing*, because that title's ladder is
/// unread.
///
/// An empty list must not be settled against. `settle` clears a stored value
/// that the offered list does not contain, and against an empty list it
/// clears unconditionally - see `settle_clears_against_an_empty_list` above -
/// so settling here would wipe the player's saved `race.class` to `""` on a
/// legitimate configuration. `Session::open_menus` guards the settle on the
/// union being non-empty for exactly this case; this pins the premise that
/// makes the guard necessary, since the two facts live in different files and
/// neither one alone looks dangerous.
#[test]
fn an_omega_only_machine_unions_to_nothing_which_must_not_be_settled_against() {
    let union = union_over(&[oag_omega::TITLE]);
    assert!(union.is_empty());

    // What the guard prevents, spelled out: settling a saved class against
    // this list would lose it.
    let mut saved = "phantom".to_string();
    let offered: Vec<menu::Choice> = union.iter().map(|n| menu::Choice::plain(*n)).collect();
    settle(&mut saved, &offered);
    assert_eq!(saved, "", "this is why open_menus does not settle on empty");
}

/// What the player actually sees on each arm, and the whole point of the
/// change that made `VECTOR` selectable: **four without Pure, five with it.**
///
/// This is "offer it only if Pure's data is available" in its entirety, and no
/// flag implements it. The union is built from the ladders of the titles this
/// machine can actually open; `VECTOR` is on exactly one measured ladder, so a
/// machine with no Pure image never sees the name at all.
///
/// The Pulse-only arm is the one worth reading twice. Pulse *does* author a
/// `<GlobalClass name="VECTOR">` in its engine-wide handling file - all four
/// measured discs do - and it still offers four here, because a title's ladder
/// is measured from its **per-team** `handlingstats.xml`, which is the file
/// that decides what a rung does. Pulse's author four `<Class>` blocks and no
/// `VECTOR`, so there is no fifth rung to offer and nothing borrows one.
#[test]
fn vector_is_offered_with_pure_present_and_not_without_it() {
    let without = offered_over(&[oag_pulse::TITLE]);
    let with = offered_over(&[oag_pulse::TITLE, oag_pure::TITLE]);

    assert_eq!(
        without,
        vec!["VENOM", "FLASH", "RAPIER", "PHANTOM"],
        "a Pulse-only machine must see no fifth rung"
    );
    assert_eq!(
        with,
        vec!["VECTOR", "VENOM", "FLASH", "RAPIER", "PHANTOM"],
        "with Pure mounted the union gains its rung, slowest first"
    );

    // Every name offered is one some mounted ladder authors - the row never
    // grows a rung out of a table's width.
    let mounted: Vec<&str> = oag_pulse::TITLE
        .race
        .speed_classes
        .into_iter()
        .chain(oag_pure::TITLE.race.speed_classes)
        .flat_map(|ladder| ladder.names().iter().copied())
        .collect();
    for name in &with {
        assert!(
            mounted.contains(name),
            "{name:?} is offered but no mounted title authors it"
        );
    }
}

/// The census tables stay four wide, and the rungs outside them have a name
/// but no slot.
///
/// A fifth entry in a four-wide table would be fabricated for every title that
/// authors four. A race carries the rung's *name* and resolves it against the
/// file that authored it; this fails the moment a four-wide table is given a
/// slot for a rung nobody measured it on.
#[test]
fn the_census_tables_stay_four_wide_and_the_outer_rungs_have_no_slot() {
    assert_eq!(oag_tables::handling::SpeedClass::ALL.len(), 4);
    for outside in ["VECTOR", "SUPERPHANTOM"] {
        assert!(oag_tables::handling::SpeedClass::census(outside).is_none());
        assert!(oag_tables::handling::SpeedClass::named(outside).is_some());
    }
    for name in oag_title::SpeedClasses::PULSE_LADDER {
        assert!(oag_tables::handling::SpeedClass::census(name).is_some());
    }
}

/// The union is drawn from *playable* survey rows only: a source that will
/// not open contributes no classes, the same way it contributes no circuits.
#[test]
fn an_unavailable_source_contributes_no_classes() {
    let rows = [
        candidate(oag_pulse::TITLE),
        oag_ui_screens::shell::launcher::Candidate {
            source: "fixture:broken".to_string(),
            name: "broken".to_string(),
            platform: oag_disc::Platform::Unknown,
            serial: None,
            state: oag_ui_screens::shell::launcher::State::Unavailable("unreadable".to_string()),
        },
    ];

    let ladders = rows
        .iter()
        .filter_map(|row| row.playable()?.race.speed_classes);

    assert_eq!(
        oag_title::SpeedClasses::union(ladders),
        union_over(&[oag_pulse::TITLE])
    );
}

/// Both 2048 entries, over the real sources: each opens its own and the craft
/// model it reads is that source's (the two differ in size for every craft).
#[test]
#[ignore = "needs the Vita 2048 and Omega extractions"]
fn each_2048_entry_reads_its_own_sources_craft() {
    let (Some(vita), Some(omega)) = (
        oag_testdata::exact("data/extracted/vita/PCSF00007"),
        oag_testdata::exact("data/extracted/ps4"),
    ) else {
        return;
    };
    let titles = crate::launcher::survey(&[omega, vita]);
    let names = craft_names(&titles);
    let omega_label = oag_omega::race::ERA_2048_ROSTER.alongside_label.unwrap();
    for wanted in [oag_2048::TITLE.name, omega_label] {
        assert!(names.iter().any(|n| n == wanted), "{wanted}: {names:?}");
    }
    let model = |entry: &str| {
        let backing = resolve_craft_backing(&titles, entry).expect("a source for the entry");
        let title = backing.playable().unwrap();
        let mut archives = oag_assets::Archives::open(&backing.source, title).expect("opens");
        let id = r"Feisar2048\3";
        let dir = title.race.ships_for(id).dir;
        archives
            .read_name(&format!(r"{dir}\{id}\ship.rcsmodel"))
            .expect("the craft model")
            .len()
    };
    assert_eq!(model(oag_2048::TITLE.name), 476_012, "the Vita disc's own");
    assert_eq!(
        model(omega_label),
        489_720,
        "Omega's own, not the Vita disc's"
    );
}

/// A two-title race page's TEAM row hides a team whose files do not author the chosen
/// class (chosen, not measured), over 2048's real roster: the five native
/// teams author `SUPERPHANTOM`, the twelve HD-derived ones do not; no team of
/// 2048 authors `VECTOR`.
#[test]
#[ignore = "needs the Vita 2048 extraction"]
fn super_phantom_hides_the_hd_teams_and_vector_hides_every_2048_team() {
    let Some(vita) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let catalogue = crate::title_lists::catalogue(&vita.display().to_string()).expect("opens");
    let race = &oag_2048::TITLE.race;
    let races = |class: &str| -> Vec<String> {
        catalogue
            .teams
            .iter()
            .filter(|team| race.team_races_class(&team.value, class) != Some(false))
            .map(|team| team.value.clone())
            .collect()
    };
    let guest = oag_2048::race::GUEST_ROSTER.variants.teams;
    let all = races("PHANTOM");
    assert_eq!(all.len(), catalogue.teams.len(), "every team races Phantom");
    let upper = races("SUPERPHANTOM");
    assert_eq!(upper.len(), 5, "{upper:?}");
    assert!(upper.iter().all(|team| !guest.contains(&team.as_str())));
    assert!(races("VECTOR").is_empty());
}

/// Pulse's teams author no `VECTOR`, so pairing it with a Pulse craft title
/// leaves the TEAM row empty rather than offering a team that fails to load;
/// Pure's own teams all author it.
#[test]
fn a_craft_title_whose_ladder_lacks_the_class_offers_no_team() {
    assert_eq!(
        oag_pulse::TITLE.race.team_races_class("any", "vector"),
        Some(false)
    );
    assert_eq!(
        oag_pure::TITLE.race.team_races_class("any", "vector"),
        Some(true)
    );
    assert_eq!(
        oag_omega::TITLE.race.team_races_class("any", "vector"),
        None,
        "an unread ladder hides nothing"
    );
}

/// A track file's track side loads from its host title's own disc, never from
/// 2048 standing in for HD; with no disc of the host it is refused, naming it.
#[test]
fn a_track_file_loads_its_track_side_from_its_hosts_own_disc() {
    let titles = [
        candidate(oag_hd::TITLE),
        candidate(oag_pulse::TITLE),
        candidate(oag_2048::TITLE),
    ];
    let found = crate::custom_tracks::host_disc(&titles, "wipeout-pulse").unwrap();
    assert_eq!(
        found.playable().map(|t| t.name),
        Some(oag_pulse::TITLE.name)
    );
    let found = crate::custom_tracks::host_disc(&titles, "wipeout-hd").unwrap();
    assert_eq!(found.playable().map(|t| t.name), Some(oag_hd::TITLE.name));
    let only_2048 = [candidate(oag_2048::TITLE)];
    let why = crate::custom_tracks::host_disc(&only_2048, "wipeout-hd").unwrap_err();
    assert!(why.contains("Wipeout HD"), "{why}");
    let why = crate::custom_tracks::host_disc(&titles, "wipeout-pure").unwrap_err();
    assert!(why.contains("Wipeout Pure"), "{why}");
}

/// Every mode RACE REMIX's MODE row offers for `craft`'s craft, on a circuit of Pulse's, Pure's
/// and HD's, launches: the row's own list, the launch's own options, the load that refuses. The
/// booted list is every mode there is, so the row's filter alone stands between a pick and a
/// refusal. `detonator` says whether the row offers it where the circuit's title races it (Pure's
/// does not) and the craft's disc holds its data.
fn every_offered_mode_launches(craft: &str, detonator: bool) {
    let sources = [
        oag_testdata::image("data/images/pulse-psp-eu.chd"),
        oag_testdata::image("data/images/pure-psp-eu.chd"),
        oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
        oag_testdata::exact("data/extracted/vita/PCSF00007"),
        oag_testdata::exact("data/extracted/ps4"),
    ];
    let Some(sources) = sources.into_iter().collect::<Option<Vec<_>>>() else {
        return;
    };
    let titles = crate::launcher::survey(&sources);
    let strings = strings::project_table(None);
    let booted = menu::mode_choices(&strings, &oag_race::Mode::ALL);
    let custom = crate::custom_tracks::Scan::default();
    let mut data = DiscData::default();
    let tracks = [oag_pulse::TITLE, oag_pure::TITLE, oag_hd::TITLE];
    for circuit in tracks {
        let track = circuit.name;
        let track_source = titles
            .iter()
            .find(|candidate| candidate.title() == track)
            .map(|candidate| candidate.source.clone())
            .expect("surveyed");
        let ask = |data: &mut DiscData| {
            let mut modes = ModeList {
                booted: &booted,
                data,
            };
            let args = title_lists::QueryArgs {
                mode: None,
                title: craft,
                companion: Some(track),
            };
            query_lists(
                &titles,
                &custom,
                &strings,
                &mut modes,
                menu::Query::ModesOf,
                args,
            )
            .expect("the craft title opens")
        };
        // The first ask starts the read of the craft's disc; the second reads the answer.
        ask(&mut data);
        data.wait();
        let offered = ask(&mut data);
        assert_eq!(
            offered.iter().any(|choice| choice.value == "detonator"),
            detonator && circuit.race.detonator.is_some(),
            "{craft} on {track}"
        );
        for choice in offered {
            let mut options = oag_raceplay::Options {
                source: track_source.clone(),
                no_effects: true,
                ..Default::default()
            };
            let inputs = crate::app::session::launch_keys::Inputs {
                track_title: track.to_string(),
                track: String::new(),
                craft_title: craft.to_string(),
                team: String::new(),
                variant: String::new(),
                mode: choice.value.clone(),
                class: "venom".to_string(),
                difficulty: "elite".to_string(),
            };
            assert!(
                crate::app::session::launch_keys::apply_two_source(
                    &titles,
                    &mut Default::default(),
                    &mut options,
                    &inputs,
                    None
                ),
                "{craft} on {track}, {}",
                choice.value
            );
            if let Err(why) = oag_raceplay::load(&options) {
                panic!("{craft} on {track}, {}: {why:#}", choice.value);
            }
        }
    }
}

#[test]
#[ignore = "needs disc images in data/"]
fn every_remix_mode_offered_for_pulse_craft_launches() {
    every_offered_mode_launches(oag_pulse::TITLE.name, false);
}

#[test]
#[ignore = "needs disc images in data/"]
fn every_remix_mode_offered_for_pure_craft_launches() {
    every_offered_mode_launches(oag_pure::TITLE.name, false);
}

#[test]
#[ignore = "needs disc images in data/"]
fn every_remix_mode_offered_for_hd_craft_launches() {
    every_offered_mode_launches(oag_hd::TITLE.name, true);
}

#[test]
#[ignore = "needs disc images in data/"]
fn every_remix_mode_offered_for_2048_craft_launches() {
    every_offered_mode_launches(oag_2048::TITLE.name, true);
}

#[test]
#[ignore = "needs disc images in data/"]
fn every_remix_mode_offered_for_omega_craft_launches() {
    every_offered_mode_launches(oag_omega::TITLE.name, true);
}

/// The MODE row never opens a disc on the thread that lists it: the first list starts one read
/// off it and keeps Detonator listed, dimmed, so a saved pick survives; every list after the read
/// answers from the memo.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_remix_mode_re_list_reads_each_craft_disc_once() {
    let Some(hd) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let titles = crate::launcher::survey(&[hd]);
    let strings = strings::project_table(None);
    let booted = menu::mode_choices(&strings, &oag_race::Mode::ALL);
    let mut data = DiscData::default();
    let args = title_lists::QueryArgs {
        mode: None,
        title: oag_hd::TITLE.name,
        companion: Some(oag_hd::TITLE.name),
    };
    let detonator = |data: &mut DiscData| {
        let list = two_title_modes(
            &titles,
            &mut ModeList {
                booted: &booted,
                data,
            },
            &strings,
            args,
        )
        .expect("HD is here");
        list.into_iter()
            .find(|choice| choice.value == "detonator")
            .expect("Detonator is listed")
    };
    assert!(detonator(&mut data).unavailable.is_some(), "still reading");
    data.wait();
    for _ in 0..3 {
        assert!(detonator(&mut data).unavailable.is_none());
    }
    assert_eq!(data.opens, 1);
}

/// TRACK, TEAM and VARIANT off a disc not yet read are empty, not the list the row held: the
/// first ask starts one read off the listing thread, and every list after it answers from the
/// memo.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_remix_list_re_list_is_empty_until_its_disc_is_read() {
    let Some(hd) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let titles = crate::launcher::survey(&[hd]);
    let strings = strings::project_table(None);
    let custom = crate::custom_tracks::Scan::default();
    for query in [
        menu::Query::TracksOf,
        menu::Query::TeamsOf,
        menu::Query::VariantsOf,
    ] {
        let mut data = DiscData::default();
        let ask = |data: &mut DiscData| {
            let args = title_lists::QueryArgs {
                mode: None,
                title: oag_hd::TITLE.name,
                companion: None,
            };
            let mut modes = ModeList { booted: &[], data };
            query_lists(&titles, &custom, &strings, &mut modes, query, args).expect("HD is here")
        };
        assert!(ask(&mut data).is_empty(), "{query:?} while reading");
        assert!(data.is_reading(), "{query:?}: read off this thread");
        data.wait();
        for _ in 0..3 {
            assert!(!ask(&mut data).is_empty(), "{query:?} once read");
        }
        assert_eq!(data.opens, 1, "{query:?}");
    }
}

/// RACE REMIX's TRACK list and MODE row under Detonator, on a 2048 track title: no circuit of
/// 2048's own, and no Detonator from a 2048 that holds no other.
#[test]
#[ignore = "needs the Vita 2048 extraction"]
fn a_remix_detonator_lists_no_2048_circuit() {
    let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted/vita/PCSF00007");
    if !package.join("base/PSP2/data.psarc").exists() {
        assert!(std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none());
        return;
    }
    let titles = crate::launcher::survey(&[package]);
    let strings = strings::project_table(None);
    let custom = crate::custom_tracks::Scan::default();
    let mut data = DiscData::default();
    let tracks = |mode, data: &mut DiscData| {
        let args = title_lists::QueryArgs {
            mode,
            title: oag_2048::TITLE.name,
            companion: None,
        };
        let mut modes = ModeList { booted: &[], data };
        query_lists(
            &titles,
            &custom,
            &strings,
            &mut modes,
            menu::Query::TracksOf,
            args,
        )
        .expect("2048 is here")
    };
    let _ = tracks(None, &mut data);
    data.wait();
    let every = tracks(Some(oag_race::Mode::SingleRace), &mut data);
    let detonator = tracks(Some(oag_race::Mode::Detonator), &mut data);
    assert!(every.iter().any(|choice| choice.value == "altima"));
    assert!(!detonator.iter().any(|choice| choice.value == "altima"));
    assert!(detonator.iter().any(|choice| choice.value == "Zone_1"));
    assert_eq!(every.len() - detonator.len(), 10);
}

/// RACE REMIX's MODE row with HD's craft on 2048's circuits: Detonator only where the 2048
/// install holds a circuit that is not its own.
#[test]
#[ignore = "needs the Vita 2048 extraction and the HD image"]
fn a_remix_on_2048_circuits_offers_detonator_only_with_a_pack() {
    let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted/vita/PCSF00007");
    let Some(hd) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    if !package.join("base/PSP2/data.psarc").exists() {
        assert!(std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none());
        return;
    }
    let bare = oag_testdata::scratch::dir("remix-2048-no-packs");
    for archive in [
        "base/PSP2/data.psarc",
        "patch-v104/PSP2/data1.psarc",
        "patch-v104/PSP2/data2.psarc",
    ] {
        let link = bare.join(archive);
        std::fs::create_dir_all(link.parent().expect("a folder")).expect("a scratch folder");
        let real = package.join(archive).canonicalize().expect("an archive");
        std::os::unix::fs::symlink(real, link).expect("a link");
    }
    let offers = |circuits: std::path::PathBuf| {
        let titles = crate::launcher::survey(&[hd.clone(), circuits]);
        let strings = strings::project_table(None);
        let booted = menu::mode_choices(&strings, &oag_race::Mode::ALL);
        let mut data = DiscData::default();
        let args = title_lists::QueryArgs {
            mode: None,
            title: oag_hd::TITLE.name,
            companion: Some(oag_2048::TITLE.name),
        };
        let mut list = Vec::new();
        for _ in 0..3 {
            let mut modes = ModeList {
                booted: &booted,
                data: &mut data,
            };
            list = two_title_modes(&titles, &mut modes, &strings, args).expect("HD is here");
            data.wait();
        }
        list.iter()
            .any(|choice| choice.value == "detonator" && choice.unavailable.is_none())
    };
    assert!(offers(package.clone()));
    assert!(!offers(bare.to_path_buf()));
}
