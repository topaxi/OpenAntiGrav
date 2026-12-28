//! Wipeout HD/Fury and a 2048 with both packs in one race, each from its own disc
//! (`docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md`): admitted through a
//! LAN host's lobby, raced over a lossy 100 ms link to the finish, every craft where the server
//! has it, then each client's replay of it played back. And the joins that stay refused.

use crate::pressings_ground_truth::Jumps;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use oag_gameplay::MAX_SHIPS;
use oag_net::client::{Client, Stats};
use oag_net::host::Host;
use oag_net::lan::Config;
use oag_net::link::{Clock, Conditions, Link, Loopback, Shim};
use oag_net::lobby::Lobby;
use oag_net::wire::{Pick, RaceParams};
use oag_raceplay::{Race, RaceSim};
use oag_title::cross_play::Half;

use crate::loopback::{Pace, Pilot, ready_all};

type Title = &'static oag_title::Title;

/// The two titles' sources, or `None` without the data.
fn sources() -> Option<[(Title, String); 2]> {
    let hd = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let vita = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    Some([hd, vita].map(|path| {
        let source = path.display().to_string();
        let title = oag_source::title::identify(&source).expect("a title");
        (title, source)
    }))
}

/// `title` with everything its family needs mounted.
fn half(title: Title) -> Half {
    let needs = title.cross_play.expect("a cross-play title").needs;
    Half::of(title, needs.iter().copied()).expect("both packs")
}

/// A race `title` hosts on the circuit the family calls `shared`, as its menus would offer it.
pub(crate) fn hosting((title, source): &(Title, String), shared: &str) -> Config {
    let half = half(title);
    Config {
        source: source.clone(),
        params: RaceParams {
            title: title.name.into(),
            track: half.play().entry(shared).expect("a shared circuit"),
            team: "Qirex_c1".into(),
            class: "RAPIER".into(),
            mode: "single_race".into(),
            difficulty: "elite".into(),
            scheme: "veteran".into(),
            seed: 0x5EED,
            people: 1,
            opponents: true,
            weapons: true,
            laps: 2,
            ..RaceParams::default()
        },
        name: "host".into(),
        track_label: String::new(),
        port: 0,
        platform: "any".into(),
        build: "b".into(),
        content: oag_net::discovery::NO_MODS,
        mount: None,
        discovery_port: 0,
        half: Some(half),
        legs: Vec::new(),
        share: None,
    }
}

type Places = [[u32; 3]; MAX_SHIPS];

fn places(sim: &RaceSim) -> Places {
    sim.world
        .ships
        .map(|ship| ship.physics.body.position.to_array().map(f32::to_bits))
}

/// Where the server had every craft, by tick.
type Seen = Rc<RefCell<BTreeMap<u64, Places>>>;

/// The server's Zone Battle field, by tick; empty in every other mode.
type Fields = Rc<RefCell<BTreeMap<u64, oag_gameplay::ZoneBattleField>>>;

/// The player's driver, checking before each step that the race the client holds as confirmed
/// is the server's, and noting how far what it shows is from where the server then has it.
fn watching(server: &Seen, fields: &Fields, shown: &Seen, checked: &Rc<RefCell<u32>>) -> Pilot {
    let (server, shown, checked) = (server.clone(), shown.clone(), checked.clone());
    let fields = fields.clone();
    let mut last = 0;
    Box::new(move |client, race| {
        let confirmed = client.confirmed().expect("ready");
        let tick = confirmed.world.tick;
        if tick > last {
            assert_eq!(
                Some(&places(confirmed)),
                server.borrow().get(&tick),
                "the confirmed race at tick {tick} is not the server's"
            );
            assert_eq!(
                confirmed.zone_battle(),
                fields.borrow().get(&tick),
                "the confirmed Zone Battle at tick {tick} is not the server's"
            );
            last = tick;
            *checked.borrow_mut() += 1;
        }
        let sim = &race.core.sim;
        shown.borrow_mut().insert(sim.world.tick, places(sim));
        client.bot_input(race)
    })
}

/// How far apart the farthest craft of `a` and `b` is.
fn apart(a: &Places, b: &Places) -> f32 {
    let at = |place: [u32; 3]| oag_core::math::Vec3::from_array(place.map(f32::from_bits));
    (0..MAX_SHIPS)
        .map(|slot| (at(a[slot]) - at(b[slot])).length())
        .fold(0.0, f32::max)
}

/// `from` hosts, and both titles race it over 100 ms with one datagram in fifty lost.
fn both_race_to_the_finish(from: usize, mode: &str) {
    let conditions = Conditions {
        one_way: web_time::Duration::from_millis(50),
        loss: 0.02,
        ..Conditions::default()
    };
    both_race(from, mode, conditions);
}

/// [`both_race_to_the_finish`] over `conditions`: what each client drew jumping, the host's
/// title first.
fn both_race(from: usize, mode: &str, conditions: Conditions) -> Option<[Jumps; 2]> {
    let sources = sources()?;
    let mut config = hosting(&sources[from], "sebenco_climb/track.vex");
    config.params.mode = mode.into();
    if mode == "zone_battle" {
        // Not the title's default, so a dropped target shows.
        config.params.zone_target = 25;
    }
    let eliminator = mode == "eliminator";
    let clock = Clock::default();
    let mut lobby = Lobby::new();
    lobby.take_titles(config.titles());
    let mut clients: Vec<Client> = [from, 1 - from]
        .into_iter()
        .map(|at| {
            let title = sources[at].0;
            let (joiner, host) = Loopback::pair();
            lobby.join(Box::new(host));
            let link: Box<dyn Link> =
                Box::new(Shim::with_clock(joiner, conditions, clock.clone()));
            let pick = Pick {
                team: if at == 0 { "Assegai" } else { "Triakis_c1" },
                title: title.name,
                family: half(title).play().family,
                ..Pick::default()
            };
            Client::connect_as(link, title.name, pick)
        })
        .collect();
    for _ in 0..100 {
        clock.advance(web_time::Duration::from_millis(1));
        for client in &mut clients {
            assert!(client.poll_welcome().expect("not refused").is_none());
        }
        lobby.poll();
    }
    assert_eq!(lobby.len(), 2, "both are admitted");
    let params = config.race_of(&lobby);
    assert_eq!(params.family, "hd-fury");
    let (race, _) = oag_net::race::load(&params, &config.source).expect("the host loads");
    let races = [from, 1 - from].map(|at| {
        let source = &sources[at].1;
        oag_net::race::load(&params, source)
            .expect("a client loads")
            .0
    });
    let room = params.clone();
    let mut host = Host::new(race, params);
    for (name, link) in lobby.take() {
        host.seat(link, name).expect("seated");
    }
    let server = Seen::default();
    let fields = Fields::default();
    let seen: [(Seen, Rc<RefCell<u32>>); 2] = Default::default();
    let mut clients: Vec<(Client, Box<Race>, Pilot)> = clients
        .into_iter()
        .zip(races)
        .zip(&seen)
        .map(|((client, race), (shown, checked))| {
            (client, race, watching(&server, &fields, shown, checked))
        })
        .collect();
    let pace = Pace::Virtual(clock.clone(), std::time::Duration::from_micros(16_667));
    ready_all(&mut host, &mut clients, &pace);
    // What the menus arm, with a hash stored for every tick instead of one a second.
    for ((_, race, _), at) in clients.iter_mut().zip([from, 1 - from]) {
        race.start_recording(crate::crossplay_replay::header(sources[at].0, &room));
    }
    host.start(0);
    let mut totals = [Stats::default(); 2];
    let mut jumps: [Jumps; 2] = Default::default();
    let mut bytes = 0;
    let mut states = BTreeMap::new();
    while !host.finished() {
        // An Eliminator lasts until somebody has the kills: five to eleven minutes, depending on
        // the ticks the bots' shots fall on.
        assert!(
            host.tick_number() < 72_000,
            "nobody finished in twenty minutes"
        );
        host.poll();
        host.tick();
        let sim = &host.race().core.sim;
        server.borrow_mut().insert(sim.world.tick, places(sim));
        if let Some(field) = sim.zone_battle() {
            fields.borrow_mut().insert(sim.world.tick, *field);
        }
        let state = sim.server_state();
        bytes += state.len();
        states.insert(sim.world.tick, state);
        for (seat, ((client, race, pilot), total)) in
            clients.iter_mut().zip(&mut totals).enumerate()
        {
            let own = pilot(client, race);
            client.step(race, &own);
            jumps[seat].frame(race, seat);
            let stats = client.take_stats();
            total.states_adopted += stats.states_adopted;
            total.hash_mismatches += stats.hash_mismatches;
            total.hash_matches += stats.hash_matches;
            total.corrections += stats.corrections;
            total.stalls += stats.stalls;
        }
        clock.advance(web_time::Duration::from_micros(16_667));
    }
    let ticks = host.tick_number();
    let board = host.board();
    host.end("the race is over");
    for _ in 0..200 {
        clock.advance(web_time::Duration::from_millis(2));
        for (client, race, _) in &mut clients {
            client.step(race, &oag_gameplay::InputSnapshot::EMPTY);
        }
    }
    println!(
        "{ticks} ticks, a state of {} bytes on average",
        bytes / ticks as usize
    );
    assert!(ticks >= 3_600, "a race of {ticks} ticks is under a minute");
    assert_eq!(board.rows.len(), 8);
    if eliminator {
        let kills: u32 = board
            .rows
            .iter()
            .map(|row| u32::from(row.eliminations))
            .sum();
        println!("{kills} kills on the board: {:?}", board.rows);
        assert!(kills > 0, "nobody was destroyed");
    }
    if mode == "zone_battle" {
        let host_field = host.race().core.sim.zone_battle().expect("a Zone Battle");
        assert_eq!(host_field.rules.start_target, 25);
        let winner = host.race().core.sim.zone_battle_winner();
        assert!(winner.is_some(), "nobody reached the target");
        let zones: Vec<f32> = host_field
            .rules
            .racers
            .iter()
            .map(|racer| racer.zone)
            .collect();
        println!(
            "winner {winner:?}, target {}, zones {zones:?}",
            host_field.rules.target
        );
        for (client, race, _) in &clients {
            assert_eq!(
                client.confirmed().and_then(RaceSim::zone_battle),
                Some(host_field)
            );
            assert_eq!(race.core.sim.zone_battle_winner(), winner);
        }
    }
    let order = |board: &oag_net::wire::board::Board| -> Vec<(u8, u8)> {
        board.rows.iter().map(|row| (row.place, row.slot)).collect()
    };
    for (n, (client, race, _)) in clients.iter().enumerate() {
        let (shown, checked) = &seen[n];
        let checked = *checked.borrow();
        let errors: Vec<f32> = shown
            .borrow()
            .iter()
            .filter_map(|(tick, places)| Some(apart(places, server.borrow().get(tick)?)))
            .collect();
        let off = errors.iter().filter(|error| **error > 1.0).count();
        println!(
            "client {n}: {} states adopted, {} corrections, {} stalls; {checked} confirmed races \
             compared; shown {off} of {} ticks more than a unit off, {} at most",
            totals[n].states_adopted,
            totals[n].corrections,
            totals[n].stalls,
            errors.len(),
            errors.iter().copied().fold(0.0, f32::max)
        );
        assert_eq!(totals[n].hash_mismatches, 0, "client {n} refused a state");
        assert!(
            checked > ticks * 9 / 10,
            "client {n}: {checked} of {ticks} ticks confirmed"
        );
        assert_eq!(client.confirmed_tick(), ticks, "client {n}");
        assert_eq!(
            Some(&places(&race.core.sim)),
            server.borrow().get(&u64::from(ticks)),
            "client {n} ends where the server does"
        );
        let own = oag_net::race::final_board(race, &host.seat_names());
        assert_eq!(order(&own), order(&board), "client {n}: finishing order");
        assert_eq!(client.final_board(), Some(&board), "client {n}");
        crate::crossplay_replay::plays_back(&crate::crossplay_replay::Recorded {
            replay: race.recorded().expect("the client records"),
            source: &sources[[from, 1 - from][n]].1,
            live: race,
            server: host.race(),
            states: &states,
            hosts_title: n == 0,
        });
    }
    Some(jumps)
}

/// Every client of a room of two titles takes the server's state, so its opponents are
/// corrected all race: they glide, and none of them jumps far.
#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_room_of_two_titles_glides_the_opponents() {
    let conditions = Conditions {
        one_way: web_time::Duration::from_millis(75),
        ..Conditions::default()
    };
    let Some(jumps) = both_race(0, "single_race", conditions) else {
        return;
    };
    for (name, jumps) in ["HD/Fury", "2048"].iter().zip(jumps) {
        let largest = jumps.others.iter().copied().fold(0.0, f32::max);
        assert!(
            largest < 4.0,
            "an opponent jumped {largest} units on the {name} screen"
        );
    }
}

/// Prints what each client of a room of two titles draws jumping, a craft a frame.
/// `OAG_SWEEP=1`.
#[test]
#[ignore = "a measurement; OAG_SWEEP=1"]
fn measure_what_a_room_of_two_titles_sees_jump() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    for round_trip in [60, 150] {
        let conditions = Conditions {
            one_way: web_time::Duration::from_millis(round_trip / 2),
            ..Conditions::default()
        };
        let Some(jumps) = both_race(0, "single_race", conditions) else {
            return;
        };
        for (name, jumps) in ["HD/Fury (hosts)", "2048"].iter().zip(jumps) {
            println!(
                "{round_trip} ms, {name}:\n   own craft {}\n   others    {}",
                Jumps::told(jumps.own),
                Jumps::told(jumps.others),
            );
        }
    }
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn hd_hosts_a_2048_and_both_race_to_the_same_finish() {
    both_race_to_the_finish(0, "single_race");
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_hosts_hd_and_both_race_to_the_same_finish() {
    both_race_to_the_finish(1, "single_race");
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn hd_hosts_a_2048_and_both_finish_the_same_zone_battle() {
    both_race_to_the_finish(0, "zone_battle");
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_hosts_hd_and_both_finish_the_same_zone_battle() {
    both_race_to_the_finish(1, "zone_battle");
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn hd_hosts_a_2048_and_both_finish_the_same_eliminator() {
    both_race_to_the_finish(0, "eliminator");
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn a_2048_hosts_hd_and_both_finish_the_same_eliminator() {
    both_race_to_the_finish(1, "eliminator");
}

/// Says hello to `config`'s lobby after the host has, and what became of it.
fn joins(config: &Config, pick: Pick<'_>) -> Result<(), String> {
    let mut lobby = Lobby::new();
    lobby.take_titles(config.titles());
    let own = Pick {
        team: &config.params.team,
        title: &config.params.title,
        family: config.half.map_or("", |half| half.play().family),
        ..Pick::default()
    };
    let mut enter = |pick| {
        let (joiner, host) = Loopback::pair();
        lobby.join(Box::new(host));
        let mut end = Client::connect_as(Box::new(joiner) as Box<dyn Link>, "p", pick);
        lobby.poll();
        (end.poll_welcome().map(|_| ()), lobby.len(), end)
    };
    let (host, _, _end) = enter(own);
    assert!(host.is_ok(), "the host is refused");
    let (refused, people, _end) = enter(pick);
    assert_eq!(people, 1 + usize::from(refused.is_ok()));
    refused.map_err(|why| why.to_string())
}

fn by_slug(slug: &str) -> Title {
    oag_source::title::by_slug(slug).expect(slug)
}

/// An unfinished path stays shut: what a mixed room cannot race is refused at the hello, each
/// for its own reason, and one change from the join that is taken.
#[test]
fn a_mixed_room_refuses_what_it_cannot_race() {
    let hd = (by_slug("wipeout-hd"), String::new());
    let vita = (by_slug("wipeout-2048"), String::new());
    let shared = "vineta_k/track.vex";
    let config = hosting(&hd, shared);
    let packed = Pick {
        team: "Assegai",
        title: vita.0.name,
        family: "hd-fury",
        ..Pick::default()
    };
    assert_eq!(joins(&config, packed), Ok(()));
    let hd_joins = Pick {
        title: hd.0.name,
        ..packed
    };
    assert_eq!(joins(&hosting(&vita, shared), hd_joins), Ok(()));

    let refused = |config: &Config, pick, what: &str| {
        joins(config, pick).expect_err(what);
    };
    let packless = Pick {
        family: "",
        ..packed
    };
    refused(&config, packless, "a 2048 without the packs");
    let pulse = Pick {
        title: by_slug("wipeout-pulse").name,
        ..packless
    };
    refused(&config, pulse, "a title outside the pair");
    type Change = fn(&mut Config);
    let but = |change: Change| {
        let mut config = hosting(&vita, shared);
        change(&mut config);
        config
    };
    let changed: [(&str, Change); 4] = [
        ("a 2048 host without the packs", |c| c.half = None),
        ("a circuit only 2048 has", |c| {
            c.params.track = by_slug("wipeout-2048").race.track.into();
        }),
        ("a mode whose state is not sent", |c| {
            c.params.mode = "detonator".into();
        }),
        ("a class HD does not have", |c| {
            c.params.class = "SUPERPHANTOM".into();
        }),
    ];
    for (what, change) in changed {
        let config = but(change);
        assert!(config.shared().is_none(), "{what} is offered");
        refused(&config, hd_joins, what);
    }
    // The host's own craft opens the race to the family, or does not.
    let closed = but(|c| {
        c.params.team = by_slug("wipeout-2048").race.team.into();
    });
    refused(&closed, hd_joins, "a craft HD does not have, on the host");
}

/// A room open to the family takes no guest's pick of a craft the other title does not have:
/// the pick is left unmade, so START waits, and nobody is shut out.
#[test]
fn a_guests_own_craft_is_not_taken_by_an_open_room() {
    let vita = (by_slug("wipeout-2048"), String::new());
    let config = hosting(&vita, "vineta_k/track.vex");
    let mut lobby = Lobby::new();
    lobby.take_titles(config.titles());
    let own = vita.0.race.team;
    let mut ends: Vec<Client> = ["Qirex_c1", "Assegai"]
        .into_iter()
        .map(|team| {
            let (joiner, host) = Loopback::pair();
            lobby.join(Box::new(host));
            let pick = Pick {
                team,
                title: vita.0.name,
                family: "hd-fury",
                ..Pick::default()
            };
            let mut end = Client::connect_as(Box::new(joiner) as Box<dyn Link>, team, pick);
            end.pick(pick, true);
            end
        })
        .collect();
    lobby.poll();
    assert!(lobby.waiting_for().is_empty());
    ends[1].pick(own, true);
    lobby.poll();
    assert_eq!(lobby.teams(), ["Qirex_c1", "Assegai"]);
    assert!(lobby.open_to_family());
}

/// Once two titles are in, another person of the host's own title needs the family's content
/// as well: the race they came for is no longer their title's own.
#[test]
fn a_mixed_room_takes_no_one_without_the_familys_content() {
    let vita = (by_slug("wipeout-2048"), String::new());
    let config = hosting(&vita, "vineta_k/track.vex");
    let mut lobby = Lobby::new();
    lobby.take_titles(config.titles());
    let said = [
        (vita.0.name, "hd-fury"),
        (by_slug("wipeout-hd").name, "hd-fury"),
        (vita.0.name, ""),
    ];
    let mut ends = Vec::new();
    for (title, family) in said {
        let (joiner, host) = Loopback::pair();
        lobby.join(Box::new(host));
        let pick = Pick {
            title,
            family,
            ..Pick::default()
        };
        ends.push(Client::connect_as(
            Box::new(joiner) as Box<dyn Link>,
            title,
            pick,
        ));
        lobby.poll();
    }
    assert_eq!(lobby.len(), 2);
    let refusal = ends[2].poll_welcome().expect_err("the third is refused");
    assert!(refusal.is::<oag_net::client::LacksContent>(), "{refusal:#}");
    let race = config.race_of(&lobby);
    assert_eq!(
        (race.family.as_str(), race.track.as_str()),
        ("hd-fury", "vineta_k/track.vex")
    );
}

/// A room of one title is raced as it always was, whatever its people could have raced.
#[test]
fn a_room_of_one_title_is_no_mixed_room() {
    let vita = (by_slug("wipeout-2048"), String::new());
    let config = hosting(&vita, "vineta_k/track.vex");
    let mut lobby = Lobby::new();
    lobby.take_titles(config.titles());
    let _ends = ["hd-fury", ""].map(|family| {
        let (joiner, host) = Loopback::pair();
        lobby.join(Box::new(host));
        let pick = Pick {
            title: vita.0.name,
            family,
            ..Pick::default()
        };
        Client::connect_as(Box::new(joiner) as Box<dyn Link>, "p", pick)
    });
    lobby.poll();
    assert_eq!(lobby.len(), 2);
    let race = config.race_of(&lobby);
    assert_eq!(
        (race.family.as_str(), &race.track),
        ("", &config.params.track)
    );
}
