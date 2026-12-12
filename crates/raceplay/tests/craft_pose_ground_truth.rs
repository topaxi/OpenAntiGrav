//! A module's view of every craft's body on a real race: a full Pulse grid on 16_Track, every
//! craft flown by the driver. The module copies the pose section of each call into its state;
//! after every tick that copy must be, bit for bit, what the world held at the end of the
//! previous tick (the call precedes the step it belongs to), for every slot. A rollback to a
//! snapshot delivers the same bytes.
//!
//! **`#[ignore]`d and never run in CI**: it needs `data/images/pulse-psp-usa.chd` and the
//! `extensions` feature:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --features extensions \
//!     --run-ignored only -E 'test(/craft_pose_ground_truth::/)'
//! ```
#![cfg(feature = "extensions")]

use std::sync::Arc;

use oag_ext_abi::{MAX_CRAFTS, POSE_AT, POSE_LEN, Pose, STATE_AT};
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;

const POSES: usize = MAX_CRAFTS * POSE_LEN;

/// Per call: the whole pose section copied into the state blob.
fn probe() -> race::extensions::Source {
    let io = 1024;
    let wasm = wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {word})
            (func (export "oag_io") (result i32) i32.const {io})
            (func (export "tick") (result i32)
                (memory.copy (i32.const {state}) (i32.const {pose}) (i32.const {POSES}))
                i32.const 0))"#,
        word = oag_ext_abi::ABI_WORD,
        state = io + STATE_AT,
        pose = io + POSE_AT,
    ))
    .unwrap();
    race::extensions::Source {
        mod_id: "test.pose".to_string(),
        version: "1.0.0".to_string(),
        module: "test.wasm".to_string(),
        titles: Vec::new(),
        api: 1,
        memory_pages: 1,
        state_bytes: POSES as u32,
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

/// What the module was handed, per slot.
fn told(race: &race::Race) -> Vec<u8> {
    race.core
        .sim
        .extension_state(0)
        .expect("the module's state")
        .to_vec()
}

/// What the world holds of every slot now, as the module should be handed it next.
fn world(race: &race::Race) -> Vec<u8> {
    let mut bytes = vec![0; POSES];
    for (slot, ship) in race.core.sim.world.ships.iter().enumerate() {
        if !ship.active {
            continue;
        }
        let body = &ship.physics.body;
        let pose = Pose {
            position: body.position.to_array(),
            forward: body.forward().to_array(),
            up: body.up().to_array(),
            velocity: body.linear_velocity.to_array(),
        };
        bytes[slot * POSE_LEN..][..POSE_LEN].copy_from_slice(&pose.encode());
    }
    bytes
}

#[test]
#[ignore = "needs a Pulse disc image and --features extensions"]
fn a_modules_view_of_every_craft_is_what_the_world_held_at_the_end_of_the_last_tick() {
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
    let active = (0..oag_gameplay::MAX_SHIPS)
        .filter(|&slot| race.core.sim.world.ships[slot].active)
        .count();
    assert!(active >= 8, "a full grid: {active}");

    let mut expected = world(&race);
    let mut moved = 0;
    let mut turned = 0;
    let mut snapshot = None;
    let mut told_after_snapshot = Vec::new();
    for tick in 0..900 {
        if tick == 700 {
            race.core.sim.world.ships[3].physics.body.position.y -= 400.0;
            expected = world(&race);
        }
        if tick == 600 {
            snapshot = Some(race.snapshot_sim());
        }
        race.tick(&PlayerInputs::none());
        let got = told(&race);
        assert!(
            got == expected,
            "tick {tick}: the module's view differs from the world at the end of the tick before"
        );
        if tick >= 600 {
            told_after_snapshot.push(got.clone());
        }
        let now = world(&race);
        moved += usize::from(now != expected);
        turned += usize::from((0..active).any(|slot| {
            let (a, b) = (
                &now[slot * POSE_LEN..][..POSE_LEN],
                &expected[slot * POSE_LEN..][..POSE_LEN],
            );
            a[12..36] != b[12..36]
        }));
        expected = now;
    }
    assert!(moved > 700, "the field moved: {moved} ticks");
    assert!(turned > 100, "headings changed: {turned} ticks");
    let seen = told(&race);
    let fastest = (0..active)
        .map(|slot| {
            let pose = Pose::decode(
                seen[slot * POSE_LEN..][..POSE_LEN]
                    .try_into()
                    .expect("one pose record"),
            );
            pose.velocity.iter().map(|v| v * v).sum::<f32>().sqrt()
        })
        .fold(0.0, f32::max);
    assert!(
        fastest > 50.0,
        "the field was flying: {fastest} units a second"
    );

    race.restore_sim(&snapshot.expect("the snapshot"));
    for (tick, before) in (600..900).zip(&told_after_snapshot) {
        if tick == 700 {
            race.core.sim.world.ships[3].physics.body.position.y -= 400.0;
        }
        race.tick(&PlayerInputs::none());
        assert!(
            &told(&race) == before,
            "tick {tick}: after a rollback the module is handed other bytes"
        );
    }
}
