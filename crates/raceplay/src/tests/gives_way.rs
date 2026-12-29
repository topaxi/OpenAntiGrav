//! A gate that opens by itself once somebody has waited long enough, and who is wrecked by one
//! (`docs/physics/moving-collision.md`, "In a race").

use oag_gameplay::{Controller, PlayerInputs};
use oag_physics::CraftState;
use oag_physics::collide::moving::{Run, Way};
use oag_trackfile::art::motion::{Back, Repeat};
use oag_trackfile::moving::Trapped;

use super::movers::{AT, gated, run, start, trigger};
use super::*;
use crate::respawn::RespawnCause;

/// A gate that is shut until somebody sends `open`, or until it gives way after `seconds`. Its box
/// is out of everybody's way.
fn shut_gate(seconds: f32) -> oag_trackfile::Track {
    let mut track = gated(&[(0.0, 0.0), (2.0, 1.0)], Repeat::Clamp);
    trigger(&mut track, AT - 8);
    track.triggers[0].to_world[13] = 500.0;
    track.movers[0].back = Some(Back {
        on: format!("{}/shut", track.id),
        value: None,
        gives_way: seconds,
    });
    track
}

fn gate(race: &Race) -> Run {
    race.core.sim.movers.runs()[0]
}

/// Runs until the gate is told to move, for at most `seconds`: the tick it was, and how long the
/// craft that waited longest had stood the tick before.
fn until_it_opens(race: &mut Race, seconds: u64) -> Option<(u64, u32)> {
    for _ in 0..seconds * 60 {
        let stood = race.core.sim.stalled_ticks;
        run(race, 1);
        if let Some(since) = gate(race).since() {
            return Some((since, stood.into_iter().max().expect("slots")));
        }
    }
    None
}

/// A person's craft at rest `before` units short of the gate, alone, after the lights.
fn waiting_alone(track: oag_trackfile::Track, before: f32) -> Race {
    let point = track.ai.paths[0].points[AT];
    let mut race = start(track, 1);
    race.core.sim.set_autopilot(false);
    race.core.sim.world.controllers[0] = Controller::Local;
    run(&mut race, 300);
    let body = &mut race.core.sim.world.ships[0].physics.body;
    body.position = Vec3::from(point.pos) - Vec3::from(point.tangent) * before + Vec3::Y * 4.0;
    body.linear_velocity = Vec3::ZERO;
    race
}

/// Opponents wait as long as the author says, no less, and then drive on without being put back.
#[test]
fn a_gate_opens_for_opponents_that_have_waited_as_long_as_it_says() {
    for (seconds, ticks) in [(Back::GIVES_WAY, 900), (30.0, 1800)] {
        let mut race = start(shut_gate(seconds), 3);
        // Nobody but the two opponents counts.
        race.core.sim.world.controllers[0] = Controller::Away;
        let (_, stood) = until_it_opens(&mut race, 80).expect("it gave way");
        assert_eq!(stood + 1, ticks);
        let sim = &race.core.sim;
        assert_eq!(sim.stalled_ticks, [0; 8], "somebody still counts as stuck");
        let before = [1, 2].map(|slot| sim.respawns_of(slot));
        assert_eq!(gate(&race).way(), Way::On);
        run(&mut race, 20 * 60);
        for slot in 1..3 {
            let respawns = race.core.sim.respawns_of(slot);
            assert_eq!(respawns, before[slot - 1], "{slot} at {seconds} s");
            let speed = race.core.sim.world.ships[slot].physics.body.linear_velocity;
            assert!(speed.length() > 40.0, "{slot} stands");
        }
    }
}

/// One that never gives way stays shut, and the field is put back after 20 seconds as at any gate.
#[test]
fn a_gate_that_never_gives_way_stays_shut() {
    let mut race = start(shut_gate(0.0), 3);
    assert_eq!(until_it_opens(&mut race, 45), None);
    let cause = race.core.sim.last_respawn_cause[2];
    assert_eq!(cause, Some(RespawnCause::Stalled));
}

/// A person with nobody else on the road gets it opened too: at rest or circling, but not from
/// far away, and not for one that has left in between.
#[test]
fn a_gate_opens_for_a_person_alone() {
    let mut race = waiting_alone(shut_gate(15.0), 60.0);
    let from = race.core.sim.world.tick;
    let (since, _) = until_it_opens(&mut race, 20).expect("it gave way");
    assert!((895..=905).contains(&(since - from)), "{}", since - from);

    let mut far = waiting_alone(shut_gate(15.0), 200.0);
    assert_eq!(until_it_opens(&mut far, 20), None, "from far away");

    let mut left = waiting_alone(shut_gate(15.0), 60.0);
    run(&mut left, 600);
    let here = left.core.sim.world.ships[0].physics.body.position;
    let away = left.core.sim.spline.position(0).expect("a line");
    left.core.sim.world.ships[0].physics.body.position = away;
    run(&mut left, 2);
    left.core.sim.world.ships[0].physics.body.position = here;
    assert_eq!(until_it_opens(&mut left, 14), None, "it counts anew");
}

/// Every craft of a full field sends the same order within seconds: the first moves the gate, and
/// the rest ask for what it does already.
#[test]
fn eight_orders_in_a_row_are_one() {
    let mut track = shut_gate(15.0);
    track.triggers[0].to_world[13] -= 500.0;
    let channel = oag_ext_abi::channel_key(track.movers[0].on.as_deref().expect("an order"));
    let mut race = start(track, 8);
    let (since, _) = until_it_opens(&mut race, 30).expect("somebody got there");
    let mut heard = std::collections::BTreeSet::new();
    for _ in 0..600 {
        run(&mut race, 1);
        heard.extend(race.core.sim.extensions.last_fired(channel, None));
        assert_eq!(gate(&race).since(), Some(since));
    }
    assert!(heard.len() >= 6, "{heard:?}");
    assert_eq!(gate(&race).way(), Way::On);
}

/// One that was shut behind its author's order, at the end of its animation, goes back.
#[test]
fn a_gate_that_was_shut_by_an_order_goes_back() {
    let mut track = shut_gate(15.0);
    let part = &mut track.movers[0].parts[0];
    let (open, shut) = (part.moves[1].1, part.moves[0].1);
    part.moves = vec![(0.0, open), (2.0, shut)];
    part.translation = open;
    let mut race = waiting_alone(track, 60.0);
    let tick = race.core.sim.world.tick;
    race.core.sim.adopt_runs(vec![Run::started(tick - 200)]);
    for _ in 0..910 {
        run(&mut race, 1);
    }
    assert_eq!(gate(&race).way(), Way::Back);
}

/// The tick it opens in is the same after a rewind to the middle of the wait, and after a server's
/// state taken there.
#[test]
fn a_gate_gives_way_on_the_same_tick_in_every_copy_of_the_race() {
    let mut race = waiting_alone(shut_gate(15.0), 60.0);
    run(&mut race, 500);
    let middle = race.snapshot_sim();
    let state = race.core.sim.server_state();
    run(&mut race, 600);
    let (opened, straight) = (gate(&race).since(), race.core.sim.state_hash());
    assert!(opened.is_some(), "it never gave way");

    race.restore_sim(&middle);
    run(&mut race, 600);
    assert_eq!(race.core.sim.state_hash(), straight, "after a rewind");

    race.restore_sim(&middle);
    let sim = &mut race.core.sim;
    sim.adopt_server_state(&state).expect("its own tick");
    run(&mut race, 600);
    assert_eq!(gate(&race).since(), opened);
    assert_eq!(race.core.sim.state_hash(), straight, "after a correction");
}

/// Four craft in the gate's way, slots 0 to 3 flown by `drivers`, as it shuts on all of them: how
/// many of them it wrecked.
fn wrecked(drivers: [Controller; 4]) -> [bool; 4] {
    let mut track = gated(
        &[(0.0, 1.0), (8.0, 1.0), (8.6, 0.0), (12.0, 0.0), (14.0, 1.0)],
        Repeat::Loop,
    );
    track.trapped = Trapped::Destroyed;
    let point = track.ai.paths[0].points[AT];
    let lateral = Vec3::from(point.lateral);
    let mut race = start(track, 4);
    run(&mut race, 460);
    race.core.sim.set_autopilot(false);
    for (slot, driver) in drivers.into_iter().enumerate() {
        race.core.sim.world.controllers[slot] = driver;
    }
    let mut wrecked = [false; 4];
    for _ in 0..100 {
        for slot in 0..4 {
            let physics = &mut race.core.sim.world.ships[slot].physics;
            wrecked[slot] |= physics.craft_state != CraftState::Racing;
            let caught = race.core.sim.last_respawn_cause[slot] == Some(RespawnCause::Caught);
            if !wrecked[slot] && !caught {
                // Held against the wall the gate runs up to, one over the other.
                let body = &mut race.core.sim.world.ships[slot].physics.body;
                body.position =
                    Vec3::from(point.pos) - lateral * 15.0 + Vec3::Y * (4.0 + 0.5 * slot as f32);
                body.linear_velocity = Vec3::ZERO;
            }
        }
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
    }
    wrecked
}

/// Half the field at most is lost to a gate, as far as opponents go; a person always gets what the
/// author wrote, whichever machine they sit at.
#[test]
fn a_gate_wrecks_no_more_than_half_a_field_of_opponents() {
    use Controller::{Ai, Local, Remote};
    let ai = wrecked([Ai; 4]);
    assert_eq!(ai.iter().filter(|&&lost| lost).count(), 2, "{ai:?}");
    assert_eq!(wrecked([Local; 4]), [true; 4]);
    assert_eq!(wrecked([Remote; 4]), [true; 4]);
}
