use super::*;
use oag_net::wire::board::Board;
use oag_net::wire::online::RoomSettings;
use oag_title::cross_play::Half;
use oag_ui_screens::join::Event;

fn strings() -> StringTable {
    StringTable::from_xml("<Strings/>")
}

fn room(id: u32, owner: &str, members: u8, joinable: bool) -> RoomInfo {
    RoomInfo {
        family: String::new(),
        circuit: String::new(),
        differing: Vec::new(),
        id,
        owner: owner.into(),
        settings: RoomSettings {
            legs: Vec::new(),
            title: "Wipeout Pulse".into(),
            track: "Data\\Environments\\02_Track\\track.vex".into(),
            class: "venom".into(),
            mode: "single_race".into(),
            max_players: 8,
            opponents: false,
            laps: 0,
            no_barrel_rolls: false,
            pilot_assist: true,
            weapons: true,
            zone_target: 0,
            eliminator_rules: String::new(),
            eliminator_score_target: 0,
            eliminator_kill_target: 0,
        },
        members,
        joinable,
        player_hosted: false,
        missing: Vec::new(),
    }
}

fn list(rooms: &[RoomInfo]) -> Join {
    let mut screen = Join::new(Labels::read_online_list(&strings()), 16).as_list();
    fill_list(&mut screen, rooms, &strings(), &|_| None, None);
    screen
}

#[test]
fn a_port_is_added_only_when_none_is_given() {
    assert_eq!(with_port("race.example.org"), "race.example.org:60000");
    assert_eq!(with_port(" 10.0.0.2:7000 "), "10.0.0.2:7000");
    assert_eq!(with_port("host:notaport"), "host:notaport:60000");
    assert_eq!(
        with_port("::1"),
        "[::1]:60000",
        "a bare IPv6 literal is bracketed"
    );
    assert_eq!(with_port("[::1]"), "[::1]:60000");
    assert_eq!(with_port("[2001:db8::7]:7000"), "[2001:db8::7]:7000");
    assert_eq!(
        with_port("[::1]:x"),
        "[::1]:x:60000",
        "a bad port is not taken for one"
    );
}

/// A room whose race mod this machine lacks is a row: dimmed, answering nothing, its line
/// naming the mod.
#[test]
fn a_room_lacking_a_mod_is_dimmed_and_names_it() {
    let mut lacking = room(2, "bob", 1, false);
    lacking.player_hosted = true;
    lacking.missing = vec![oag_replay::RaceMod {
        id: "oag.rebalance".into(),
        name: "Rebalance".into(),
        version: "1.0.0".into(),
        ..oag_replay::RaceMod::default()
    }];
    let mut screen = list(&[room(1, "ada", 1, true), lacking]);
    assert_eq!(
        screen.note(1),
        Some("YOU LACK THE MOD: REBALANCE (OAG.REBALANCE)")
    );
    assert_eq!(screen.confirm(), Some(Event::Leave(0)), "the first joins");
    screen.step(1);
    assert_eq!(screen.confirm(), None, "the dimmed one answers nothing");
}

/// Another version of one mod and a second one lacking: both named, in that order.
#[test]
fn a_room_names_the_other_version_before_the_lacking_mod() {
    let entry = |id: &str, version: &str| oag_replay::RaceMod {
        id: id.into(),
        name: id.trim_start_matches("oag.").into(),
        version: version.into(),
        ..oag_replay::RaceMod::default()
    };
    let mut other = room(2, "bob", 1, false);
    other.player_hosted = true;
    other.differing = vec![entry("oag.rebalance", "1.1.0")];
    other.missing = vec![entry("oag.slipstream", "1.0.0")];
    let screen = list(&[other]);
    assert_eq!(
        screen.note(0),
        Some(
            "YOU HAVE ANOTHER VERSION OF: REBALANCE (OAG.REBALANCE) 1.1.0 \
             YOU LACK THE MOD: SLIPSTREAM (OAG.SLIPSTREAM)"
        )
    );
}

#[test]
fn every_room_is_a_row_and_a_closed_one_cannot_be_chosen() {
    let mut screen = list(&[room(1, "ada", 1, true), room(2, "bob", 8, false)]);
    assert_eq!(screen.count(), 2);
    // It opens on the first row; confirming a joinable room asks to join row 0.
    assert_eq!(screen.confirm(), Some(Event::Leave(0)));
    // The closed room answers nothing.
    screen.step(1);
    assert_eq!(
        screen.confirm(),
        None,
        "a room that cannot be joined is dimmed"
    );
}

#[test]
fn a_rooms_circuit_is_named_by_the_title_when_it_can_be() {
    let ada = room(1, "ada", 1, true);
    let named = |entry: &str| entry.contains("02_Track").then(|| "Metropia".to_string());
    assert_eq!(
        room_line(&ada, &strings(), &named),
        "METROPIA / VENOM / SINGLE RACE"
    );
    assert_eq!(
        room_line(&ada, &strings(), &|_| None),
        "02_TRACK / VENOM / SINGLE RACE",
        "the folder stands in when the title names nothing"
    );
    let mut closed = room(2, "bob", 8, false);
    closed.settings.track.clear();
    assert!(room_line(&closed, &strings(), &named).starts_with("NOT JOINABLE"));
    let german = StringTable::from_xml(
        r#"<Strings><Entry ID="MSC_EVENT_SR" String="Einzelrennen"/></Strings>"#,
    );
    assert_eq!(
        room_line(&ada, &german, &named),
        "METROPIA / VENOM / EINZELRENNEN",
        "the mode is named by the disc's own table"
    );
}

#[test]
fn the_room_says_who_is_ready_and_where_the_room_is() {
    let members = vec![
        Member {
            name: "ada".into(),
            team: "Feisar".into(),
            ready: true,
            owner: true,
        },
        Member {
            name: "bob".into(),
            team: String::new(),
            ready: false,
            owner: false,
        },
    ];
    let snapshot = |phase, note: &str| Snapshot {
        flies: Vec::new(),
        leg: 0,
        family: String::new(),
        circuit: String::new(),
        id: 1,
        settings: room(1, "ada", 2, true).settings,
        members: members.clone(),
        phase,
        note: note.into(),
        board: Board::default(),
        rematch: false,
        player_hosted: false,
    };
    assert_eq!(
        member_line(&members[0], false, &strings()),
        "ADA (HOST)  READY"
    );
    assert_eq!(member_line(&members[1], false, &strings()), "BOB  PICKING");
    assert_eq!(
        member_line(&members[1], true, &strings()),
        "BOB  RESULTS",
        "after a race: still on its end screens"
    );
    assert_eq!(
        room_hint(&snapshot(Phase::Open, ""), viewer(true), &strings()),
        "START THE RACE WHEN EVERYONE IS READY"
    );
    assert_eq!(
        room_hint(&snapshot(Phase::Open, ""), viewer(false), &strings()),
        "THE HOST STARTS THE RACE"
    );
    assert_eq!(
        room_hint(
            &snapshot(Phase::Queued { position: 2 }, ""),
            viewer(false),
            &strings()
        ),
        "ANOTHER GAME IS RACING: YOU ARE NUMBER 2 IN LINE"
    );
    assert_eq!(
        room_hint(
            &snapshot(Phase::Countdown { millis: 1200 }, ""),
            viewer(true),
            &strings()
        ),
        "THE RACE STARTS IN 2"
    );
    assert_eq!(
        room_hint(&snapshot(Phase::Open, "bob left"), viewer(true), &strings()),
        "BOB LEFT - START THE RACE WHEN EVERYONE IS READY",
        "the room's own note leads"
    );
    let german = oag_ui::strings::project_table(Some("German"));
    assert_eq!(
        room_hint(&snapshot(Phase::Open, "bob left"), viewer(true), &german),
        "BOB IST GEGANGEN - RENNEN STARTEN, WENN ALLE BEREIT SIND",
        "the lobby's note is said in the player's language too"
    );
}

#[test]
fn the_room_screen_seats_everyone_in_the_room_and_leaves_the_rest_waiting() {
    let members: Vec<Member> = ["ada", "bob", "cyd"]
        .iter()
        .enumerate()
        .map(|(n, name)| Member {
            name: (*name).into(),
            team: String::new(),
            ready: true,
            owner: n == 0,
        })
        .collect();
    let snapshot = Snapshot {
        flies: Vec::new(),
        leg: 0,
        family: String::new(),
        circuit: String::new(),
        id: 1,
        settings: room(1, "ada", 3, true).settings,
        members,
        phase: Phase::Open,
        note: String::new(),
        board: Board::default(),
        rematch: false,
        player_hosted: false,
    };
    let mut screen = Join::new(Labels::read_online_room(&strings()), 8);
    fill_room(&mut screen, &snapshot, viewer(false), &strings(), &|_| None);
    assert_eq!(screen.count(), 3);
    assert_eq!(screen.labels().hint, "THE HOST STARTS THE RACE");
    fill_room(&mut screen, &snapshot, viewer(true), &strings(), &|_| None);
    assert_eq!(
        screen.labels().hint,
        "START THE RACE WHEN EVERYONE IS READY"
    );
}

#[test]
fn a_room_pick_without_a_ship_select_falls_back_to_the_titles_own_team_not_to_nothing() {
    let roster: Vec<oag_ui::menu::Choice> = ["qirex2048\\3", "feisar2048\\3", "auricom2048\\3"]
        .iter()
        .map(|id| oag_ui::menu::Choice::labelled(*id, *id))
        .collect();
    // The settings' stored team is not in 2048's roster, so the page left none picked.
    assert_eq!(room_team(None, "Feisar2048\\3", &roster), "feisar2048\\3");
    assert_eq!(
        room_team(None, "nobody", &roster),
        "qirex2048\\3",
        "the first, as a last resort"
    );
    assert_eq!(
        room_team(Some("auricom2048\\3"), "feisar2048\\3", &roster),
        "auricom2048\\3"
    );
    assert_eq!(room_team(None, "x", &[]), "");
}

fn snapshot_of(people: usize, max_players: u8, phase: Phase) -> Snapshot {
    let mut settings = room(1, "ada", 1, true).settings;
    settings.max_players = max_players;
    Snapshot {
        flies: Vec::new(),
        leg: 0,
        family: String::new(),
        circuit: String::new(),
        id: 1,
        settings,
        members: (0..people)
            .map(|n| Member {
                name: format!("p{n}"),
                team: String::new(),
                ready: true,
                owner: n == 0,
            })
            .collect(),
        phase,
        note: String::new(),
        board: Board::default(),
        rematch: false,
        player_hosted: false,
    }
}

#[test]
fn the_owner_gets_the_settings_rows_and_the_room_has_as_many_seats_as_its_size() {
    use oag_ui_screens::join::Row;
    let mut screen = Join::new(Labels::read_online_room(&strings()), 8);
    fill_room(
        &mut screen,
        &snapshot_of(2, 2, Phase::Open),
        viewer(true),
        &strings(),
        &|_| None,
    );
    assert!(screen.rows().contains(&Row::Settings) && screen.rows().contains(&Row::MaxPlayers));
    assert!(
        !screen.rows().contains(&Row::Empty),
        "two seats, two people: the room is full"
    );
    fill_room(
        &mut screen,
        &snapshot_of(2, 5, Phase::Open),
        viewer(true),
        &strings(),
        &|_| None,
    );
    assert!(
        screen.rows().contains(&Row::Empty),
        "a size of five leaves seats"
    );
    // A guest, or an owner once the room is queued or racing, has neither row.
    fill_room(
        &mut screen,
        &snapshot_of(2, 5, Phase::Open),
        viewer(false),
        &strings(),
        &|_| None,
    );
    assert!(!screen.rows().contains(&Row::Settings));
    fill_room(
        &mut screen,
        &snapshot_of(2, 5, Phase::Racing),
        viewer(true),
        &strings(),
        &|_| None,
    );
    assert!(!screen.rows().contains(&Row::MaxPlayers));
}

#[test]
fn a_seat_says_what_the_owner_chose_while_the_cursor_is_on_it() {
    let mut screen = Join::new(Labels::read_online_room(&strings()), 8);
    fill_room(
        &mut screen,
        &snapshot_of(2, 8, Phase::Open),
        viewer(false),
        &strings(),
        &|_| Some("VINETA K".into()),
    );
    screen.step(1);
    let hovered = oag_ui_screens::join::draw_list(
        &screen,
        &oag_ui::menu::Skin::new(
            oag_pulse::FRONT_END.menu.unwrap(),
            oag_display::space::Space::PSP,
            22.0,
        ),
        &Default::default(),
        None,
        false,
    )
    .flatten();
    let text: Vec<String> = hovered
        .iter()
        .filter_map(|d| match d {
            oag_ui::frontend::Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        text.iter().any(|t| t == "VINETA K / VENOM / SINGLE RACE"),
        "{text:?}"
    );
}

#[test]
fn max_players_steps_by_one_and_wraps_between_the_fewest_and_the_most() {
    assert_eq!(
        step_max_players(8, 1, 2, 8),
        2,
        "past the most is the fewest"
    );
    assert_eq!(step_max_players(2, -1, 2, 8), 8);
    assert_eq!(step_max_players(5, 1, 3, 8), 6);
    assert_eq!(
        step_max_players(3, -1, 3, 8),
        8,
        "never below the people seated"
    );
    assert_eq!(
        step_max_players(2, 1, 2, 2),
        2,
        "a full two-seat room has one size"
    );
}

#[test]
fn a_long_note_is_never_dropped_for_the_start_instruction() {
    // What a race child that came up and then died leaves as the room's note (its exit and
    // the last line it said), longer than the line has room for with the hint after it.
    let note = "the race process exited with status 3: error: the circuit would not load";
    let mut snapshot = snapshot_of(2, 8, Phase::Open);
    snapshot.note = note.into();
    assert_eq!(
        room_hint(&snapshot, viewer(true), &strings()),
        note.to_uppercase()
    );
    // A short note still shares the line with the instruction.
    snapshot.note = "bob joined".into();
    assert_eq!(
        room_hint(&snapshot, viewer(true), &strings()),
        "BOB JOINED - START THE RACE WHEN EVERYONE IS READY"
    );
}

#[test]
fn the_settings_rows_follow_the_mode_and_the_owner() {
    use oag_ui_screens::join::{Row, Setting};
    let has = |screen: &Join, setting| screen.rows().contains(&Row::Setting(setting));
    let mut screen = Join::new(Labels::read_online_room(&strings()), 8);
    let mut room = snapshot_of(2, 8, Phase::Open);
    room.settings.mode = "single_race".into();
    fill_room(&mut screen, &room, viewer(true), &strings(), &|_| None);
    assert!(has(&screen, Setting::Laps));
    assert!(has(&screen, Setting::BarrelRolls) && has(&screen, Setting::PilotAssist));
    assert!(has(&screen, Setting::Weapons));
    assert!(
        !has(&screen, Setting::ZoneTarget),
        "only Zone has a zone target"
    );
    fill_room(&mut screen, &room, viewer(false), &strings(), &|_| None);
    assert!(!has(&screen, Setting::Laps), "a guest has none");
    assert!(!has(&screen, Setting::BarrelRolls));
    for mode in ["eliminator", "time_trial", "speed_lap"] {
        room.settings.mode = mode.into();
        fill_room(&mut screen, &room, viewer(true), &strings(), &|_| None);
        assert!(!has(&screen, Setting::Weapons), "{mode} has its own rule");
    }
    room.settings.mode = "zone".into();
    fill_room(&mut screen, &room, viewer(true), &strings(), &|_| None);
    assert!(!has(&screen, Setting::Weapons), "Zone has none");
    assert!(!has(&screen, Setting::Laps), "Zone does not end on laps");
    assert!(has(&screen, Setting::ZoneTarget));
}

/// Each row's click changes the room's own settings, and the zone target walks Omega's slider
/// (15 to 55 in fives) with none before it.
#[test]
fn stepping_a_setting_edits_the_rooms_settings() {
    use oag_ui_screens::join::Setting;
    let mut s = room(1, "ada", 1, true).settings;
    step_setting(&mut s, Setting::BarrelRolls, 1);
    assert!(s.no_barrel_rolls);
    step_setting(&mut s, Setting::PilotAssist, 1);
    assert!(!s.pilot_assist);
    let weapons = s.weapons;
    step_setting(&mut s, Setting::Weapons, 1);
    assert_eq!(s.weapons, !weapons);
    step_setting(&mut s, Setting::Laps, -1);
    assert_eq!(s.laps, MAX_LAPS, "wraps from the mode's own to the most");
    let walk: Vec<u8> = std::iter::successors(Some(0u8), |&z| {
        Some(step_zone_target(z, 1)).filter(|&n| n != 0)
    })
    .collect();
    assert_eq!(walk, [0, 15, 20, 25, 30, 35, 40, 45, 50, 55]);
    assert_eq!(step_zone_target(0, -1), 55);
    assert_eq!(step_zone_target(55, 1), 0);
}

#[test]
fn the_room_line_says_the_laps_only_when_the_owner_set_some() {
    let mut r = room(1, "ada", 1, true);
    assert!(!room_line(&r, &strings(), &|_| None).contains("LAPS"));
    r.settings.laps = 5;
    assert!(room_line(&r, &strings(), &|_| None).ends_with("SINGLE RACE / 5 LAPS"));
}

#[test]
fn the_room_line_says_fury_and_the_target_the_owner_picked() {
    let mut r = room(1, "ada", 1, true);
    r.settings.mode = "eliminator".into();
    assert!(room_line(&r, &strings(), &|_| None).ends_with("/ ELIMINATOR"));
    r.settings.eliminator_kill_target = 15;
    assert!(room_line(&r, &strings(), &|_| None).ends_with("/ ELIMINATOR / KILLS 15"));
    r.settings.eliminator_kill_target = 0;
    r.settings.eliminator_rules = "fury".into();
    assert!(room_line(&r, &strings(), &|_| None).ends_with("/ ELIMINATOR / FURY"));
    r.settings.eliminator_score_target = 400;
    assert!(room_line(&r, &strings(), &|_| None).ends_with("/ ELIMINATOR / FURY / TARGET 400"));
    // HD and Omega: their own score Eliminator, no rule set to name.
    r.settings.eliminator_rules.clear();
    assert!(room_line(&r, &strings(), &|_| None).ends_with("/ ELIMINATOR / TARGET 400"));
}

#[test]
fn a_seat_says_where_its_person_came_in_the_last_race() {
    use oag_net::wire::board::BoardRow;
    let member = |name: &str, owner| Member {
        name: name.into(),
        team: String::new(),
        ready: true,
        owner,
    };
    let board = Board {
        rows: vec![
            BoardRow {
                leg_points: 0,
                total_points: 0,
                place: 1,
                slot: 1,
                name: "Bob".into(),
                laps: 3,
                finish_ticks: Some(60 * 83 + 30),
                best_lap_ticks: None,
                eliminations: 0,
            },
            BoardRow {
                leg_points: 0,
                total_points: 0,
                place: 5,
                slot: 0,
                name: "ada".into(),
                laps: 2,
                finish_ticks: None,
                best_lap_ticks: None,
                eliminations: 0,
            },
        ],
    };
    assert_eq!(
        seat_line(&member("bob", false), &board, &strings()),
        "BOB  READY  #1 1.23.50"
    );
    assert_eq!(
        seat_line(&member("ada", true), &board, &strings()),
        "ADA (HOST)  READY  #5"
    );
    // The time is the first thing to go when the line would run into the seat's label.
    let mut host = member("ada", true);
    host.name = "ada".into();
    let mut raced = board.clone();
    raced.rows[1].finish_ticks = Some(60 * 83);
    assert_eq!(
        seat_line(&host, &raced, &strings()),
        "ADA (HOST)  READY  #5",
        "29 glyphs with the time, 21 without"
    );
    assert_eq!(
        seat_line(&member("cyd", false), &board, &strings()),
        "CYD  READY",
        "somebody who did not race has no place"
    );
}

#[test]
fn only_the_owner_is_told_a_confirm_removes_somebody() {
    let mut snapshot = snapshot_of(3, 8, Phase::Open);
    snapshot.members[0].name = "ada".into();
    let mut screen = Join::new(Labels::read_online_room(&strings()), 8);
    fill_room(&mut screen, &snapshot, viewer(true), &strings(), &|_| None);
    assert!(screen.note(1).is_some_and(|n| n.contains("REMOVE")));
    assert!(screen.note(2).is_some_and(|n| n.contains("REMOVE")));
    let by_touch = Viewer {
        by_touch: true,
        ..viewer(true)
    };
    fill_room(&mut screen, &snapshot, by_touch, &strings(), &|_| None);
    assert_eq!(screen.note(1), Some("TAP AGAIN TO REMOVE"));
    assert_eq!(screen.note(0), None);
    fill_room(&mut screen, &snapshot, viewer(false), &strings(), &|_| None);
    assert!((0..3).all(|seat| screen.note(seat).is_none()));
}

#[test]
fn a_guest_is_told_the_host_asked_for_a_rematch_in_the_discs_words_where_it_has_them() {
    let mut snapshot = snapshot_of(2, 8, Phase::Open);
    snapshot.rematch = true;
    assert_eq!(
        room_hint(&snapshot, viewer(false), &strings()),
        "THE HOST WANTS TO RACE AGAIN",
        "ours where the table has none"
    );
    let disc = StringTable::from_xml(
        r#"<Strings><Entry ID="ER_HOST_RACE_AGAIN" String="The host has decided to race again."></Entry></Strings>"#,
    );
    assert_eq!(
        room_hint(&snapshot, viewer(false), &disc),
        "THE HOST HAS DECIDED TO RACE AGAIN."
    );
    snapshot.rematch = false;
    assert_eq!(
        room_hint(&snapshot, viewer(false), &strings()),
        "THE HOST STARTS THE RACE"
    );
}

#[test]
fn a_player_hosted_room_carries_the_mark_and_says_what_it_means() {
    let mut hosted = room(2, "bob", 1, true);
    hosted.player_hosted = true;
    let screen = list(&[room(1, "ada", 1, true), hosted.clone()]);
    assert_eq!(room_label(&hosted, &strings()), "BOB - PLAYER-HOSTED");
    assert_eq!(room_label(&room(1, "ada", 1, true), &strings()), "ADA");
    assert_eq!(
        screen.footnote(),
        Some("PLAYER-HOSTED: RUN BY A PLAYER, NOT THE SERVER - UNOFFICIAL")
    );
    assert_eq!(
        list(&[room(1, "ada", 1, true)]).footnote(),
        None,
        "no mark, no legend"
    );
    assert_eq!(screen.note(1), Some("02_TRACK / VENOM / SINGLE RACE"));
    assert_eq!(screen.note(0), Some("02_TRACK / VENOM / SINGLE RACE"));
    // A hosted room that cannot be joined says that first.
    hosted.joinable = false;
    assert!(room_line(&hosted, &strings(), &|_| None).starts_with("NOT JOINABLE"));
}

#[test]
fn a_guest_in_a_player_hosted_room_reads_the_status_as_in_any_other() {
    let mut room = snapshot_of(2, 4, Phase::Open);
    room.player_hosted = true;
    assert_eq!(
        room_hint(&room, viewer(false), &strings()),
        "THE HOST STARTS THE RACE"
    );
}

/// What a lobby says of a server room's mods reads in the game's own words, the server's
/// version named, and stands over the lobby's English.
#[test]
fn a_servers_answer_about_mods_is_said_from_the_string_table() {
    let entry = |id: &str, version: &str| oag_replay::RaceMod {
        id: id.into(),
        name: "Test".into(),
        version: version.into(),
        ..oag_replay::RaceMod::default()
    };
    let strings = oag_ui::language::StringTable::from_xml(
        r#"<E><Entry ID="OAG_ONLINE_SERVER_LACKS_MODS" String="L:"></Entry></E>"#,
    );
    let said = oag_net::online::client::RoomMods {
        absent: vec![entry("a", "1.0.0")],
        differing: vec![entry("b", "2.0.0")],
        left_out: vec![entry("c", "3.0.0")],
    };
    let line = crate::lan_list::server_mods_line(&said, &strings);
    assert_eq!(
        line,
        "THE SERVER HAS ANOTHER VERSION OF: TEST (B) 2.0.0 L: TEST (A) 1.0.0 \
         OFF FOR THIS GAME, SERVERS DON'T RUN MOD CODE: TEST (C) 3.0.0"
    );
    let code = oag_net::wire::online::Refusal::Content;
    assert_eq!(
        crate::lan_list::refusal_line(code, "english".into(), Some(line.clone()), None),
        line
    );
}

fn viewer(owner: bool) -> Viewer {
    Viewer {
        owner,
        ..Viewer::default()
    }
}

#[test]
fn a_room_on_a_circuit_this_install_lacks_is_dimmed_and_says_so() {
    let held = Held::new([r"Data\Environments\01_Track\track.vex"], Vec::new());
    let mut screen = Join::new(Labels::read_online_list(&strings()), 16).as_list();
    let rooms = [room(1, "ada", 1, true)];
    fill_list(&mut screen, &rooms, &strings(), &|_| None, Some(&held));
    assert_eq!(screen.confirm(), Some(Event::Join), "past it, on CREATE");
    screen.step(-1);
    assert_eq!(screen.confirm(), None, "not joinable");
    let said = format!("{screen:?}");
    assert!(said.contains("YOU DON'T HAVE THIS CIRCUIT"), "{said}");
}

#[test]
fn a_room_says_the_circuit_is_missing_over_its_note_and_phase() {
    let mut there = snapshot_of(1, 8, Phase::Open);
    let held = Held::new([], Vec::new());
    there.settings.track = r"Data\Environments\02_Track\track.vex".into();
    let viewer = Viewer {
        lacks: held.lacks(&there, ""),
        ..Viewer::default()
    };
    assert_eq!(
        room_hint(&there, viewer, &strings()),
        "YOU DON'T HAVE THIS CIRCUIT"
    );
}

/// A room of another title of the family: judged by the family's circuit and craft, and named
/// as this install names it.
#[test]
fn another_titles_room_is_judged_by_the_familys_circuit_and_craft() {
    let shared = "vineta_k/track.vex";
    let vita = by_slug("wipeout-2048");
    let half = Half::of(vita, ["dlc1.psarc", "dlc2.psarc"]).expect("both packs");
    let own = half.play().entry(shared).expect("shared");
    let held = Held::new([own.as_str()], Vec::new())
        .of_title(vita)
        .in_family(Some(half));
    let hd = by_slug("wipeout-hd").name;
    let room = ("hd-fury", shared);
    let theirs = r"Data\Environments\Vineta_K\track.vex";
    assert_eq!(held.lacks_room(hd, room, theirs, ["Assegai"]), None);
    assert_eq!(held.own_track(hd, room, theirs), own);
    assert_eq!(
        held.lacks_room(hd, room, theirs, [half.race().team, "Auricom_nope"]),
        Some(Lack::Ship)
    );
    assert_eq!(
        held.lacks_room(hd, ("hd-fury", "nowhere/track.vex"), theirs, [""]),
        Some(Lack::Circuit)
    );
    let packless = Held::new([], Vec::new()).of_title(vita);
    assert_eq!(
        packless.lacks_room(hd, room, theirs, [""]),
        Some(Lack::Packs)
    );
    // Its own title's room keeps the entry and the plain checks.
    assert_eq!(held.own_track(vita.name, room, theirs), theirs);
    assert_eq!(
        held.lacks_room(vita.name, room, theirs, [""]),
        Some(Lack::Circuit)
    );
}

fn by_slug(slug: &str) -> &'static oag_title::Title {
    oag_source::title::by_slug(slug).expect(slug)
}

#[test]
fn a_tournaments_later_circuits_follow_the_first_round_the_list() {
    let tracks: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    assert_eq!(super::tournament_legs(&tracks, "c", "3"), ["a", "b"]);
    assert_eq!(super::tournament_legs(&tracks, "a", "8").len(), 7);
    for (first, races) in [("a", "1"), ("a", ""), ("nowhere", "4")] {
        assert!(super::tournament_legs(&tracks, first, races).is_empty());
    }
}

#[test]
fn tournament_and_its_races_row_are_for_a_network_page_of_a_title_that_runs_one() {
    use crate::rules_row::{offers_tournament, tournament_races};
    let hd = oag_hd::TITLE;
    assert!(offers_tournament(hd, true) && !offers_tournament(hd, false));
    assert!(!offers_tournament(oag_pulse::TITLE, true));
    assert!(!offers_tournament(oag_2048::TITLE, true));
    let values: Vec<String> = tournament_races(hd, true, true)
        .into_iter()
        .map(|choice| choice.value)
        .collect();
    assert_eq!(values, ["2", "3", "4", "5", "6", "7", "8"]);
    assert!(tournament_races(hd, false, true).is_empty());
    assert!(tournament_races(hd, true, false).is_empty());
}

#[test]
fn a_stored_tournament_races_as_single_race_and_opens_on_four_races() {
    let mut race = oag_raceplay::settings::Race::default();
    assert_eq!(race.tournament_races, "4");
    race.mode = "tournament".into();
    assert!(race.picks_tournament());
    assert_eq!(race.page_mode(), Some(oag_race::Mode::SingleRace));
    assert_eq!(
        crate::pending_race::PendingRace::stored_mode(&race, |_| true),
        oag_race::Mode::SingleRace
    );
}

#[test]
fn between_a_tournaments_races_the_room_offers_no_start_or_settings_and_names_the_next() {
    let strings = strings();
    let mut room = snapshot_of(2, 4, Phase::Open);
    room.settings.mode = "tournament".into();
    room.settings.track = "first".into();
    room.settings.legs = vec!["second".into()];
    room.note = "race 2 of 2 is next".into();
    let viewer = Viewer {
        owner: true,
        lacks: None,
        back_from_race: false,
        by_touch: false,
    };
    let fill = |room: &Snapshot| {
        let mut screen = Join::new(Labels::read_online_room(&strings), 8);
        super::fill_room(&mut screen, room, viewer, &strings, &|t| {
            Some(t.to_string())
        });
        screen
    };
    assert!(fill(&room).can_start());
    room.leg = 2;
    let screen = fill(&room);
    assert!(!screen.can_start());
    assert!(
        screen
            .rows()
            .iter()
            .all(|row| !matches!(row, oag_ui_screens::join::Row::Setting(_)))
    );
    assert_eq!(super::shown_settings(&room).track, "second");
    assert_eq!(
        super::room_hint(&room, viewer, &strings),
        "RACE 2 OF 2 IS NEXT"
    );
    for phase in [Phase::Racing, Phase::Countdown { millis: 1000 }] {
        room.phase = phase;
        assert!(!fill(&room).can_start());
    }
}

#[test]
fn the_owners_cursor_opens_on_start_and_a_guest_has_no_start() {
    use oag_ui_screens::join::{Event, Row};
    let mut screen = Join::new(Labels::read_online_room(&strings()), 8);
    let open = snapshot_of(2, 8, Phase::Open);
    fill_room(&mut screen, &open, viewer(true), &strings(), &|_| None);
    assert_eq!(screen.confirm(), Some(Event::Start));
    fill_room(&mut screen, &open, viewer(false), &strings(), &|_| None);
    assert!(!screen.rows().contains(&Row::Start) && !screen.can_start());
    let racing = snapshot_of(2, 8, Phase::Racing);
    fill_room(&mut screen, &racing, viewer(true), &strings(), &|_| None);
    assert!(
        screen.rows().contains(&Row::Start) && !screen.can_start(),
        "a running race is not started again"
    );
}

#[test]
fn what_the_room_races_stands_under_the_rows_beside_where_it_is() {
    let mut screen = Join::new(Labels::read_online_room(&strings()), 8);
    let open = snapshot_of(2, 8, Phase::Open);
    fill_room(&mut screen, &open, viewer(false), &strings(), &|_| None);
    assert!(screen.footnote().is_some_and(|line| line.contains(" / ")));
    assert_eq!(screen.labels().hint, "THE HOST STARTS THE RACE");
}

#[test]
fn an_empty_list_says_so() {
    let mut screen = Join::new(Labels::read_online_list(&strings()), 16).as_list();
    fill_list(&mut screen, &[], &strings(), &|_| None, None);
    assert_eq!(screen.labels().hint, "NO GAMES YET: CREATE ONE");
    fill_list(
        &mut screen,
        &[room(1, "ada", 1, true)],
        &strings(),
        &|_| None,
        None,
    );
    assert_eq!(screen.labels().hint, "CHOOSE A GAME TO JOIN, OR MAKE ONE");
}

/// Before the lobby sends the room (a host's port check takes seconds) there is no START to
/// press and drop; the owner gets it with their own seat.
#[test]
fn start_is_offered_only_once_the_owners_seat_has_arrived() {
    use oag_ui_screens::join::Row;
    let mut screen = room_form(&strings());
    assert!(!screen.rows().contains(&Row::Start));
    assert!(!screen.can_start());

    let viewer = Viewer {
        owner: true,
        lacks: None,
        back_from_race: false,
        by_touch: false,
    };
    fill_room(
        &mut screen,
        &snapshot_of(1, 8, Phase::Open),
        viewer,
        &strings(),
        &|_| None,
    );
    assert!(screen.rows().contains(&Row::Start));
    assert!(screen.can_start());
}

/// A whole team of an add-on pack this install does not hold is one it cannot fly, as a variant
/// it lacks is: the room holds its ready, and the line says why.
#[test]
fn a_team_this_install_has_never_heard_of_is_one_it_lacks() {
    let pulse = oag_pulse::TITLE;
    let craft = flyable(["Feisar", "AG_Systems"], &[pulse.race], &[]);
    let held = Held::new([], Vec::new()).flying(craft);
    let mut there = snapshot_of(2, 8, Phase::Open);
    there.settings.track.clear();
    there.members[1].team = "Harimau".into();
    assert_eq!(held.lacks(&there, "feisar"), Some(Lack::Ship));
    assert_eq!(
        pick_to_send(true, held.lacks(&there, "Feisar"), Phase::Open),
        Some(false)
    );
    there.members[1].team = "ag_systems".into();
    assert_eq!(held.lacks(&there, "Feisar"), None);
    assert_eq!(
        held.lacks(&there, ""),
        None,
        "the host's choice is nobody's to lack"
    );
}

/// The list holds every craft a pick can name: a team, its variants by either title's table, and
/// a 2048 craft slot's three siblings, less the variants the install does not ship.
#[test]
fn every_craft_a_pick_can_name_is_in_the_list() {
    let hd = oag_hd::TITLE;
    let craft = flyable(["Feisar"], &[hd.race], &["feisar_n1".into()]);
    assert_eq!(craft, ["Feisar", "Feisar_c1"]);
    let vita = oag_2048::TITLE;
    let craft = flyable([r"Feisar2048\3"], &[vita.race], &[]);
    assert!(craft.iter().any(|id| id == r"Feisar2048\1"), "{craft:?}");
}

/// An online room's line names its class as its circuit does: 2048's own circuit in D to A+,
/// the DLC's HD circuit in VENOM to PHANTOM.
#[test]
fn a_room_line_names_the_class_by_its_circuit() {
    let line = |title: &str, track: &str| {
        let mut r = room(1, "ada", 1, true);
        r.settings.title = title.into();
        r.settings.track = track.into();
        room_line(&r, &strings(), &|_| Some("circuit".to_string()))
    };
    let own = line(
        "Wipeout 2048",
        r"Data\art\published\environments\altima\track.vex",
    );
    assert!(own.contains(" / D CLASS / "), "{own}");
    let hd = line(
        "Wipeout 2048",
        r"Data\art\published\DLC1\environments\anulpha\track.vex",
    );
    assert!(hd.contains(" / VENOM / "), "{hd}");
    // No circuit picked: the room races the title's own default, 2048's.
    let default = line("Wipeout 2048", "");
    assert!(default.contains(" / D CLASS / "), "{default}");
}
