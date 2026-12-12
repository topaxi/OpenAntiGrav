//! A module is told when the race goes and when a craft completes a lap, finishes, is
//! destroyed or is put back, with the craft's slot, in the first call after the race decided
//! it (`docs/architecture/wasm-extensions/hooks.md`, "Lifecycle events"); the pending ones
//! travel with a snapshot and a rollback delivers them again on the same ticks.

use oag_ext_abi::{EVENT_LEN, EVENTS_AT, STATE_AT, TICK_AT};
use oag_gameplay::PlayerInputs;
use oag_physics::CraftState;

use super::SEED;
use super::extensions::grid_seeded;
use super::extensions::on::{module, prepared};
use crate::Race;
use crate::extensions::Source;

/// The kinds of `oag_ext_abi::Event` this file reads.
const START: usize = 13;
const LAP: usize = 14;
const FINISH: usize = 15;
const DESTROYED: usize = 16;
const PUT_BACK: usize = 17;
const KINDS: usize = 18;

/// What one call was handed: the observation's tick, and per event kind the slots told (one
/// bit each) and the index of the last record of that kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Told {
    tick: u32,
    slots: [u32; KINDS],
    index: [u32; KINDS],
}

/// Writes the call's tick, then for every event of the call ORs the slot into its kind's mask
/// and keeps its index: `[tick u32][per kind: mask u32, index u32]`, cleared at every call.
fn probe(id: &str) -> Source {
    let io = 1024;
    let state = io + STATE_AT;
    let mut source = module(
        id,
        &format!(
            r#"(local $i i32) (local $n i32) (local $rec i32) (local $kind i32)
            (local.set $kind (i32.const 0))
            (block $cleared (loop $clear
                (br_if $cleared (i32.ge_u (local.get $kind) (i32.const {KINDS})))
                (i32.store (i32.add (i32.const {state}) (i32.add (i32.const 4) (i32.mul (local.get $kind) (i32.const 8)))) (i32.const 0))
                (i32.store (i32.add (i32.const {state}) (i32.add (i32.const 8) (i32.mul (local.get $kind) (i32.const 8)))) (i32.const 0))
                (local.set $kind (i32.add (local.get $kind) (i32.const 1)))
                (br $clear)))
            (i32.store (i32.const {state}) (i32.load (i32.const {tick})))
            (local.set $n (i32.load (i32.const {count})))
            (local.set $i (i32.const 0))
            (block $done (loop $each
                (br_if $done (i32.ge_u (local.get $i) (local.get $n)))
                (local.set $rec (i32.add (i32.const {events}) (i32.mul (local.get $i) (i32.const {EVENT_LEN}))))
                (local.set $kind (i32.load8_u (local.get $rec)))
                (i32.store
                    (i32.add (i32.const {state}) (i32.add (i32.const 4) (i32.mul (local.get $kind) (i32.const 8))))
                    (i32.or
                        (i32.load (i32.add (i32.const {state}) (i32.add (i32.const 4) (i32.mul (local.get $kind) (i32.const 8)))))
                        (i32.shl (i32.const 1) (i32.load8_u (i32.add (local.get $rec) (i32.const 1))))))
                (i32.store
                    (i32.add (i32.const {state}) (i32.add (i32.const 8) (i32.mul (local.get $kind) (i32.const 8))))
                    (i32.load16_u (i32.add (local.get $rec) (i32.const 2))))
                (local.set $i (i32.add (local.get $i) (i32.const 1)))
                (br $each)))
            i32.const 0"#,
            tick = io + TICK_AT,
            count = io + oag_ext_abi::EVENT_COUNT_AT,
            events = io + EVENTS_AT,
        ),
    );
    source.state_bytes = (4 + 8 * KINDS) as u32;
    source
}

fn told(race: &Race) -> Told {
    let blob = race.core.sim.extensions.blob_for_tests(0);
    let word = |at: usize| u32::from_le_bytes(blob[at..at + 4].try_into().unwrap());
    let mut told = Told {
        tick: word(0),
        ..Told::default()
    };
    for kind in 0..KINDS {
        told.slots[kind] = word(4 + 8 * kind);
        told.index[kind] = word(8 + 8 * kind);
    }
    told
}

fn race_with_probe() -> Race {
    grid_seeded(
        prepared(&[probe("test.life")]),
        crate::tests::fixture_view(),
        SEED,
    )
}

/// Ticks once and says what the call of that tick was handed, with the world's tick as the
/// call saw it.
fn step(race: &mut Race) -> Told {
    race.tick_sim_only(&PlayerInputs::none());
    told(race)
}

fn any_of(told: &Told, kind: usize) -> bool {
    told.slots[kind] != 0
}

#[test]
fn the_race_going_is_told_once_to_every_craft_on_the_tick_its_thrust_is_released() {
    let mut race = race_with_probe();
    let go = oag_race::COUNTDOWN_TICKS - 1;
    let active = (0..oag_gameplay::MAX_SHIPS)
        .filter(|&slot| race.core.sim.world.ships[slot].active)
        .fold(0_u32, |mask, slot| mask | 1 << slot);
    assert_ne!(active, 0);
    let mut starts = Vec::new();
    for _ in 0..go + 40 {
        let told = step(&mut race);
        if any_of(&told, START) {
            starts.push((u64::from(told.tick), told.slots[START]));
        }
    }
    assert_eq!(
        starts,
        [(go, active)],
        "one start, every craft, on the tick"
    );
}

#[test]
fn a_craft_put_back_is_told_in_the_first_call_after_it() {
    let mut race = race_with_probe();
    for _ in 0..30 {
        assert!(!any_of(&step(&mut race), PUT_BACK));
    }
    race.respawn(1, Some(0));
    let after = step(&mut race);
    assert_eq!(after.slots[PUT_BACK], 1 << 1, "slot 1, on the next call");
    assert!(!any_of(&step(&mut race), PUT_BACK), "told once");
}

#[test]
fn a_craft_that_leaves_the_racing_state_is_told_destroyed_once() {
    let mut race = race_with_probe();
    for _ in 0..30 {
        assert!(!any_of(&step(&mut race), DESTROYED));
    }
    race.core.sim.world.ships[2].physics.craft_state = CraftState::Destroyed;
    let after = step(&mut race);
    assert_eq!(
        after.slots[DESTROYED], 0,
        "decided this tick, told at the next call"
    );
    let next = step(&mut race);
    assert_eq!(next.slots[DESTROYED], 1 << 2);
    race.core.sim.world.ships[2].physics.craft_state = CraftState::Eliminated;
    for _ in 0..5 {
        assert!(
            !any_of(&step(&mut race), DESTROYED),
            "the wreck is not told again"
        );
    }
}

/// Puts slot 1 a step short of the line with the gate open and its standing on lap `lap`, so the
/// next tick's standings count the crossing by their own rule.
fn at_the_line(race: &mut Race, lap: u32) {
    let course = race
        .core
        .sim
        .course
        .clone()
        .expect("the fixture has a ring");
    let last = course.len() - 1;
    let ship = &mut race.core.sim.world.ships[1];
    ship.standing.lap = lap;
    ship.standing.gate = oag_race::LapGate::Ready;
    ship.standing.progress = Some(course.length() * 0.95);
    ship.standing.course_index = u32::try_from(last).ok();
    ship.physics.body.position = course.position(0).unwrap();
}

#[test]
fn a_lap_is_told_in_the_first_call_after_the_standings_complete_it() {
    let mut race = race_with_probe();
    let target = race.core.sim.world.laps_target().expect("a race with laps");
    assert!(target >= 2);
    for _ in 0..40 {
        assert!(!any_of(&step(&mut race), LAP), "no lap before the line");
    }
    at_the_line(&mut race, 1);
    let lap = race.core.sim.world.ships[1].standing.lap;
    let decided = step(&mut race);
    assert_eq!(
        race.core.sim.world.ships[1].standing.lap,
        lap + 1,
        "the standings counted it"
    );
    assert!(!any_of(&decided, LAP), "decided after this tick's call");
    let next = step(&mut race);
    assert_eq!(next.slots[LAP], 1 << 1, "slot 1, in the first call after");
    assert_eq!(next.index[LAP], 1, "the lap it completed");
    assert!(!any_of(&step(&mut race), LAP), "told once");
    assert_eq!(next.slots[FINISH], 0, "lap 1 of {target} is no finish");
}

#[test]
fn a_finish_is_told_once_in_the_first_call_after_the_standings_finish_the_craft() {
    let mut race = race_with_probe();
    let target = race.core.sim.world.laps_target().expect("a race with laps");
    for _ in 0..40 {
        step(&mut race);
    }
    at_the_line(&mut race, target);
    let decided = step(&mut race);
    assert!(
        race.core.sim.world.ships[1].standing.finished(),
        "the standings finished it"
    );
    assert!(!any_of(&decided, FINISH), "decided after this tick's call");
    let next = step(&mut race);
    assert_eq!(next.slots[FINISH], 1 << 1);
    assert_eq!(
        next.index[FINISH],
        u32::from(race.core.places()[1]),
        "its place"
    );
    assert_eq!(next.slots[LAP], 1 << 1, "its last lap too");
    for _ in 0..5 {
        assert!(!any_of(&step(&mut race), FINISH), "a finish is told once");
    }
}

/// Every tick's call and the state hash after it.
fn run(race: &mut Race, ticks: usize) -> Vec<(Told, u64)> {
    (0..ticks)
        .map(|_| {
            let told = step(race);
            (told, race.core.sim.state_hash())
        })
        .collect()
}

#[test]
fn a_rollback_to_a_snapshot_taken_before_the_delivery_delivers_the_same_events_on_the_same_ticks() {
    let mut race = race_with_probe();
    run(&mut race, 20);
    at_the_line(&mut race, 1);
    step(&mut race);
    race.core.sim.extensions.put_back(3);
    race.core.sim.world.ships[2].physics.craft_state = CraftState::Destroyed;
    let snapshot = race.snapshot_sim();
    let straight = run(&mut race, 6);
    assert!(
        straight.iter().any(|(told, _)| any_of(told, LAP))
            && straight.iter().any(|(told, _)| any_of(told, PUT_BACK))
            && straight.iter().any(|(told, _)| any_of(told, DESTROYED)),
        "the snapshot was taken with a lap, a put-back and a destruction on their way"
    );
    race.restore_sim(&snapshot);
    assert_eq!(
        run(&mut race, 6),
        straight,
        "events and hash after the rollback"
    );
}

#[test]
fn what_is_pending_for_the_next_call_is_in_the_race_hash() {
    let mut told = race_with_probe();
    let mut quiet = race_with_probe();
    run(&mut told, 10);
    run(&mut quiet, 10);
    assert_eq!(told.core.sim.state_hash(), quiet.core.sim.state_hash());
    told.core.sim.extensions.put_back(1);
    assert_ne!(told.core.sim.state_hash(), quiet.core.sim.state_hash());
    quiet.core.sim.extensions.lap_completed(2, 4);
    assert_ne!(
        quiet.core.sim.state_hash(),
        race_with_probe().core.sim.state_hash(),
    );
}

#[test]
fn a_race_without_a_module_raises_and_hashes_nothing_of_it() {
    let mut vanilla = grid_seeded(
        crate::extensions::Prepared::default(),
        crate::tests::fixture_view(),
        SEED,
    );
    let before = vanilla.core.sim.state_hash();
    vanilla.core.sim.extensions.put_back(1);
    vanilla.core.sim.extensions.wreck_sweep(0b10);
    assert_eq!(vanilla.core.sim.state_hash(), before);
}
