use super::board::Board;
use super::*;
use oag_gameplay::input::Button;

fn held(buttons: u32, x: f32) -> Held {
    Held {
        buttons,
        stick_x: x,
        stick_y: -0.0,
        airbrake_left: 0.25,
        airbrake_right: 1.0,
    }
}

fn params() -> RaceParams {
    RaceParams {
        series: None,
        family: String::new(),
        liveries: vec!["livery2".into(), String::new(), "livery4".into()],
        mods: Vec::new(),
        title: "Wipeout Pulse".into(),
        track: "01_Track".into(),
        team: "Feisar".into(),
        teams: vec!["Feisar".into(), String::new(), "Qirex".into()],
        class: "Venom".into(),
        mode: "single_race".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        seed: 0xDEAD_BEEF_0123_4567,
        people: 2,
        opponents: true,
        weapons: false,
        laps: 3,
        no_barrel_rolls: true,
        assists: vec![0, 2],
        zone_target: 30,
        eliminator_rules: String::new(),
        eliminator_score_target: 0,
        eliminator_kill_target: 0,
    }
}

#[test]
fn every_control_message_round_trips() {
    let messages = [
        Control::Hello {
            flies: Vec::new(),
            chooses: false,
            family: String::new(),
            title: String::new(),
            livery: "livery3".into(),
            protocol: PROTOCOL,
            name: "client".into(),
            team: "Qirex".into(),
            token: "abc123".into(),
        },
        Control::Welcome {
            seat: 1,
            params: params(),
            fingerprint: 0x0123_4567_89AB_CDEF,
            circuit: 8,
            rules: 9,
        },
        Control::Reject {
            reason: "full".into(),
        },
        Control::LacksContent {
            family: "hd-fury".into(),
        },
        Control::Ready {
            fingerprint: 7,
            follows: true,
        },
        Control::Start { lead_ticks: 6 },
        Control::Resend { from: 4000 },
        Control::Ticks(Confirmed {
            first: 12,
            ticks: vec![
                TickRecord {
                    hash: 1,
                    inputs: vec![held(1, 0.5), held(2, -1.0)],
                    retired: 0,
                },
                TickRecord {
                    hash: u64::MAX,
                    inputs: vec![held(3, 0.0), held(0, 1.0e-7)],
                    retired: 0b10,
                },
            ],
        }),
        Control::End {
            reason: "finished".into(),
            board: Board::default(),
        },
        Control::End {
            reason: "every person has finished".into(),
            board: sample_board(),
        },
        Control::Checkpoint {
            ticks: 120,
            chain: [3; 32],
            signature: [4; 64],
        },
    ];
    for message in messages {
        assert_eq!(Control::decode(&message.encode()), Ok(message.clone()));
    }
}

#[test]
fn a_fury_race_message_reaches_the_clients_options_with_its_target() {
    use oag_title::eliminator::RuleSet;
    let heard = |mode: &str| {
        let sent = Control::Welcome {
            seat: 1,
            params: RaceParams {
                mode: mode.into(),
                eliminator_rules: "fury".into(),
                eliminator_score_target: 400,
                ..params()
            },
            fingerprint: 7,
            circuit: 8,
            rules: 9,
        };
        let Ok(Control::Welcome { params, .. }) = Control::decode(&sent.encode()) else {
            panic!("not a welcome");
        };
        assert_eq!(
            Control::Welcome {
                seat: 1,
                params: params.clone(),
                fingerprint: 7,
                circuit: 8,
                rules: 9,
            },
            sent
        );
        crate::race::options(&params, "x").expect("options")
    };
    let options = heard("eliminator");
    assert_eq!(options.eliminator_rules, RuleSet::Fury);
    assert_eq!(options.eliminator_score_target, Some(400));
    // Only an Eliminator reads them.
    let options = heard("single_race");
    assert_eq!(options.eliminator_rules, RuleSet::Native);
    assert_eq!(options.eliminator_score_target, None);
    // What a lobby or LAN host says of its own options is what the other end reads back.
    let picked = oag_raceplay::Options {
        mode: oag_race::Mode::Eliminator,
        eliminator_rules: RuleSet::Fury,
        eliminator_score_target: Some(520),
        eliminator_kill_target: Some(15),
        ..oag_raceplay::Options::default()
    };
    let fury = crate::race::EliminatorPicks {
        rules: "fury".into(),
        score_target: 520,
        kill_target: 0,
    };
    assert_eq!(crate::race::eliminator_picks(&picked), fury);
    let kills = oag_raceplay::Options {
        eliminator_rules: RuleSet::Native,
        ..picked.clone()
    };
    // HD's and Omega's own score target travels with no rule set named.
    let want = crate::race::EliminatorPicks {
        score_target: 520,
        kill_target: 15,
        ..Default::default()
    };
    assert_eq!(crate::race::eliminator_picks(&kills), want);
    for mode in [oag_race::Mode::SingleRace, oag_race::Mode::Zone] {
        let other = oag_raceplay::Options {
            mode,
            ..picked.clone()
        };
        assert_eq!(
            crate::race::eliminator_picks(&other),
            crate::race::EliminatorPicks::default()
        );
    }
    // The KILLS pick reaches the options of a kill-count Eliminator, and no other race.
    let sent = |mode: &str, rules: &str| {
        let message = Control::Welcome {
            seat: 0,
            params: RaceParams {
                mode: mode.into(),
                eliminator_rules: rules.into(),
                eliminator_kill_target: 15,
                ..params()
            },
            fingerprint: 1,
            circuit: 8,
            rules: 9,
        };
        let Ok(Control::Welcome { params, .. }) = Control::decode(&message.encode()) else {
            panic!("not a welcome");
        };
        crate::race::options(&params, "x")
            .expect("options")
            .eliminator_kill_target
    };
    assert_eq!(sent("eliminator", ""), Some(15));
    assert_eq!(sent("eliminator", "fury"), None);
    assert_eq!(sent("single_race", ""), None);
    // A rule set this build does not know is refused by name, like an unknown mode.
    let unknown = RaceParams {
        eliminator_rules: "pro".into(),
        ..params()
    };
    let error = crate::race::options(&unknown, "x").expect_err("unknown rules");
    assert!(error.to_string().contains("\"pro\""), "{error}");
}

#[test]
fn every_datagram_round_trips_with_the_exact_bits() {
    let inputs = Datagram::Inputs {
        seat: 3,
        first: 99,
        inputs: vec![held(5, f32::MIN_POSITIVE), held(6, -0.3333333)],
        signature: None,
    };
    let decoded = Datagram::decode(&inputs.encode()).expect("parses");
    assert_eq!(decoded, inputs);
    let signed = Datagram::Inputs {
        seat: 3,
        first: 99,
        inputs: vec![held(5, 0.5)],
        signature: Some([0xA5; 64]),
    };
    assert_eq!(signed.encode().len(), 1 + 1 + 4 + 1 + Held::BYTES + 64);
    assert_eq!(Datagram::decode(&signed.encode()), Ok(signed));
    let Datagram::Inputs { inputs: back, .. } = decoded else {
        unreachable!()
    };
    // -0.0 == 0.0 under PartialEq; the bits must survive too.
    assert_eq!(back[0].stick_y.to_bits(), (-0.0f32).to_bits());
    let confirmed = Datagram::Confirmed {
        lead: -3,
        confirmed: Confirmed {
            first: 0,
            ticks: vec![TickRecord {
                hash: 42,
                inputs: vec![held(1, 0.1)],
                retired: 1,
            }],
        },
    };
    assert_eq!(Datagram::decode(&confirmed.encode()), Ok(confirmed));
}

#[test]
fn a_bad_message_is_refused_by_name() {
    let hello = Control::Hello {
        flies: Vec::new(),
        chooses: false,
        family: String::new(),
        title: String::new(),
        livery: String::new(),
        protocol: PROTOCOL,
        name: "x".into(),
        team: String::new(),
        token: String::new(),
    }
    .encode();
    assert_eq!(
        Control::decode(&hello[..hello.len() - 1]),
        Err(Malformed("truncated"))
    );
    let mut wrong = hello.clone();
    wrong[1] = b'X';
    assert_eq!(
        Control::decode(&wrong),
        Err(Malformed("hello without the OAGN magic"))
    );
    let mut long = hello;
    long.push(0);
    assert_eq!(Control::decode(&long), Err(Malformed("trailing bytes")));
    assert_eq!(
        Datagram::decode(&[0x7f]),
        Err(Malformed("unknown datagram"))
    );
}

/// The server and the client derive edges from the held stream the same way, and
/// it is the way a device's own snapshot has them.
#[test]
fn edges_are_derived_from_the_held_stream() {
    let cross = Button::Cross.bit();
    let mut edges = Input::new();
    let first = held(cross, 0.0).snapshot(&mut edges);
    assert!(first.buttons.is_pressed(Button::Cross));
    let second = held(cross, 0.0).snapshot(&mut edges);
    assert!(second.buttons.is_held(Button::Cross));
    assert!(!second.buttons.is_pressed(Button::Cross));
    let mut device = Input::new();
    device.begin_frame(cross);
    let snapshot = InputSnapshot {
        buttons: device,
        stick_x: 2.0,
        ..InputSnapshot::default()
    };
    // `of` clamps, so the wire never carries a value the sim would not apply.
    assert_eq!(Held::of(&snapshot).stick_x, 1.0);
    // The held mask crosses as the device has it (the synthetic Any bit included),
    // and the far end's derivation from it holds the same buttons.
    let wire = Held::of(&snapshot);
    assert_eq!(wire.buttons, device.held_mask());
    let mut far = Input::new();
    assert_eq!(
        wire.snapshot(&mut far).buttons.held_mask(),
        device.held_mask()
    );
}

#[test]
fn a_full_pack_of_confirmed_ticks_fits_a_datagram() {
    // 1,413 bytes is what both QUIC stacks offered on localhost in the spike.
    let per_tick = Confirmed::record_bytes(8);
    assert!(per_tick * 7 + 16 <= 1_413, "{per_tick}");
}

fn sample_board() -> Board {
    use super::board::BoardRow;
    Board {
        rows: vec![
            BoardRow {
                leg_points: 0,
                total_points: 0,
                place: 1,
                slot: 1,
                name: "Bob".into(),
                laps: 3,
                finish_ticks: Some(9_001),
                best_lap_ticks: Some(2_900),
                eliminations: 2,
            },
            BoardRow {
                leg_points: 0,
                total_points: 0,
                place: 2,
                slot: 0,
                name: "Ada".into(),
                laps: 2,
                finish_ticks: None,
                best_lap_ticks: None,
                eliminations: 0,
            },
            BoardRow {
                leg_points: 0,
                total_points: 0,
                place: 3,
                slot: 2,
                name: String::new(),
                laps: 0,
                finish_ticks: None,
                best_lap_ticks: Some(1),
                eliminations: 0,
            },
        ],
    }
}

#[test]
fn a_board_round_trips_on_the_wire_and_as_a_hex_line() {
    let board = sample_board();
    assert_eq!(Board::from_line(&board.to_line()), Ok(board.clone()));
    assert!(Board::from_line("zz").is_err());
    assert!(Board::from_line("0").is_err());
    assert_eq!(
        Board::from_line(&Board::default().to_line()),
        Ok(Board::default())
    );
    assert!(board.same_race_as(&board));
}

/// A skin is a stranger's text: one that is no short plain name is read as the default paint,
/// never a refusal, and no more are kept than there are seats.
#[test]
fn a_skin_that_is_no_folder_name_is_read_as_none() {
    let hello = |livery: &str| Control::Hello {
        flies: Vec::new(),
        chooses: false,
        family: String::new(),
        title: String::new(),
        protocol: PROTOCOL,
        name: "client".into(),
        team: "Feisar".into(),
        livery: livery.into(),
        token: String::new(),
    };
    for bad in [
        "..",
        "livery2/../..",
        r"a\b",
        "a b",
        "\u{e9}",
        &"x".repeat(33),
        &"x".repeat(60_000),
    ] {
        assert_eq!(Control::decode(&hello(bad).encode()), Ok(hello("")));
    }
    assert_eq!(
        Control::decode(&hello("livery4").encode()),
        Ok(hello("livery4"))
    );

    let sent = RaceParams {
        liveries: vec!["../x".into(); oag_gameplay::MAX_PLAYERS + 40],
        ..params()
    };
    let welcome = Control::Welcome {
        seat: 0,
        params: sent,
        fingerprint: 1,
        circuit: 8,
        rules: 9,
    };
    let Ok(Control::Welcome { params: read, .. }) = Control::decode(&welcome.encode()) else {
        panic!("an over-long list is read, not refused");
    };
    assert_eq!(
        read.liveries,
        vec![String::new(); oag_gameplay::MAX_PLAYERS]
    );
}

/// Seeded noise and damaged copies of real messages into every decoder a stranger's bytes
/// reach. A decoder may refuse; it may not panic.
#[test]
fn noise_and_damaged_messages_are_refused_without_a_panic() {
    use super::online::{Message, PathMessage, RaceJob};
    let params = params();
    let real = [
        Control::Welcome {
            seat: 1,
            params: params.clone(),
            fingerprint: 7,
            circuit: 8,
            rules: 9,
        }
        .encode(),
        Control::Ticks(Confirmed {
            first: 3,
            ticks: vec![TickRecord {
                hash: 1,
                inputs: vec![held(1, 0.5); 8],
                retired: 0,
            }],
        })
        .encode(),
        Datagram::Inputs {
            seat: 0,
            first: 9,
            inputs: vec![held(2, -1.0); 6],
            signature: Some([1; 64]),
        }
        .encode(),
        Message::hello("ann", &[], "token", [2; 32], [3; 64]).encode(),
        Message::Report {
            room: 1,
            part: 0,
            parts: 2,
            bytes: vec![5; 90],
        }
        .encode(),
        PathMessage::Open { ticket: "t".into() }.encode(),
        RaceJob {
            params,
            seats: vec![("ann".into(), "token".into())],
            keys: vec![[4; 32]],
        }
        .encode(),
    ];
    let every = |bytes: &[u8]| {
        let _ = Control::decode(bytes);
        let _ = Datagram::decode(bytes);
        let _ = Message::decode(bytes);
        let _ = PathMessage::decode(bytes);
        let _ = RaceJob::decode(bytes);
        let _ = crate::fair::Proof::decode(bytes, 8, u32::MAX);
        let line = String::from_utf8_lossy(bytes);
        let _ = RaceJob::from_line(&line);
        let _ = Board::from_line(&line);
    };
    let mut rng = oag_core::rng::Rng::new(0x0a6_5eed);
    let mut next = move |below: usize| rng.below(u32::try_from(below).unwrap_or(u32::MAX)) as usize;
    for round in 0..3_000 {
        let noise: Vec<u8> = (0..next(300)).map(|_| next(256) as u8).collect();
        every(&noise);
        let mut damaged = real[round % real.len()].clone();
        for _ in 0..=next(4) {
            let at = next(damaged.len());
            match next(4) {
                0 => damaged.truncate(at),
                1 => damaged.insert(at, next(256) as u8),
                2 if at + 2 <= damaged.len() => damaged[at..at + 2].fill(0xFF),
                _ if at < damaged.len() => damaged[at] ^= 1 << next(8),
                _ => {}
            }
        }
        every(&damaged);
    }
}

/// A hello of release 0.5 ends before the fields added since; it is still read far enough to be
/// refused as another version.
#[test]
fn another_versions_hello_is_read_as_its_number() {
    let mut old = vec![1];
    old.extend_from_slice(&MAGIC);
    old.extend_from_slice(&1u16.to_le_bytes());
    for text in ["ann", "Feisar", "", "Wipeout Pulse", "", ""] {
        put_string(&mut old, text);
    }
    assert!(matches!(
        Control::decode(&old),
        Ok(Control::Hello { protocol: 1, .. })
    ));
}
