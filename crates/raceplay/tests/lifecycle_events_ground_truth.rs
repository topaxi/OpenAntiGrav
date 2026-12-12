//! The lifecycle events of a module on a real race: a full Pulse grid on 16_Track, one lap,
//! every craft flown by the driver. After every tick the engine's own facts (a lap gained, a
//! finish, a craft that left the racing state, a put-back) are read from the world and the
//! module's call of the next tick must have been handed exactly those events, for every slot;
//! the race going is told on the tick that releases the thrust.
//!
//! **`#[ignore]`d and never run in CI**: it needs `data/images/pulse-psp-usa.chd` and the
//! `extensions` feature:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --features extensions \
//!     --run-ignored only -E 'test(/lifecycle_events_ground_truth::/)'
//! ```
#![cfg(feature = "extensions")]

use std::sync::Arc;

use oag_ext_abi::{EVENT_COUNT_AT, EVENT_LEN, EVENTS_AT, STATE_AT, TICK_AT};
use oag_gameplay::PlayerInputs;
use oag_physics::CraftState;
use oag_raceplay as race;

const KINDS: usize = 18;
const START: usize = 13;
const LAP: usize = 14;
const FINISH: usize = 15;
const DESTROYED: usize = 16;
const PUT_BACK: usize = 17;

/// Per call: `[tick u32][per kind: mask of slots u32, last index u32]`, cleared at each call.
fn probe() -> race::extensions::Source {
    let io = 1024;
    let state = io + STATE_AT;
    let wasm = wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {word})
            (func (export "oag_io") (result i32) i32.const {io})
            (func (export "tick") (result i32)
                (local $i i32) (local $n i32) (local $rec i32) (local $kind i32) (local $at i32)
                (local.set $kind (i32.const 0))
                (block $cleared (loop $clear
                    (br_if $cleared (i32.ge_u (local.get $kind) (i32.const {KINDS})))
                    (local.set $at (i32.add (i32.const {state}) (i32.add (i32.const 4) (i32.mul (local.get $kind) (i32.const 8)))))
                    (i32.store (local.get $at) (i32.const 0))
                    (i32.store (i32.add (local.get $at) (i32.const 4)) (i32.const 0))
                    (local.set $kind (i32.add (local.get $kind) (i32.const 1)))
                    (br $clear)))
                (i32.store (i32.const {state}) (i32.load (i32.const {tick})))
                (local.set $n (i32.load (i32.const {count})))
                (local.set $i (i32.const 0))
                (block $done (loop $each
                    (br_if $done (i32.ge_u (local.get $i) (local.get $n)))
                    (local.set $rec (i32.add (i32.const {events}) (i32.mul (local.get $i) (i32.const {EVENT_LEN}))))
                    (local.set $at (i32.add (i32.const {state}) (i32.add (i32.const 4) (i32.mul (i32.load8_u (local.get $rec)) (i32.const 8)))))
                    (i32.store (local.get $at)
                        (i32.or (i32.load (local.get $at))
                            (i32.shl (i32.const 1) (i32.load8_u (i32.add (local.get $rec) (i32.const 1))))))
                    (i32.store (i32.add (local.get $at) (i32.const 4))
                        (i32.load16_u (i32.add (local.get $rec) (i32.const 2))))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br $each)))
                i32.const 0))"#,
        word = oag_ext_abi::ABI_WORD,
        tick = io + TICK_AT,
        count = io + EVENT_COUNT_AT,
        events = io + EVENTS_AT,
    ))
    .unwrap();
    race::extensions::Source {
        mod_id: "test.lifecycle".to_string(),
        version: "1.0.0".to_string(),
        module: "test.wasm".to_string(),
        titles: Vec::new(),
        api: 1,
        memory_pages: 1,
        state_bytes: (4 + 8 * KINDS) as u32,
        drives_ai_pickup: false,
        scope: race::extensions::Scope::Rules,
        read: Arc::new(move || Ok(wasm.clone())),
        strings: Arc::new(|_| Default::default()),
        icons: Vec::new(),
        effects: Vec::new(),
        shaders: Vec::new(),
        sounds: Vec::new(),
        files: Arc::new(|_| Err("no files".into())),
        pickup: None,
        pickup_titles: Vec::new(),
        pickup_odds: Vec::new(),
        options: Default::default(),
        channels: race::extensions::Declared::default(),
    }
}

/// What a call was handed: the observation's tick and per kind the slots told.
fn told(race: &race::Race) -> (u32, [u32; KINDS]) {
    let blob = race
        .core
        .sim
        .extension_state(0)
        .expect("the module's state");
    let word = |at: usize| u32::from_le_bytes(blob[at..at + 4].try_into().unwrap());
    (word(0), std::array::from_fn(|kind| word(4 + 8 * kind)))
}

/// What the world shows of each slot, read after a tick.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Facts {
    lap: u32,
    finished: bool,
    down: bool,
    respawns: u32,
}

fn facts(race: &race::Race) -> [Facts; oag_gameplay::MAX_SHIPS] {
    std::array::from_fn(|slot| {
        let ship = &race.core.sim.world.ships[slot];
        Facts {
            lap: ship.standing.lap,
            finished: ship.standing.finished(),
            down: ship.active && ship.physics.craft_state != CraftState::Racing,
            respawns: race.core.sim.respawns_of(slot),
        }
    })
}

#[test]
#[ignore = "needs a Pulse disc image and --features extensions"]
fn every_event_of_a_real_race_reaches_the_module_in_the_first_call_after_the_engine_decided_it() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let loaded = race::load_sim(&race::Options {
        source: image.display().to_string(),
        track: Some("Data\\Environments\\16_Track\\track.vex".to_string()),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        difficulty: oag_ai::Difficulty::Ace,
        laps_override: Some(1),
        extensions: vec![probe()],
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, race::ViewSetup::headless(), loaded.modules);
    assert!(race.core.sim.is_modded());
    let active: u32 = (0..oag_gameplay::MAX_SHIPS)
        .filter(|&slot| race.core.sim.world.ships[slot].active)
        .fold(0, |mask, slot| mask | 1 << slot);
    let go = oag_race::COUNTDOWN_TICKS - 1;
    let mut before = facts(&race);
    let mut expected = [0_u32; KINDS];
    let mut totals = [0_u32; KINDS];
    let mut ticks = 0;
    while ticks < 9_000
        && !before
            .iter()
            .zip(0..)
            .all(|(f, s)| active & 1 << s == 0 || f.finished)
    {
        // A clean field neither wrecks nor falls off: a craft dropped under the circuit is
        // rescued by the race's own rule, and one set exploding goes through its own states.
        if ticks == 700 {
            race.core.sim.world.ships[3].physics.body.position.y -= 400.0;
        }
        if ticks == 900 {
            race.core.sim.world.ships[5].physics.craft_state = CraftState::Destroyed;
        }
        race.tick(&PlayerInputs::none());
        let (tick, got) = told(&race);
        // The call of this tick is handed what the previous tick decided, and the start.
        let mut want = expected;
        want[START] = if u64::from(tick) == go { active } else { 0 };
        // The engine's other events (pads, walls, hits) are not this test's.
        assert_eq!(
            got[START..],
            want[START..],
            "tick {ticks} (observation tick {tick})"
        );
        for kind in START..KINDS {
            totals[kind] += got[kind].count_ones();
        }
        let after = facts(&race);
        expected = [0; KINDS];
        for slot in 0..oag_gameplay::MAX_SHIPS {
            let (was, now) = (before[slot], after[slot]);
            let bit = 1 << slot;
            if now.lap > was.lap {
                expected[LAP] |= bit;
            }
            if now.finished && !was.finished {
                expected[FINISH] |= bit;
            }
            if now.down && !was.down {
                expected[DESTROYED] |= bit;
            }
            if now.respawns > was.respawns {
                expected[PUT_BACK] |= bit;
            }
        }
        before = after;
        ticks += 1;
    }
    println!("{ticks} ticks, events told per kind: {totals:?}");
    assert_eq!(
        totals[START],
        active.count_ones(),
        "every craft was told the race went"
    );
    assert!(totals[LAP] >= 1, "laps were told: {totals:?}");
    assert!(
        totals[FINISH] >= 1,
        "a craft finished the one lap: {totals:?}"
    );
}
