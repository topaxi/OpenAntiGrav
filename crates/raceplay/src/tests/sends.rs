//! What a race sends on a track's channels by itself, by lap and by the time since GO
//! (`docs/formats/track-file.md`, "By lap and by the clock").

use std::collections::BTreeMap;

use oag_gameplay::Controller;
use oag_physics::collide::moving::{Run, Way};
use oag_race::COUNTDOWN_TICKS;
use oag_trackfile::Track;
use oag_trackfile::art::motion::{Back, Repeat};
use oag_trackfile::sends::{On, Send};

use super::movers::{AT, gated, replayed_for, run, start, start_seeded, trigger};
use super::*;

fn send(channel: &str, on: On, after: f32, every: Option<f32>) -> Send {
    Send {
        channel: format!("test/{channel}"),
        on,
        after,
        every,
        values: Vec::new(),
    }
}

fn with(mut track: Track, sends: Vec<Send>) -> Track {
    for send in &sends {
        if !track.channels.contains(&send.channel) {
            track.channels.push(send.channel.clone());
        }
    }
    track.sends = sends;
    track
}

/// What the tick that has just run had on `channel`.
fn heard(race: &Race, channel: &str) -> Option<f32> {
    let sim = &race.core.sim;
    let key = oag_ext_abi::channel_key(&format!("test/{channel}"));
    let mut fired = sim.extensions.fired().iter();
    fired
        .find(|(at, _, tick)| *at == key && *tick == sim.world.tick - 1)
        .map(|(_, value, _)| *value)
}

fn laps(race: &Race) -> Vec<u32> {
    let ships = &race.core.sim.world.ships[..3];
    ships.iter().map(|ship| ship.standing.lap).collect()
}

/// Three craft for four laps: each kind of row is heard in the ticks its words say and in no
/// other.
#[test]
fn each_row_is_sent_when_it_says() {
    let track = with(
        oag_trackfile::fixture::oval(),
        vec![
            send("first-lap", On::LeaderLap, 1.0, None),
            send("lead", On::LeaderLap, 2.0, Some(2.0)),
            send("lap", On::CraftLap, 1.0, Some(1.0)),
            send("second", On::CraftLap, 2.0, None),
            send("go", On::Go, 0.0, None),
            send("beat", On::Go, 1.5, Some(2.0)),
        ],
    );
    let mut race = start(track, 3);
    let mut sent: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    let mut due: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    let mut before = laps(&race);
    while laps(&race).iter().any(|&lap| lap < 5) {
        run(&mut race, 1);
        let tick = race.core.sim.world.tick;
        assert!(tick < 12_000, "{:?}", laps(&race));
        for channel in ["first-lap", "lead", "lap", "second", "go", "beat"] {
            if let Some(value) = heard(&race, channel) {
                assert_eq!(value, 1.0);
                sent.entry(channel).or_default().push(tick);
            }
        }
        let now = laps(&race);
        let led = *before.iter().max().expect("craft");
        let leads = *now.iter().max().expect("craft");
        let mut says = |channel, when: bool| {
            if when {
                due.entry(channel).or_default().push(tick);
            }
        };
        // On its second lap a craft has completed one.
        says("first-lap", led < 2 && leads == 2);
        says("lead", leads > led && leads % 2 == 1);
        says("lap", before != now);
        let mut each = before.iter().zip(&now);
        says("second", each.any(|(&before, &now)| before < 3 && now == 3));
        let since = tick.checked_sub(COUNTDOWN_TICKS);
        says("go", since == Some(0));
        says(
            "beat",
            since.is_some_and(|since| since >= 90 && (since - 90) % 120 == 0),
        );
        before = now;
    }
    assert_eq!(sent, due);
    assert_eq!(due["first-lap"].len(), 1);
    assert!(due["lead"].len() >= 2 && due["second"].len() >= 2 && due["lap"].len() >= 6);
}

/// The values one race sends, and in which ticks.
fn picks(track: Track, seed: u64) -> Vec<(u64, u32)> {
    let mut race = start_seeded(track, 3, seed);
    let mut picks = Vec::new();
    for _ in 0..3000 {
        run(&mut race, 1);
        if let Some(value) = heard(&race, "way") {
            picks.push((race.core.sim.world.tick, value as u32));
        }
    }
    picks
}

/// A row with several values picks one for each send, all of them in time, the same in every race
/// of the same seed, and the race's own dice are left alone.
#[test]
fn a_row_picks_the_same_values_from_the_same_seed() {
    let track = || {
        let mut by_the_clock = send("way", On::Go, 0.0, Some(1.0));
        by_the_clock.values = vec![1.0, 2.0, 3.0];
        with(oag_trackfile::fixture::oval(), vec![by_the_clock])
    };
    let ways = picks(track(), 7);
    assert_eq!(ways, picks(track(), 7));
    assert_ne!(ways, picks(track(), 8));
    assert!(ways.len() > 40, "{ways:?}");
    for value in 1..=3 {
        let often = ways.iter().filter(|(_, way)| *way == value).count();
        assert!(often >= 5, "{value}: {ways:?}");
    }
    let mut race = start(track(), 3);
    let mut plain = start(oag_trackfile::fixture::oval(), 3);
    run(&mut race, 1200);
    run(&mut plain, 1200);
    assert_eq!(
        race.core.sim.world.rng.snapshot(),
        plain.core.sim.world.rng.snapshot()
    );
}

/// Every craft that completes a lap hears the same pick for that lap.
#[test]
fn a_lap_has_one_value_for_the_whole_field() {
    let mut row = send("way", On::CraftLap, 1.0, Some(1.0));
    row.values = (1..=16).map(|value| value as f32).collect();
    let mut race = start(with(oag_trackfile::fixture::oval(), vec![row]), 3);
    let mut of_lap: BTreeMap<u32, Vec<f32>> = BTreeMap::new();
    while laps(&race).iter().any(|&lap| lap < 4) {
        let before = laps(&race);
        run(&mut race, 1);
        let now = laps(&race);
        let done: Vec<_> = (0..3).filter(|&slot| now[slot] > before[slot]).collect();
        // Two laps in one tick would have two values.
        if let [slot] = done[..] {
            let value = heard(&race, "way").expect("a lap");
            of_lap.entry(now[slot]).or_default().push(value);
        }
        assert!(race.core.sim.world.tick < 12_000);
    }
    assert!(of_lap.values().any(|values| values.len() > 1));
    for values in of_lap.values() {
        assert!(values.iter().all(|value| value == &values[0]), "{of_lap:?}");
    }
    let mut firsts: Vec<_> = of_lap.values().map(|values| values[0] as u32).collect();
    firsts.dedup();
    assert!(firsts.len() > 1, "each lap the same: {of_lap:?}");
}

/// A gate that the leader's first lap opens, and that shuts and opens by the clock after that. No
/// craft is ever in its box.
fn by_lap_and_clock() -> Track {
    let mut track = gated(&[(0.0, 0.0), (2.0, 1.0)], Repeat::Clamp);
    // Beside the road, so that everybody completes their laps.
    let part = &mut track.movers[0].parts[0];
    let across = Vec3::from(track.ai.paths[0].points[AT].lateral) * 200.0;
    let aside = |to: [f32; 3]| (Vec3::from(to) + across).to_array();
    part.translation = aside(part.translation);
    part.moves = part.moves.iter().map(|&(at, to)| (at, aside(to))).collect();
    track.movers[0].on = Some("test/open".into());
    track.movers[0].back = Some(Back {
        on: "test/shut".into(),
        value: None,
        gives_way: 0.0,
    });
    with(
        track,
        vec![
            send("open", On::LeaderLap, 1.0, Some(1.0)),
            send("shut", On::Go, 1.0, Some(7.0)),
        ],
    )
}

fn gate(race: &Race) -> Run {
    race.core.sim.movers.runs()[0]
}

/// The gate goes in the tick after the one that sent it. The race is the same straight through,
/// from a snapshot before either order, and from a server's state, which knows nothing of rows.
#[test]
fn a_gate_that_is_sent_by_lap_is_the_same_in_every_copy_of_the_race() {
    let mut race = start(by_lap_and_clock(), 3);
    let mut kept = std::collections::VecDeque::new();
    let mut turns = [0, 0];
    let mut last = gate(&race);
    while turns[0] < 2 || turns[1] < 2 {
        kept.push_back(race.snapshot_sim());
        if kept.len() > 30 {
            kept.pop_front();
        }
        run(&mut race, 1);
        let now = gate(&race);
        let tick = race.core.sim.world.tick;
        assert!(tick < 9000, "{turns:?}");
        if now != last {
            assert_eq!(now.since(), Some(tick));
            let way = usize::from(now.way() == Way::Back);
            assert_eq!(heard(&race, ["open", "shut"][way]), Some(1.0));
            turns[way] += 1;
        }
        last = now;
    }
    let tick = race.core.sim.world.tick;
    let state = race.core.sim.server_state();
    let mut other = start(by_lap_and_clock(), 3);
    other.core.sim = race.snapshot_sim();
    run(&mut race, 2400);
    let straight = (race.core.sim.state_hash(), gate(&race));
    assert_ne!(gate(&race), last, "nothing was sent after that");

    race.restore_sim(&kept[0]);
    let back = race.core.sim.world.tick;
    run(&mut race, (tick + 2400 - back) as usize);
    let rewound = (race.core.sim.state_hash(), gate(&race));
    assert_eq!(rewound, straight, "after a rewind");

    other.core.sim.movers.forget_runs();
    let sim = &mut other.core.sim;
    sim.adopt_server_state(&state).expect("its own tick");
    run(&mut other, 2400);
    let corrected = (other.core.sim.state_hash(), gate(&other));
    assert_eq!(corrected, straight, "after a correction");
}

/// A replay has the inputs alone and sends the same.
#[test]
fn a_replay_sends_what_the_race_did() {
    let gate = replayed_for(by_lap_and_clock, 3000);
    assert!(gate.since().is_some_and(|tick| tick > 1000), "{gate:?}");
}

/// A craft in a box that opens the gate in the very tick the clock shuts it: the start wins, as it
/// does between two boxes, whichever of the two is the clock's.
#[test]
fn a_box_and_the_clock_in_one_tick_are_a_start() {
    for clock_opens in [false, true] {
        let mut track = gated(&[(0.0, 0.0), (2.0, 1.0)], Repeat::Clamp);
        trigger(&mut track, AT - 8);
        let place = Vec3::from(track.ai.paths[0].points[AT - 8].pos);
        let (of_box, of_clock) = ("test/box", "test/clock");
        track.channels = vec![of_box.into()];
        track.triggers[0].emits = Some(of_box.into());
        let (on, back) = if clock_opens {
            (of_clock, of_box)
        } else {
            (of_box, of_clock)
        };
        track.movers[0].on = Some(on.into());
        track.movers[0].back = Some(Back {
            on: back.into(),
            value: None,
            gives_way: 0.0,
        });
        let track = with(track, vec![send("clock", On::Go, 1.0, None)]);
        let mut race = start(track, 1);
        race.core.sim.set_autopilot(false);
        race.core.sim.world.controllers[0] = Controller::Local;
        run(&mut race, COUNTDOWN_TICKS as usize + 59);
        assert_eq!(gate(&race), Run::default());
        let body = &mut race.core.sim.world.ships[0].physics.body;
        body.position = place + Vec3::Y * 4.0;
        body.linear_velocity = Vec3::ZERO;
        run(&mut race, 1);
        assert_eq!(heard(&race, "box"), Some(1.0), "{clock_opens}");
        assert_eq!(heard(&race, "clock"), Some(1.0), "{clock_opens}");
        let tick = race.core.sim.world.tick;
        let gate = gate(&race);
        assert_eq!(
            (gate.way(), gate.since()),
            (Way::On, Some(tick)),
            "{clock_opens}"
        );
    }
}

/// An animation with no way back is left alone while it runs, by a row as by a box.
#[test]
fn a_gate_without_a_way_back_is_not_started_again_while_it_runs() {
    let mut track = gated(
        &[(0.0, 1.0), (1.0, 0.0), (2.0, 0.0), (3.0, 1.0)],
        Repeat::Clamp,
    );
    track.movers[0].on = Some("test/clock".into());
    let track = with(track, vec![send("clock", On::Go, 0.0, Some(2.0))]);
    let mut race = start(track, 1);
    let mut starts = std::collections::BTreeSet::new();
    for _ in 0..COUNTDOWN_TICKS + 1000 {
        run(&mut race, 1);
        starts.extend(gate(&race).since());
    }
    // Asked every 120 ticks, and 180 ticks long.
    let asked: Vec<_> = (0..5).map(|n| COUNTDOWN_TICKS + n * 240).collect();
    assert_eq!(starts.into_iter().collect::<Vec<_>>(), asked[..5]);
}

/// The rows are in the circuit's fingerprint, and a circuit without any has the one it had.
#[test]
fn the_rows_are_in_the_fingerprint() {
    let hash = |sends| {
        let track = with(oag_trackfile::fixture::oval(), sends);
        start(track, 1).core.sim.circuit_hash()
    };
    let plain = start(oag_trackfile::fixture::oval(), 1).core.sim;
    assert_eq!(hash(Vec::new()), plain.circuit_hash());
    let early = hash(vec![send("clock", On::Go, 1.0, None)]);
    let late = hash(vec![send("clock", On::Go, 2.0, None)]);
    assert!(early != late && early != plain.circuit_hash());
}
