//! When a race with a person away is over. Two craft, so that the other person counts.

use oag_raceplay::{Race, SimSetup};

use super::*;
use crate::client::Client;
use crate::link::{Cutter, Loopback};

fn two_craft(params: &RaceParams) -> Box<Race> {
    let mut race = Box::new(Race::start(
        SimSetup::headless(oag_race::Mode::SingleRace, 7),
        oag_raceplay::ViewSetup::headless(),
        oag_raceplay::extensions::Prepared::default(),
    ));
    crate::race::prepare(&mut race, params).expect("prepares");
    let world = &mut race.core.sim.world;
    world.ship_count = 2;
    world.ships[1] = world.ships[0];
    race
}

struct Room {
    host: Host,
    clients: Vec<Client>,
    cutters: Vec<Cutter>,
}

impl Room {
    /// Ann in seat 0 and Bob in seat 1, seated by token when `tokens`.
    fn racing(tokens: bool) -> Self {
        let mut room = Self::loading(tokens);
        room.host.start(0);
        room
    }

    /// Both seated and welcomed, neither ready.
    fn loading(tokens: bool) -> Self {
        let params = RaceParams {
            mode: "single_race".into(),
            difficulty: "elite".into(),
            scheme: "veteran".into(),
            people: 2,
            ..RaceParams::default()
        };
        let mut host = Host::new(two_craft(&params), params);
        if tokens {
            host.expect_seats(vec![("ann".into(), "a".into()), ("bob".into(), "b".into())]);
        }
        let mut clients = Vec::new();
        let mut cutters = Vec::new();
        for (name, token) in [("ann", "a"), ("bob", "b")] {
            let (server_end, client_end) = Loopback::pair();
            cutters.push(server_end.cutter());
            host.join(Box::new(server_end));
            clients.push(Client::connect_seat(Box::new(client_end), name, "", token));
        }
        host.poll();
        Self {
            host,
            clients,
            cutters,
        }
    }

    fn finish(&mut self, slot: usize) {
        let world = &mut self.host.race.core.sim.world;
        world.race[slot].finished = true;
        world.ships[slot].standing.finish_tick = Some(world.tick);
    }

    fn step(&mut self) {
        self.host.poll();
        self.host.tick();
    }

    /// `slot`'s absence has lasted the whole grace.
    fn grace_runs_out(&mut self, slot: usize) {
        let seat = self.host.seats[slot].as_mut().expect("seated");
        seat.left_at = Instant::now().checked_sub(SEAT_GRACE);
    }

    /// Bob dials again with his seat token.
    fn bob_returns(&mut self) {
        let (server_end, client_end) = Loopback::pair();
        self.host.join(Box::new(server_end));
        self.clients[1].reconnect(Box::new(client_end), "bob", "", "b");
        self.host.poll();
    }
}

#[test]
fn a_finisher_does_not_end_the_race_for_a_person_whose_link_blipped() {
    let mut room = Room::racing(true);
    room.finish(0);
    room.step();
    assert!(!room.host.finished(), "bob is still racing");
    room.cutters[1].cut();
    room.step();
    assert!(
        room.host.race.core.sim.finished(),
        "ann is all who is flown"
    );
    assert!(!room.host.finished(), "bob may come back");
    assert!(!room.host.deserted());
    room.bob_returns();
    room.step();
    assert!(!room.host.finished(), "bob is back and racing");
    room.finish(1);
    room.step();
    assert!(room.host.finished());
}

#[test]
fn the_grace_running_out_ends_the_race_with_the_absent_person_unfinished() {
    let mut room = Room::racing(true);
    room.finish(0);
    room.cutters[1].cut();
    room.step();
    room.grace_runs_out(1);
    room.step();
    assert!(room.host.finished());
    let board = room.host.board();
    let row = |slot| board.rows.iter().find(|row| row.slot == slot).expect("row");
    assert_eq!(row(0).name, "ann");
    assert!(row(0).finish_ticks.is_some());
    assert_eq!(
        row(1).name,
        "",
        "nobody's craft by the time the board was taken"
    );
    assert_eq!(row(1).finish_ticks, None);
}

#[test]
fn a_person_who_quits_is_not_waited_for() {
    let mut room = Room::racing(true);
    room.finish(0);
    room.step();
    room.clients[1].leave("quit");
    room.step();
    assert!(room.host.finished());
}

/// A link closed by a game whose process was ending, with no goodbye message.
struct Quit(Loopback);

impl Link for Quit {
    fn send_datagram(&mut self, bytes: Vec<u8>) {
        self.0.send_datagram(bytes);
    }
    fn recv_datagram(&mut self) -> Option<Vec<u8>> {
        self.0.recv_datagram()
    }
    fn send_reliable(&mut self, bytes: Vec<u8>) {
        self.0.send_reliable(bytes);
    }
    fn recv_reliable(&mut self) -> Option<Vec<u8>> {
        self.0.recv_reliable()
    }
    fn closed(&self) -> Option<String> {
        self.0.closed()
    }
    fn peer_quit(&self) -> bool {
        self.0.closed().is_some()
    }
    fn max_datagram(&self) -> usize {
        self.0.max_datagram()
    }
}

#[test]
fn a_person_whose_game_closed_is_not_waited_for() {
    let mut room = Room::racing(true);
    room.finish(0);
    room.step();
    let (server_end, _client_end) = Loopback::pair();
    let cutter = server_end.cutter();
    room.host.seats[1].as_mut().expect("seated").link = Box::new(Quit(server_end));
    cutter.cut();
    room.step();
    assert!(room.host.finished());
}

#[test]
fn a_race_everybody_finished_ends_at_once_whoever_is_away() {
    let mut room = Room::racing(true);
    room.finish(0);
    room.finish(1);
    room.cutters[1].cut();
    room.step();
    assert!(room.host.finished());
}

#[test]
fn a_seat_that_cannot_be_taken_back_is_not_waited_for() {
    let mut room = Room::racing(false);
    room.finish(0);
    room.cutters[1].cut();
    room.step();
    assert!(room.host.finished());
}

#[test]
fn nobody_left_at_all_is_deserted_after_the_grace_and_not_finished() {
    let mut room = Room::racing(true);
    room.cutters[0].cut();
    room.cutters[1].cut();
    room.step();
    room.grace_runs_out(0);
    room.grace_runs_out(1);
    assert!(room.host.deserted());
    assert!(!room.host.finished());
}

/// Lost while the race loads: by a dead link the host has seen close, or one it has not.
fn lost_while_loading_and_back(seen: bool) {
    let mut room = Room::loading(true);
    assert!(room.clients[1].poll_welcome().expect("welcomed").is_some());
    if seen {
        room.cutters[1].cut();
        room.host.poll();
    }
    room.bob_returns();
    let welcome = room.clients[1].poll_welcome().expect("not refused");
    let welcome = welcome.expect("welcomed again");
    assert_eq!(welcome.seat, 1);
    assert_eq!(room.host.phase(), Phase::Lobby);
    assert!(!room.host.departed(), "the seat is back");
    assert!(room.clients[0].poll_welcome().expect("welcomed").is_some());
    for client in &mut room.clients {
        client
            .ready(&mut two_craft(&welcome.params))
            .expect("the same start state");
    }
    room.host.poll();
    assert!(room.host.all_ready());
    room.host.start(0);
    room.clients[1].poll();
    assert_eq!(*room.clients[1].phase(), crate::client::Phase::Racing);
}

#[test]
fn a_link_lost_while_the_race_loads_is_taken_back() {
    lost_while_loading_and_back(true);
}

#[test]
fn a_new_link_while_the_race_loads_replaces_one_not_yet_seen_to_be_dead() {
    lost_while_loading_and_back(false);
}

/// A Tournament leg's points of the person who was second on the road and never came back.
fn absent_leg_points(finished_first: bool) -> u8 {
    let mut room = Room::racing(true);
    room.host.params.series = Some(crate::series::Series {
        legs: vec!["a".into(), "b".into()],
        ..crate::series::Series::default()
    });
    room.finish(0);
    if finished_first {
        room.finish(1);
    }
    room.cutters[1].cut();
    room.step();
    let board = room.host.board();
    let row = board.rows.iter().find(|row| row.slot == 1).expect("bob's");
    row.leg_points
}

#[test]
fn a_person_who_is_gone_and_unfinished_scores_nothing_in_the_leg() {
    assert_eq!(absent_leg_points(false), 0);
    assert!(absent_leg_points(true) > 0, "they finished, then dropped");
}

const LIMIT: u32 = 100;

fn steer(x: f32) -> Held {
    Held {
        stick_x: x,
        ..Held::default()
    }
}

impl Room {
    /// `ticks` ticks, `slot`'s input for each what `held` says of its number.
    fn play(&mut self, ticks: u32, slot: usize, held: impl Fn(u32) -> Held) {
        for i in 0..ticks {
            let tick = self.host.tick_number();
            if let Some(seat) = self.host.seats[slot].as_mut() {
                seat.inputs.insert(tick, held(i));
            }
            self.step();
        }
    }
}

#[test]
fn a_race_nobody_touches_is_idle_at_the_limit_and_not_before() {
    let mut room = Room::racing(true);
    // A stick held over, with the noise a resting stick sends.
    let noise = |i: u32| steer(0.5 + if i.is_multiple_of(2) { 0.04 } else { -0.04 });
    room.play(LIMIT - 1, 0, noise);
    assert!(!room.host.idle(LIMIT), "one tick short");
    room.play(1, 0, noise);
    assert!(room.host.idle(LIMIT));
}

#[test]
fn a_person_who_only_steers_is_not_idle() {
    let mut room = Room::racing(true);
    for turn in 0..6 {
        room.play(LIMIT - 10, 1, |_| {
            steer(if turn % 2 == 0 { 0.6 } else { -0.6 })
        });
        assert!(!room.host.idle(LIMIT), "turn {turn}");
    }
}

#[test]
fn a_slow_drift_of_an_axis_adds_up_to_a_change() {
    let mut room = Room::racing(true);
    for step in 0..12u8 {
        room.play(LIMIT / 3, 0, |_| steer(0.06 * f32::from(step)));
        assert!(!room.host.idle(LIMIT), "step {step}");
    }
}

#[test]
fn a_finisher_resting_does_not_make_the_race_idle_while_another_plays() {
    let mut room = Room::racing(true);
    room.finish(0);
    room.play(LIMIT, 1, |_| steer(0.6));
    room.play(LIMIT - 10, 1, |_| steer(-0.6));
    assert!(!room.host.idle(LIMIT));
}

#[test]
fn a_person_still_due_back_holds_the_race_and_returning_starts_the_count_again() {
    let mut room = Room::racing(true);
    room.play(2 * LIMIT, 0, |_| Held::default());
    assert!(room.host.idle(LIMIT));
    room.cutters[1].cut();
    room.step();
    assert!(!room.host.idle(LIMIT), "bob may come back");
    room.bob_returns();
    assert!(!room.host.idle(LIMIT), "bob is back");
    room.play(LIMIT, 0, |_| Held::default());
    assert!(room.host.idle(LIMIT));
}

/// The server runs on from the start whether or not a machine keeps up, so a machine says it is
/// ready only once its first tick has nothing left to compute.
#[test]
fn a_machine_that_is_ready_has_its_speed_plans() {
    let mut room = Room::loading(true);
    let client = &mut room.clients[0];
    let welcome = client.poll_welcome().expect("welcomed").expect("welcome");
    let mut race = two_craft(&welcome.params);
    assert!(!race.core.speed_plans_built(), "nothing to learn");
    client.ready(&mut race).expect("the same start state");
    assert!(race.core.speed_plans_built());
}
