//! A 2048 with both packs, racing by the family's rules, against HD/Fury itself
//! (`docs/gameplay/cross-play.md`, "Racing by HD's rules"): both start every shared circuit
//! alike, and a race that takes the other's state each tick is where the other says.

use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay::{Options, Race, ViewSetup};
use oag_title::Title;

/// The two titles' sources, or `None` without the data.
fn sources() -> Option<[(&'static Title, String); 2]> {
    let hd = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let vita = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    Some([
        (oag_hd::TITLE, hd.display().to_string()),
        (oag_2048::TITLE, vita.display().to_string()),
    ])
}

/// An armed race of eight craft, two of them people's, on the circuit the family calls `shared`.
fn options(
    (title, source): &(&Title, String),
    shared: &str,
    mixed_room: bool,
    mode: oag_race::Mode,
) -> Options {
    let half = title.cross_play.expect("a cross-play title");
    Options {
        source: source.clone(),
        track: if mixed_room {
            Some(shared.to_string())
        } else {
            half.entry(shared)
        },
        team: Some("Qirex_c1".into()),
        class: "RAPIER".into(),
        mode,
        difficulty: oag_ai::Difficulty::Elite,
        seed: Some(0x5EED),
        people: 2,
        opponents: true,
        weapons_override: Some(true),
        server_source: true,
        network: true,
        mixed_room: mixed_room.then(|| half.family.to_string()),
        ..Options::default()
    }
}

fn start(source: &(&Title, String), shared: &str, mixed_room: bool) -> Box<Race> {
    start_mode(source, shared, mixed_room, oag_race::Mode::SingleRace)
}

fn start_mode(
    source: &(&Title, String),
    shared: &str,
    mixed_room: bool,
    mode: oag_race::Mode,
) -> Box<Race> {
    start_with(options(source, shared, mixed_room, mode))
}

fn start_with(options: Options) -> Box<Race> {
    let shared = options.track.clone().unwrap_or_default();
    let loaded = oag_raceplay::load_sim(&options).expect(&shared);
    let view = ViewSetup::headless_on(&options, &loaded.circuit);
    let race = Box::new(Race::start(loaded.setup, view, loaded.modules));
    assert_eq!(race.core.sim.world.ship_count, 8);
    race
}

fn both_start_alike(direction: &str) {
    let Some([hd, vita]) = sources() else { return };
    for (circuit, _) in oag_hd::TITLE.cross_play.expect("HD's half").circuits {
        let shared = format!("{circuit}/{direction}");
        let [ours, theirs] = [&hd, &vita].map(|source| start(source, &shared, true));
        assert_eq!(
            ours.core.sim.rules_hash(),
            theirs.core.sim.rules_hash(),
            "{shared}: other rules or another field"
        );
        for (a, b) in ours
            .core
            .sim
            .world
            .ships
            .iter()
            .zip(&theirs.core.sim.world.ships)
        {
            // The two splines' rounding: a hair on a craft 13 units long.
            let apart = a.physics.body.position - b.physics.body.position;
            assert!(apart.length() < 0.01, "{shared}: {apart:?}");
        }
    }
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn every_shared_circuit_starts_alike_forward() {
    both_start_alike("track.vex");
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn every_shared_circuit_starts_alike_reversed() {
    both_start_alike("track_reversed.vex");
}

/// An Eliminator starts alike on both copies, on the room's own target: a 2048's own Eliminator
/// has a fixed one and offers no step.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn an_eliminator_starts_alike() {
    let Some([hd, vita]) = sources() else { return };
    let shared = "vineta_k/track.vex";
    let mode = oag_race::Mode::Eliminator;
    let [ours, theirs] = [&hd, &vita].map(|source| {
        let mut options = options(source, shared, true, mode);
        options.eliminator_score_target = Some(400);
        start_with(options)
    });
    assert_eq!(ours.core.sim.eliminator_target(), 400);
    assert_eq!(theirs.core.sim.eliminator_target(), 400);
    assert_eq!(
        ours.core.sim.rules_hash(),
        theirs.core.sim.rules_hash(),
        "other rules"
    );
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_racing_by_its_own_rules_races_another_race() {
    let Some([hd, vita]) = sources() else { return };
    let shared = "vineta_k/track.vex";
    let race = start(&hd, shared, true).core.sim.rules_hash();
    assert_ne!(race, start(&vita, shared, false).core.sim.rules_hash());
}

/// Thirty seconds of an armed field on both copies, the 2048 one taking HD's state after every
/// tick: every craft is where HD has it bit for bit, and what HD's race has to say of itself is
/// what the other then says, pads aside (each says where its own stand).
fn one_adopts_the_other(from: usize, mode: oag_race::Mode, ticks: usize) {
    let Some(sources) = sources() else { return };
    let shared = "sebenco_climb/track.vex";
    let [mut server, mut client] =
        [from, 1 - from].map(|at| start_mode(&sources[at], shared, true, mode));
    let mut flown = [None, None];
    let (mut parted, mut shots, mut largest, mut total) = (0, 0, 0, 0);
    let (mut down, mut back) = (0u32, 0u32);
    let mut was_down = [false; 8];
    for tick in 0..ticks {
        let mut inputs = PlayerInputs::none();
        for (slot, driver) in flown.iter_mut().enumerate() {
            let wants = server.core.autopilot_wants(slot, driver);
            let mut buttons = oag_gameplay::input::Input::new();
            let fire = tick % 90 == 7 * slot;
            buttons.begin_frame(
                oag_gameplay::input::Button::Cross.bit()
                    | if fire {
                        oag_gameplay::input::Button::Square.bit()
                    } else {
                        0
                    },
            );
            inputs.set(
                slot,
                InputSnapshot {
                    buttons,
                    stick_x: wants.steer_x,
                    stick_y: -wants.steer_y,
                    airbrake_left: wants.airbrake_left,
                    airbrake_right: wants.airbrake_right,
                },
            );
        }
        server.tick_sim_only(&inputs);
        client.tick_sim_only(&inputs);
        let places = |race: &Race| {
            race.core
                .sim
                .world
                .ships
                .map(|ship| ship.physics.body.position.to_array().map(f32::to_bits))
        };
        // The velocity too: an Euler step moves the body by the velocity it had, so what differs in a
        // tick's forces is in the velocity a tick before it is in the place.
        let speeds = |race: &Race| {
            race.core.sim.world.ships.map(|ship| {
                ship.physics
                    .body
                    .linear_velocity
                    .to_array()
                    .map(f32::to_bits)
            })
        };
        parted +=
            u32::from(places(&server) != places(&client) || speeds(&server) != speeds(&client));
        let state = server.core.sim.server_state();
        client
            .core
            .sim
            .adopt_server_state(&state)
            .unwrap_or_else(|why| panic!("tick {tick}: {why}"));
        assert_eq!(places(&server), places(&client), "tick {tick}");
        for (a, b) in server
            .core
            .sim
            .world
            .ships
            .iter()
            .zip(&client.core.sim.world.ships)
        {
            assert_eq!(a.standing, b.standing, "tick {tick}");
            assert_eq!(a.pickup, b.pickup, "tick {tick}");
            assert_eq!(a.physics.shield.to_bits(), b.physics.shield.to_bits());
        }
        for (slot, ship) in client.core.sim.world.ships.iter().enumerate().take(8) {
            let gone = ship.physics.craft_state == oag_physics::CraftState::Eliminated;
            down += u32::from(gone && !was_down[slot]);
            back += u32::from(!gone && was_down[slot]);
            was_down[slot] = gone;
        }
        let live = |race: &Race| race.core.sim.world.projectiles.live();
        assert_eq!(live(&server), live(&client), "tick {tick}");
        shots += live(&server);
        largest = largest.max(state.len());
        total += state.len();
    }
    println!(
        "parted on {parted} of {ticks} ticks, {} bytes a tick on average, {largest} at most",
        total / ticks
    );
    assert!(
        parted > 500,
        "the copies parted on {parted} ticks: nothing was tested"
    );
    assert!(shots > 0, "no shot was fired");
    if mode == oag_race::Mode::Eliminator {
        let kills = |race: &Race| {
            let ships = &race.core.sim.world.ships[..8];
            (
                ships.iter().map(|ship| ship.standing.kills).sum::<u32>(),
                ships
                    .iter()
                    .map(|ship| ship.standing.whole_score())
                    .sum::<u32>(),
            )
        };
        println!(
            "{down} craft went down, {back} came back, {:?}",
            kills(&client)
        );
        assert!(down > 0 && back > 0, "nobody was destroyed and returned");
        assert_eq!(kills(&server), kills(&client));
    }
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_taking_hds_state_is_where_hd_says() {
    one_adopts_the_other(0, oag_race::Mode::SingleRace, 1_800);
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn an_hd_taking_2048s_state_is_where_2048_says() {
    one_adopts_the_other(1, oag_race::Mode::SingleRace, 1_800);
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_follows_hds_eliminator() {
    one_adopts_the_other(0, oag_race::Mode::Eliminator, 5_400);
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn an_hd_follows_2048s_eliminator() {
    one_adopts_the_other(1, oag_race::Mode::Eliminator, 5_400);
}

/// Each pad has its own partner: the refresh timers travel by place.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn every_weapon_pad_of_one_copy_is_nearest_to_one_pad_of_the_other() {
    let Some(sources) = sources() else { return };
    for (circuit, _) in oag_hd::TITLE.cross_play.expect("HD's half").circuits {
        for file in ["track.vex", "track_reversed.vex"] {
            let shared = format!("{circuit}/{file}");
            let [ours, theirs] =
                [&sources[0], &sources[1]].map(|source| start(source, &shared, true));
            let pads = |race: &Race| -> Vec<[f32; 3]> {
                race.core
                    .sim
                    .weapon_pads()
                    .iter()
                    .map(|pad| pad.centre())
                    .collect()
            };
            let (ours, theirs) = (pads(&ours), pads(&theirs));
            assert_eq!(ours.len(), theirs.len(), "{shared}");
            let gap = |a: [f32; 3], b: [f32; 3]| {
                (0..3)
                    .map(|axis| (a[axis] - b[axis]).powi(2))
                    .sum::<f32>()
                    .sqrt()
            };
            let mut taken = vec![false; theirs.len()];
            for pad in ours {
                let (at, far) = theirs
                    .iter()
                    .map(|other| gap(pad, *other))
                    .enumerate()
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .expect("a pad");
                assert!(
                    !std::mem::replace(&mut taken[at], true),
                    "{shared}: shared pad"
                );
                assert!(far < 3.0, "{shared}: {far}");
            }
        }
    }
}

/// The laws of a title's code that no table and no hash carries: a mixed room's 2048 has HD's,
/// and its own races have others.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_in_a_mixed_room_has_hds_laws_of_damage_and_absorbing() {
    let Some([hd, vita]) = sources() else { return };
    let laws = |source, mixed_room| {
        let setup = oag_raceplay::load_sim(&options(
            source,
            "vineta_k/track.vex",
            mixed_room,
            oag_race::Mode::SingleRace,
        ))
        .expect("the race loads")
        .setup;
        let craft = setup.craft_laws.expect("a title with laws of its own");
        (*craft, setup.cannon_absorb_by_magazine)
    };
    let (hds, by_magazine) = laws(&hd, true);
    assert_eq!(laws(&vita, true), (hds, by_magazine));
    let (own, own_by_magazine) = laws(&vita, false);
    assert_ne!(own.damage_off_recovery.value, hds.damage_off_recovery.value);
    assert_ne!(own_by_magazine, by_magazine);
}
