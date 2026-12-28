//! Pulse's FURY Eliminator over the wire: a server and two clients in one process on a real
//! circuit, flown by the player's own driver, the clients having resolved the rule set from the
//! decoded race message. The score law, the target and the L1 half turn are what they resolve
//! (`docs/gameplay/race-modes.md`, "Pulse's FURY rule set").
//!
//! **`#[ignore]`d and never run in CI**: it needs a disc image (ADR-0006).

use oag_gameplay::input::{Button, Input};
use oag_net::client::Client;
use oag_net::host::Host;
use oag_net::link::{Clock, Conditions, Link, Loopback, Shim};
use oag_net::wire::{Control, RaceParams};

use crate::loopback::{Pace, Pilot, drive_observed};

const IMAGE: &str = "pulse-psp-eu.chd";

/// Past the countdown, where the first seat presses the flip.
const FLIP_AT: u64 = 900;

fn params(rules: &str, target: u16) -> RaceParams {
    RaceParams {
        track: "Data\\Environments\\01_Track\\track.vex".into(),
        class: "VENOM".into(),
        mode: "eliminator".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        seed: 0x5EED,
        people: 2,
        opponents: true,
        weapons: true,
        eliminator_rules: rules.into(),
        eliminator_score_target: target,
        ..RaceParams::default()
    }
}

struct Raced {
    /// Every slot's score and kill count on the server.
    standings: Vec<(u32, u32)>,
    target: u32,
    /// Whether the server's first seat was ever turning.
    flipped: bool,
    /// Whether any craft on the server was ever holding a weapon.
    armed: bool,
}

/// Races `params` for `ticks` and asserts that both clients end on the server's own state,
/// confirmed tick for confirmed tick.
fn race(params: &RaceParams, source: &str, ticks: u32) -> Raced {
    let mut params = params.clone();
    let (race, title) = oag_net::race::load(&params, source).expect("loads");
    params.title = title.to_string();
    let mut host = Host::new(race, params.clone());
    let clock = Clock::default();
    let conditions = Conditions {
        one_way: web_time::Duration::from_millis(50),
        ..Conditions::default()
    };
    // What a client loads is the welcome as it comes off the wire, never the host's own value.
    let welcome = Control::Welcome {
        seat: 0,
        params: params.clone(),
        fingerprint: 0,
        circuit: 0,
        rules: 0,
    };
    let Ok(Control::Welcome { params: heard, .. }) = Control::decode(&welcome.encode()) else {
        panic!("not a welcome");
    };
    let races: Vec<_> = (0..params.people)
        .map(|_| oag_net::race::load(&heard, source).expect("loads").0)
        .collect();
    let mut clients: Vec<_> = races
        .into_iter()
        .zip(0..params.people)
        .map(|(race, n)| {
            let (server_end, client_end) = Loopback::pair();
            host.join(Box::new(server_end));
            let link: Box<dyn Link> =
                Box::new(Shim::with_clock(client_end, conditions, clock.clone()));
            let mut client = Client::connect(link, &format!("bot {n}"));
            client.set_weapon_trigger(true);
            let pilot: Pilot = Box::new(move |client, race| {
                let mut snapshot = client.bot_input(race);
                if n == 0 && race.core.sim.world.tick == FLIP_AT {
                    let held = snapshot.buttons.masks()[0] | Button::Flip.bit();
                    snapshot.buttons = Input::new();
                    snapshot.buttons.begin_frame(held);
                }
                snapshot
            });
            (client, race, pilot)
        })
        .collect();
    let mut flipped = false;
    let mut armed = false;
    let tick = std::time::Duration::from_micros(16_667);
    let totals = drive_observed(
        &mut host,
        &mut clients,
        ticks,
        &Pace::Virtual(clock.clone(), tick),
        |host| {
            let ships = &host.race().core.sim.world.ships;
            flipped |= ships[0].physics.flip.active;
            armed |= ships.iter().any(|ship| ship.pickup.weapon.is_some());
        },
    );
    for (n, total) in totals.iter().enumerate() {
        assert_eq!(total.hash_mismatches, 0, "client {n}: {total:?}");
        assert_eq!(total.hash_matches, ticks, "client {n}: {total:?}");
    }
    // A client that has heard the end puts the confirmed state back into its race; until then
    // it holds its prediction, some ticks ahead of the server.
    let end = host.race().core.sim.world.tick;
    for _ in 0..200 {
        if clients
            .iter()
            .all(|(_, race, _)| race.core.sim.world.tick == end)
        {
            break;
        }
        for (client, race, _) in &mut clients {
            client.step(race, &oag_gameplay::InputSnapshot::EMPTY);
        }
        host.poll();
        clock.advance(tick);
    }
    let server = &host.race().core.sim;
    let standings = |sim: &oag_raceplay::RaceSim| -> Vec<(u32, u32)> {
        (0..usize::from(sim.world.ship_count))
            .map(|slot| {
                let standing = &sim.world.ships[slot].standing;
                (standing.whole_score(), standing.kills)
            })
            .collect()
    };
    for (n, (_, race, _)) in clients.iter().enumerate() {
        let client = &race.core.sim;
        assert_eq!(
            client.world.tick, server.world.tick,
            "client {n} ends on the server's tick"
        );
        assert_eq!(standings(client), standings(server), "client {n} scores");
        assert_eq!(
            client.eliminator_target(),
            server.eliminator_target(),
            "client {n} target"
        );
    }
    Raced {
        standings: standings(server),
        target: server.eliminator_target(),
        flipped,
        armed,
    }
}

#[test]
#[ignore = "needs a disc image"]
fn a_fury_eliminator_is_scored_the_same_on_both_ends_and_flips() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let raced = race(&params("fury", 400), &source, 5400);
    assert_eq!(raced.target, 400);
    assert!(
        raced.standings.iter().any(|&(score, _)| score > 0),
        "nobody scored a point, so equal scores prove nothing: {:?}",
        raced.standings
    );
    assert!(raced.flipped, "the first seat's flip press turned nobody");
}

/// The control for the above: with no rule set in the message the same race is Pulse's own, on
/// kills, with no points and no flip.
#[test]
#[ignore = "needs a disc image"]
fn a_pulse_eliminator_over_the_wire_has_no_points_and_no_flip() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let raced = race(&params("", 0), &source, 1800);
    assert_eq!(raced.target, oag_race::Mode::ELIMINATOR_KILL_TARGET_DEFAULT);
    assert!(raced.standings.iter().all(|&(score, _)| score == 0));
    assert!(!raced.flipped);
}

/// A target no row offers is another machine's word and is not taken: both ends race the rules'
/// own minimum instead.
#[test]
#[ignore = "needs a disc image"]
fn a_target_the_rules_do_not_offer_races_their_minimum() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let target = |rules: &str, wire: u16| {
        let (race, _) = oag_net::race::load(&params(rules, wire), &source).expect("loads");
        race.core.sim.eliminator_target()
    };
    assert_eq!(target("fury", 400), 400);
    assert_eq!(target("fury", 1), 200);
    assert_eq!(target("fury", 610), 200);
    assert_eq!(target("fury", 0), 200);
}

/// Every mode a LAN host or an online room offers loads and runs over the wire, both ends on the
/// same state at every confirmed tick.
#[test]
#[ignore = "needs a disc image"]
fn every_network_mode_agrees_over_the_wire() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    for mode in oag_race::Mode::ALL {
        if oag_net::race::network_mode(mode) != mode {
            continue;
        }
        let params = RaceParams {
            mode: mode.name().into(),
            ..params("", 0)
        };
        race(&params, &source, 900);
    }
}

/// A Single Race with WEAPONS off travels: nobody on the server picks one up and both clients
/// agree with it. With the pick left on, the same race does.
#[test]
#[ignore = "needs a disc image"]
fn a_single_race_with_weapons_off_hands_nobody_a_weapon() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let source = image.display().to_string();
    let single = |weapons| RaceParams {
        mode: "single_race".into(),
        weapons,
        ..params("", 0)
    };
    assert!(!race(&single(false), &source, 3600).armed);
    assert!(race(&single(true), &source, 3600).armed);
}

/// HD's and Omega's own `TARGET` travels with no rule set named: each end takes a step of its
/// own disc's slider (HD 200 to 600 by 20, Omega 50 to 600 by 25) and any other word races where
/// that slider opens: HD's minimum, Omega's authored `default` of 200.
#[test]
#[ignore = "needs the HD disc image and the extracted Omega package"]
fn an_hd_and_an_omega_network_race_take_a_target_off_their_own_slider() {
    let hd = oag_testdata::image("hdfury-ps3-eu-dec.iso");
    let omega = oag_testdata::exact("data/extracted/ps4");
    for (source, minimum, opens_on) in [(hd, 200, 200), (omega, 50, 200)] {
        let Some(source) = source else {
            continue;
        };
        let source = source.display().to_string();
        let target = |wire| {
            let params = RaceParams {
                track: String::new(),
                ..params("", wire)
            };
            let welcome = Control::Welcome {
                seat: 0,
                params,
                fingerprint: 0,
                circuit: 0,
                rules: 0,
            };
            let Ok(Control::Welcome { params, .. }) = Control::decode(&welcome.encode()) else {
                panic!("not a welcome");
            };
            let (race, _) = oag_net::race::load(&params, &source).expect("loads");
            race.core.sim.eliminator_target()
        };
        assert_eq!(target(300), 300, "{source}");
        assert_eq!(target(minimum), u32::from(minimum), "{source}");
        assert_eq!(target(310), opens_on, "{source}");
        assert_eq!(target(0), opens_on, "{source}");
    }
}
