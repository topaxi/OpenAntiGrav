//! Two pressings of Wipeout Pure in one race (`docs/networking/online-lobby.md`, "Two pressings
//! of a disc"): the 1.04 copy and the 2.00 copy differ in what the simulation reads of some
//! circuits.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use oag_gameplay::MAX_SHIPS;
use oag_net::client::{Client, Stats};
use oag_net::fair::{Chain, Checkpoint, Claim, Proof, Verdict, judge, params_hash};
use oag_net::host::Host;
use oag_net::link::{Clock, Conditions, Link, Loopback, Shim};
use oag_net::online::hostkey::PlayerKey;
use oag_net::wire::{Control, Datagram, Held, RaceParams, TickRecord};
use oag_raceplay::{Race, RaceSim};
use web_time::Instant;

use crate::loopback::{Pace, Pilot, ready_all};

const MODESTO: &str = "Data\\Environments\\03_Modesto_Heights\\track.vex";
const BLUE_RIDGE: &str = "Data\\Environments\\07_Blue_Ridge\\track.vex";
const SEBENCO: &str = "Data\\Environments\\10_Sebenco_Climb\\track.vex";
/// A circuit the two pressings store differently and the simulation reads alike.
const VINETA: &str = "Data\\Environments\\01_Vineta_K\\track.vex";

/// The 2.00 and the 1.04 pressing, or `None` without the data.
fn pressings() -> Option<[String; 2]> {
    let new = oag_testdata::exact("data/images/pure-psp-usa.chd")?;
    let old = oag_testdata::exact("data/images/pure-psp-usa-104.chd")?;
    Some([new, old].map(|path| path.display().to_string()))
}

fn params(track: &str) -> RaceParams {
    RaceParams {
        title: "Wipeout Pure".into(),
        track: track.into(),
        class: "VENOM".into(),
        mode: "single_race".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        seed: 7,
        people: 2,
        opponents: true,
        weapons: true,
        ..RaceParams::default()
    }
}

#[test]
#[ignore = "needs data/images"]
fn a_referee_on_the_other_pressing_does_not_strike_an_honest_host() {
    let Some([new, old]) = pressings() else {
        return;
    };
    let params = params(MODESTO);
    // What an honest host on 1.04 signs.
    let (mut race, _) = oag_net::race::load(&params, &old).expect("the host loads");
    let fingerprint = oag_net::race::fingerprint(&race, &params);
    let mut edges = [oag_gameplay::input::Input::new(); 2];
    let records: Vec<TickRecord> = (0..600)
        .map(|_| {
            let inputs = vec![
                Held {
                    buttons: oag_gameplay::input::Button::Cross.bit(),
                    ..Held::default()
                };
                2
            ];
            let mut snapshots = oag_gameplay::PlayerInputs::none();
            for (slot, held) in inputs.iter().enumerate() {
                snapshots.set(slot, held.snapshot(&mut edges[slot]));
            }
            oag_net::race::presence(&mut race, 0);
            race.tick_sim_only(&snapshots);
            TickRecord {
                hash: race.core.sim.state_hash(),
                inputs,
                retired: 0,
            }
        })
        .collect();
    let key = PlayerKey::generate().expect("a key");
    let hash = params_hash(&params);
    let signed = |circuit: u64| {
        let mut chain = Chain::new(&hash, fingerprint, circuit);
        for record in &records {
            chain.push(record);
        }
        Proof {
            claim: Claim::Desync,
            fingerprint,
            circuit,
            checkpoint: Checkpoint::sign(&key, &hash, &chain),
            records: records.clone(),
        }
    };
    let judged = |circuit: u64| {
        let (mut lobbys, _) = oag_net::race::load(&params, &new).expect("the lobby loads");
        let later = Instant::now() + Duration::from_secs(600);
        judge(&mut lobbys, &params, &signed(circuit), later)
    };
    let honest = judged(race.core.sim.circuit_hash());
    assert!(
        matches!(honest, Verdict::NotCheckable(_)),
        "an honest host: {honest:?}"
    );
    let claimed = judged(42);
    assert!(
        matches!(claimed, Verdict::Proven(_)),
        "a value no release has excuses nothing: {claimed:?}"
    );
}

/// The title's table is what the discs give: a row for each release's copy of each circuit
/// that differs.
#[test]
#[ignore = "needs data/images"]
fn the_table_of_pressing_circuits_is_what_the_discs_give() {
    let Some([new, old]) = pressings() else {
        return;
    };
    let Some(eu) = oag_testdata::exact("data/images/pure-psp-eu.chd") else {
        return;
    };
    let eu = eu.display().to_string();
    let offer = oag_net::extract::offer(&new).expect("an offer");
    let mut rows = Vec::new();
    for track in &offer.tracks {
        let [new, eu, old] = [&new, &eu, &old].map(|source| {
            let (race, _) = oag_net::race::load(&params(track), source).expect("loads");
            race.core.sim.circuit_hash()
        });
        assert_eq!(eu, new, "{track}: the EU copy reads as 2.00 does");
        if old != new {
            rows.push((track.clone(), new));
            rows.push((track.clone(), old));
        }
    }
    let title = oag_source::title::ALL
        .iter()
        .find(|title| title.name == "Wipeout Pure")
        .expect("Pure");
    let table: Vec<(String, u64)> = title
        .pressing_circuits
        .iter()
        .map(|&(track, value)| (track.to_string(), value))
        .collect();
    rows.sort();
    let mut have = table;
    have.sort();
    let told = |rows: &[(String, u64)], other: &[(String, u64)]| -> Vec<String> {
        rows.iter()
            .filter(|row| !other.contains(row))
            .map(|(track, value)| format!("{track} {value:#018x}"))
            .collect()
    };
    assert!(
        rows == have,
        "oag-pure's pressings table: missing {:?}, stale {:?}",
        told(&rows, &have),
        told(&have, &rows)
    );
}

/// A player host is followed only to a copy some release has: any other value takes the
/// counted and reported path.
#[test]
#[ignore = "needs data/images"]
fn a_player_host_is_followed_only_to_a_copy_a_release_has() {
    let Some([new, old]) = pressings() else {
        return;
    };
    let params = RaceParams {
        people: 1,
        ..params(SEBENCO)
    };
    for (lie, followed) in [(None, true), (Some(42), false)] {
        let clock = Clock::default();
        let pace = Pace::Virtual(clock.clone(), Duration::from_micros(16_667));
        let load = |source: &str| oag_net::race::load(&params, source).expect("loads").0;
        let mut host = Host::new(load(&new), params.clone());
        let (joiner, server) = Loopback::pair();
        host.join(Box::new(Rewriting {
            inner: Box::new(server),
            circuit: lie,
        }));
        let link = Shim::with_clock(joiner, Conditions::default(), clock.clone());
        let mut client = Client::connect(Box::new(link), "old");
        // A player host's race: the lobby gives its key.
        client.guard([0; 32], [1; 32], None);
        let pilot: Pilot = Box::new(|client, race| client.bot_input(race));
        let mut clients = vec![(client, load(&old), pilot)];
        let totals = crate::loopback::drive(&mut host, &mut clients, 900, &pace);
        assert_eq!(clients[0].0.follows(), followed, "host value {lie:?}");
        assert_eq!(totals[0].hash_mismatches == 0, followed, "{totals:?}");
    }
}

/// A server end that names another circuit value in its welcome.
struct Rewriting {
    inner: Box<dyn Link>,
    circuit: Option<u64>,
}

impl Link for Rewriting {
    fn send_datagram(&mut self, bytes: Vec<u8>) {
        self.inner.send_datagram(bytes);
    }
    fn recv_datagram(&mut self) -> Option<Vec<u8>> {
        self.inner.recv_datagram()
    }
    fn send_reliable(&mut self, bytes: Vec<u8>) {
        let bytes = match (Control::decode(&bytes), self.circuit) {
            (Ok(mut message), Some(lie)) => {
                if let Control::Welcome { circuit, .. } = &mut message {
                    *circuit = lie;
                }
                message.encode()
            }
            _ => bytes,
        };
        self.inner.send_reliable(bytes);
    }
    fn recv_reliable(&mut self) -> Option<Vec<u8>> {
        self.inner.recv_reliable()
    }
    fn closed(&self) -> Option<String> {
        self.inner.closed()
    }
    fn max_datagram(&self) -> usize {
        self.inner.max_datagram()
    }
}

/// The server end of a seat's link, counting the race states sent down it.
struct Counting {
    inner: Box<dyn Link>,
    states: Arc<AtomicUsize>,
}

impl Link for Counting {
    fn send_datagram(&mut self, bytes: Vec<u8>) {
        if matches!(Datagram::decode(&bytes), Ok(Datagram::State(_))) {
            self.states.fetch_add(1, Ordering::Relaxed);
        }
        self.inner.send_datagram(bytes);
    }
    fn recv_datagram(&mut self) -> Option<Vec<u8>> {
        self.inner.recv_datagram()
    }
    fn send_reliable(&mut self, bytes: Vec<u8>) {
        self.inner.send_reliable(bytes);
    }
    fn recv_reliable(&mut self) -> Option<Vec<u8>> {
        self.inner.recv_reliable()
    }
    fn closed(&self) -> Option<String> {
        self.inner.closed()
    }
    fn max_datagram(&self) -> usize {
        self.inner.max_datagram()
    }
}

/// What a race shows of the parts a player sees: every craft's place and shield, every
/// person's race state.
fn seen(sim: &RaceSim) -> String {
    let craft = sim
        .world
        .ships
        .map(|s| (s.physics.body.position, s.physics.shield));
    format!("{craft:?}{:?}{:?}", sim.world.race, sim.zone_battle())
}

/// The jumps one client drew, a craft a frame: how far each moved from where its own speed
/// would have carried it.
#[derive(Default)]
pub(crate) struct Jumps {
    before: Option<[oag_core::math::Vec3; MAX_SHIPS]>,
    pub(crate) own: Vec<f32>,
    pub(crate) others: Vec<f32>,
}

impl Jumps {
    pub(crate) fn frame(&mut self, race: &Race, seat: usize) {
        let ships = &race.core.sim.world.ships;
        let drawn: [_; MAX_SHIPS] = std::array::from_fn(|slot| {
            ships[slot].physics.body.position + race.correction_offset_of(slot)
        });
        if let Some(before) = self.before {
            for slot in 0..usize::from(race.core.sim.world.ship_count) {
                let carried = ships[slot].physics.body.linear_velocity * (1.0 / 60.0);
                let jump = (drawn[slot] - before[slot] - carried).length();
                if slot == seat {
                    self.own.push(jump);
                } else {
                    self.others.push(jump);
                }
            }
        }
        self.before = Some(drawn);
    }

    /// The median, the 99th percentile and the largest, and how many are over one unit.
    pub(crate) fn told(mut jumps: Vec<f32>) -> String {
        jumps.sort_by(f32::total_cmp);
        let at = |share: f32| jumps[((jumps.len() - 1) as f32 * share) as usize];
        format!(
            "median {:.3} p99 {:.3} largest {:.2}, {} of {} over 1 unit, {:.2} over 2 units a craft \
             and minute",
            at(0.5),
            at(0.99),
            at(1.0),
            jumps.iter().filter(|&&j| j > 1.0).count(),
            jumps.len(),
            jumps.iter().filter(|&&j| j > 2.0).count() as f32 * 3600.0 / jumps.len() as f32
        )
    }
}

struct Ran {
    /// States sent to the 2.00 client, then to the 1.04 client.
    states_sent: [usize; 2],
    follows: [bool; 2],
    totals: [Stats; 2],
    jumps: [Jumps; 2],
    ticks: u32,
    finished: bool,
}

/// The 2.00 copy serves, one client on each pressing flies it on the Autopilot's driver, and
/// each client's confirmed race is the server's at every tick it is compared.
fn race_both(params: &RaceParams, one_way_ms: u64, cap: u32) -> Option<Ran> {
    let [new, old] = pressings()?;
    let clock = Clock::default();
    let pace = Pace::Virtual(clock.clone(), Duration::from_micros(16_667));
    let load = |source: &str| {
        oag_net::race::load(params, source)
            .unwrap_or_else(|e| panic!("{source}: {e:#}"))
            .0
    };
    let mut host = Host::new(load(&new), params.clone());
    let mut sent = Vec::new();
    let mut clients: Vec<(Client, Box<Race>, Pilot)> = [("new", &new), ("old", &old)]
        .into_iter()
        .map(|(name, source)| {
            let race = load(source);
            let (joiner, server) = Loopback::pair();
            let states = Arc::new(AtomicUsize::new(0));
            sent.push(states.clone());
            host.join(Box::new(Counting {
                inner: Box::new(server),
                states,
            }));
            let conditions = Conditions {
                one_way: web_time::Duration::from_millis(one_way_ms),
                ..Conditions::default()
            };
            let link = Shim::with_clock(joiner, conditions, clock.clone());
            let pilot: Pilot = Box::new(|client, race| client.bot_input(race));
            (Client::connect(Box::new(link), name), race, pilot)
        })
        .collect();
    ready_all(&mut host, &mut clients, &pace);
    host.start(0);
    let follows = [clients[0].0.follows(), clients[1].0.follows()];
    let server = RefCell::new(BTreeMap::new());
    let mut totals = [Stats::default(); 2];
    let mut jumps: [Jumps; 2] = Default::default();
    while !host.finished() && host.tick_number() < cap {
        host.poll();
        host.tick();
        let sim = &host.race().core.sim;
        server.borrow_mut().insert(sim.world.tick, seen(sim));
        for (at, (client, race, pilot)) in clients.iter_mut().enumerate() {
            let own = pilot(client, race);
            client.step(race, &own);
            let s = client.take_stats();
            totals[at].states_adopted += s.states_adopted;
            totals[at].hash_mismatches += s.hash_mismatches;
            totals[at].corrections += s.corrections;
            totals[at].largest_error = totals[at].largest_error.max(s.largest_error);
            totals[at].own_pop_max = totals[at].own_pop_max.max(s.own_pop_max);
            let confirmed = client.confirmed().expect("ready");
            if let Some(there) = server.borrow().get(&confirmed.world.tick) {
                assert!(
                    &seen(confirmed) == there,
                    "{} at tick {}: client {at}'s confirmed race is not the server's",
                    params.track,
                    confirmed.world.tick
                );
            }
            jumps[at].frame(race, at);
        }
        clock.advance(web_time::Duration::from_micros(16_667));
    }
    Some(Ran {
        states_sent: [
            sent[0].load(Ordering::Relaxed),
            sent[1].load(Ordering::Relaxed),
        ],
        follows,
        totals,
        jumps,
        ticks: host.tick_number(),
        finished: host.finished(),
    })
}

/// Both players finish `track` together: the 1.04 one takes the server's state, the 2.00 one
/// is sent none of it.
fn the_other_pressing_finishes(track: &str) -> Option<Ran> {
    let ran = race_both(&params(track), 30, 36_000)?;
    assert!(ran.finished, "nobody finished in {} ticks", ran.ticks);
    assert_eq!(ran.follows, [false, true]);
    assert_eq!(ran.states_sent[0], 0, "an equal copy is sent no state");
    assert!(ran.states_sent[1] > 0, "the other copy is sent the state");
    assert_eq!(
        ran.totals.map(|t| t.hash_mismatches),
        [0, 0],
        "no mismatch counted, so nothing to report a host for"
    );
    Some(ran)
}

#[test]
#[ignore = "needs data/images"]
fn both_pressings_finish_modesto_heights_together() {
    the_other_pressing_finishes(MODESTO);
}

#[test]
#[ignore = "needs data/images"]
fn both_pressings_finish_blue_ridge_together() {
    the_other_pressing_finishes(BLUE_RIDGE);
}

#[test]
#[ignore = "needs data/images"]
fn both_pressings_finish_sebenco_climb_together() {
    let Some(ran) = the_other_pressing_finishes(SEBENCO) else {
        return;
    };
    // The road differs most here, so the follower's opponents are corrected all race: they
    // glide, none of them jumps.
    let jumped = ran.jumps[1]
        .others
        .iter()
        .filter(|&&jump| jump > 2.0)
        .count();
    assert_eq!(jumped, 0, "an opponent jumped on the follower's screen");
}

/// Zone flies the disc's own Zone circuits whatever the track asked for, and the two pressings
/// read all four alike, so a Zone race has no follower.
#[test]
#[ignore = "needs data/images"]
fn a_zone_race_of_a_circuit_that_differs_sends_no_state() {
    let zone = RaceParams {
        mode: "zone".into(),
        opponents: false,
        weapons: false,
        ..params(MODESTO)
    };
    let Some(ran) = race_both(&zone, 30, 1_800) else {
        return;
    };
    assert_eq!(ran.follows, [false, false]);
    assert_eq!(ran.states_sent, [0, 0]);
    assert_eq!(ran.totals.map(|t| t.hash_mismatches), [0, 0]);
}

/// Four circuits' files differ between the pressings and race alike: those stay on the path
/// every one-title room takes.
#[test]
#[ignore = "needs data/images"]
fn a_circuit_the_pressings_read_alike_sends_no_state() {
    let Some(ran) = race_both(&params(VINETA), 30, 1_800) else {
        return;
    };
    assert_eq!(ran.follows, [false, false]);
    assert_eq!(ran.states_sent, [0, 0]);
    assert_eq!(ran.totals.map(|t| t.hash_mismatches), [0, 0]);
}

/// The sent state carries none of a module's own, so a race with mods refuses the other
/// pressing in the words a lobby already has for it.
#[test]
#[ignore = "needs data/images"]
fn a_race_with_mods_refuses_the_other_pressing() {
    let Some([new, old]) = pressings() else {
        return;
    };
    let plain = params(SEBENCO);
    let mut modded = plain.clone();
    modded.mods = vec![oag_replay::RaceMod {
        id: "example.mod".into(),
        ..Default::default()
    }];
    let (race, _) = oag_net::race::load(&plain, &new).expect("loads");
    let mut host = Host::new(race, modded);
    let (joiner, server) = Loopback::pair();
    host.join(Box::new(server));
    let mut client = Client::connect(Box::new(joiner), "old");
    while client.poll_welcome().expect("welcomed").is_none() {
        host.poll();
    }
    let (mut race, _) = oag_net::race::load(&plain, &old).expect("loads");
    let refused = client.ready(&mut race).expect_err("refused").to_string();
    assert_eq!(refused, oag_net::sentences::PRESSING_HOST);
}

/// Prints what each client draws jumping, a craft a frame, on Sebenco Climb: the 1.04 client
/// follows the server, the 2.00 client beside it is the control. `OAG_SWEEP=1`.
#[test]
#[ignore = "a measurement; OAG_SWEEP=1"]
fn measure_what_a_follower_sees_jump() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    for round_trip in [60, 150] {
        let Some(ran) = race_both(&params(SEBENCO), round_trip / 2, 36_000) else {
            return;
        };
        for (at, (name, jumps)) in ["2.00 (same copy)", "1.04 (follows)"]
            .iter()
            .zip(ran.jumps)
            .enumerate()
        {
            println!(
                "{round_trip} ms, {name}: corrections {}, largest error {:.2}, own pop max {:.2}\n   own craft {}\n   others    {}",
                ran.totals[at].corrections,
                ran.totals[at].largest_error,
                ran.totals[at].own_pop_max,
                Jumps::told(jumps.own),
                Jumps::told(jumps.others),
            );
        }
    }
}
