//! A network race with simulation modules of its mods: the race its host loads, through the
//! one load a LAN host, a lobby's race child and the referee share ([`ServerMods::load_race`],
//! `oag_net::race::load_with`), rolled back 30 ticks over and over with the modules running,
//! against the same race never rolled back
//! (`docs/architecture/adr/0121-a-network-race-runs-its-mods-code-and-online-play-leaves-it-out.md`).
//!
//! Handing the loader [`Modules::Run`] is what moving the online constant would do, so this is
//! also the proof that the path behind it works.

use std::path::Path;

use oag_gameplay::input::{Button, Input};
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_net::server_mods::ServerMods;
use oag_net::venue::Venue;
use oag_net::wire::RaceParams;
use oag_raceplay::Race;
use oag_raceplay::race_mods::mounting::Modules;

const IMAGE: &str = "pulse-psp-eu.chd";
const TITLE: &str = "Wipeout Pulse";
const GUSTS: &str = "oag.gusts";
const LEAKY: &str = "test.leaky";
const TRAPS: &str = "test.traps";
/// The tick [`traps`] faults on, in the middle of a replayed stretch.
const TRAP_TICK: u32 = 100;
/// A client replays at most this many ticks (`oag_net::client`).
const ROLLBACK: usize = 30;
const ROUNDS: usize = 20;

/// Writes a mod of `id` whose module runs `body` as its tick.
fn write_mod(root: &Path, id: &str, body: &str) {
    let dir = root.join(id);
    std::fs::create_dir_all(dir.join("ext")).unwrap();
    let wasm = wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (global $calls (mut i32) (i32.const 0))
            (func $deep (result i32) (i32.add (call $deep) (i32.const 1)))
            (func (export "oag_abi") (result i32) i32.const {abi})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "oag_state_len") (result i32) i32.const 8)
            (func (export "tick") (result i32) {body}))"#,
        abi = oag_ext_abi::ABI_WORD,
    ))
    .expect("the guest assembles");
    std::fs::write(dir.join("ext/rules.wasm"), wasm).unwrap();
    std::fs::write(
        dir.join("oag-mod.toml"),
        format!(
            r#"toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }}
[mod]
id = "{id}"
name = "{id}"
version = "1.0.0"
authors = ["test"]
license = "MIT"
description = "A test guest."
titles = ["wipeout-pulse"]
[extension]
simulation = true
api = 1
memory_pages = 2
[extension.rules]
module = "ext/rules.wasm"
"#
        ),
    )
    .unwrap();
}

const STATE: usize = 1024 + oag_ext_abi::STATE_AT;
const REPLY: usize = 1024 + oag_ext_abi::REPLY_AT;

/// Scales slot 1's thrust by how often it has been called, as its own memory and a global of
/// its own remember it: were either kept between ticks, a replayed stretch would fly slot 1
/// differently.
fn leaky(root: &Path) {
    write_mod(
        root,
        LEAKY,
        &format!(
            "(i32.store (i32.const 8) (i32.add (i32.load (i32.const 8)) (i32.const 1)))
             (global.set $calls (i32.add (global.get $calls) (i32.const 1)))
             (i32.store (i32.const {REPLY}) (i32.const 1))
             (i32.store8 (i32.const {cmd}) (i32.const 1))
             (i32.store8 (i32.const {slot}) (i32.const 1))
             (f32.store (i32.const {factor})
               (f32.add (f32.const 0.4)
                 (f32.mul (f32.const 0.001)
                   (f32.convert_i32_u (i32.rem_u
                     (i32.add (i32.load (i32.const 8)) (global.get $calls))
                     (i32.const 500))))))
             i32.const 0",
            cmd = REPLY + 4,
            slot = REPLY + 5,
            factor = REPLY + 8,
        ),
    );
}

/// Recurses without end on its [`TRAP_TICK`]th call, which its state counts: inside a race's
/// tick, on the 2 MiB of stack a test thread and a LAN host's have, that is a fault and not the
/// process's end.
fn traps(root: &Path) {
    write_mod(
        root,
        TRAPS,
        &format!(
            "(i32.store (i32.const {STATE}) (i32.add (i32.load (i32.const {STATE})) (i32.const 1)))
             (if (i32.eq (i32.load (i32.const {STATE})) (i32.const {TRAP_TICK})) (then (drop (call $deep))))
             i32.const 0"
        ),
    );
}

/// A mods folder with the example Gusts (every craft, every tick, from its own random stream)
/// and the two test guests.
fn folder(tag: &str) -> Option<oag_testdata::scratch::TempDir> {
    let manifest = oag_testdata::exact("assets/mods/examples/gusts/oag-mod.toml")?;
    let from = manifest.parent().expect("a folder");
    let dir = oag_testdata::scratch::dir(&format!("module-race-{tag}"));
    std::fs::create_dir_all(dir.join("gusts/ext")).unwrap();
    for file in ["oag-mod.toml", "ext/gusts.wasm"] {
        std::fs::copy(from.join(file), dir.join("gusts").join(file)).unwrap();
    }
    leaky(&dir);
    traps(&dir);
    Some(dir)
}

fn params(mods: Vec<oag_replay::RaceMod>) -> RaceParams {
    RaceParams {
        title: TITLE.to_string(),
        track: "Data\\Environments\\01_Track\\track.vex".to_string(),
        class: "VENOM".to_string(),
        mode: "single_race".to_string(),
        difficulty: "elite".to_string(),
        scheme: "veteran".to_string(),
        seed: 0x0A6,
        people: 2,
        opponents: true,
        weapons: true,
        mods,
        ..RaceParams::default()
    }
}

/// What both people hold on tick `n`.
fn held(n: usize) -> PlayerInputs {
    let mut inputs = PlayerInputs::none();
    for slot in 0..2 {
        let stick_x = [0.0, 0.4, -0.3, 0.1][(n / 40 + slot) % 4];
        let mut thrust = Input::new();
        thrust.begin_frame(Button::Cross.bit());
        thrust.begin_frame(Button::Cross.bit());
        let snapshot = InputSnapshot {
            buttons: thrust,
            stick_x,
            ..InputSnapshot::new()
        };
        inputs.set(slot, snapshot);
    }
    inputs
}

/// What a client guessed instead: the other way, and no thrust.
fn guessed(n: usize) -> PlayerInputs {
    let mut inputs = held(n);
    inputs.set(
        1,
        InputSnapshot {
            stick_x: 0.9,
            ..InputSnapshot::new()
        },
    );
    inputs
}

fn places(race: &Race) -> Vec<[u32; 3]> {
    race.core.sim.world.ships[..8]
        .iter()
        .map(|ship| {
            let at = ship.physics.body.position;
            [at.x.to_bits(), at.y.to_bits(), at.z.to_bits()]
        })
        .collect()
}

#[test]
#[ignore = "needs a disc image and the example mods"]
fn thirty_tick_rollbacks_with_modules_running_reach_the_race_never_rolled_back() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let Some(folder) = folder("rollback") else {
        return;
    };
    let source = image.display().to_string();
    let (mods, left) = ServerMods::load(&folder, Modules::Run).expect("the folder");
    assert!(left.code.is_empty() && left.failed.is_empty(), "{left:?}");
    assert!(mods.code_mods(TITLE).is_empty(), "none is set apart");
    let params = params(mods.race_mods(TITLE));
    assert_eq!(params.mods.len(), 3);

    let (mut straight, _) = mods.load_race(&params, &source).expect("loads");
    let (mut rolled, _) = mods.load_race(&params, &source).expect("loads");
    assert_eq!(
        straight
            .core
            .sim
            .extension_reports()
            .iter()
            .map(|r| r.mod_id.clone())
            .collect::<Vec<_>>(),
        [GUSTS, LEAKY, TRAPS]
    );
    let mut wrong = 0;
    for round in 0..ROUNDS {
        let start = round * ROLLBACK;
        let confirmed = rolled.snapshot_sim();
        for n in start..start + ROLLBACK {
            rolled.tick_sim_only(&guessed(n));
        }
        let predicted = rolled.core.sim.state_hash();
        rolled.restore_sim(&confirmed);
        for n in start..start + ROLLBACK {
            straight.tick_sim_only(&held(n));
            rolled.tick_sim_only(&held(n));
            assert_eq!(
                rolled.core.sim.state_hash(),
                straight.core.sim.state_hash(),
                "tick {n}"
            );
        }
        wrong += usize::from(predicted != straight.core.sim.state_hash());
    }
    assert!(wrong >= ROUNDS - 8, "only {wrong} guesses were wrong");

    for race in [&straight, &rolled] {
        let reports = race.core.sim.extension_reports();
        assert!(reports[0].faulted.is_none() && reports[0].fuel_used > 0);
        assert!(reports[1].faulted.is_none() && reports[1].fuel_used > 0);
        let (tick, why) = reports[2].faulted.clone().expect("the overflow");
        assert_eq!(tick, u64::from(TRAP_TICK) - 1, "{why}");
    }

    // The modules changed the race: the same one with none of them run is elsewhere.
    let bare = RaceParams {
        mods: Vec::new(),
        ..params
    };
    let (mut plain, _) = mods.load_race(&bare, &source).expect("loads");
    for n in 0..ROUNDS * ROLLBACK {
        plain.tick_sim_only(&held(n));
    }
    let (with, without) = (places(&straight), places(&plain));
    let moved = with.iter().zip(&without).filter(|(a, b)| a != b).count();
    assert!(moved >= 6, "only {moved} of 8 craft fly otherwise");
}

/// What a server does today: the same folder under the online policy races no mod with code,
/// names each, and builds no wasm engine.
#[test]
#[ignore = "needs a disc image and the example mods"]
fn an_online_race_leaves_the_code_out_and_compiles_nothing() {
    let Some(image) = oag_testdata::image(IMAGE) else {
        return;
    };
    let Some(folder) = folder("online") else {
        return;
    };
    let source = image.display().to_string();
    let (mods, left) = ServerMods::load(&folder, Venue::Online.modules()).expect("the folder");
    assert_eq!(left.code.len(), 3, "{left:?}");
    assert!(mods.race_mods(TITLE).is_empty());
    assert_eq!(mods.code_mods(TITLE).len(), 3);
    let (race, _) = mods
        .load_race(&params(mods.race_mods(TITLE)), &source)
        .expect("loads");
    assert!(!race.core.sim.is_modded());
    assert_eq!(oag_modhost::engines_created(), 0);
}

/// One tick, and one rollback of 30 (the state put back and 30 ticks run), of a race with no
/// module and with modules, printed for `docs/architecture/wasm-extensions/determinism-and-state.md`
/// ("What a module costs a network race"):
/// `OAG_SWEEP=1 cargo nextest run --release -p oag-net --run-ignored all --no-capture \
/// -E 'test(cost_of_a_tick)'`.
#[test]
#[ignore = "a scratch sweep: prints only; set OAG_SWEEP to run it"]
fn cost_of_a_tick_and_of_a_thirty_tick_rollback() {
    use std::time::Instant;

    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let image = oag_testdata::image(IMAGE).expect("the disc image");
    let source = image.display().to_string();
    let installed = oag_testdata::scratch::dir("module-race-cost");
    for name in [
        "official/slipstream",
        "examples/gusts",
        "examples/energy-turbo",
        "examples/tether",
        "examples/wall-penalty",
        "examples/window",
        "examples/rival-cue",
    ] {
        let from = oag_testdata::exact(&format!("assets/mods/{name}/oag-mod.toml")).expect(name);
        copy_tree(
            from.parent().expect("a folder"),
            &installed.join(name.replace('/', "-")),
        );
    }
    let busy = oag_testdata::scratch::dir("module-race-busy");
    write_mod(
        &busy,
        "test.busy",
        &format!(
            "(local $n i32)
             (local.set $n (i32.const 13000))
             (loop $l
               (i32.store (i32.const {STATE}) (i32.add (i32.load (i32.const {STATE})) (local.get $n)))
               (br_if $l (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))
             i32.const 0"
        ),
    );
    let race = |folder: &Path, keep: &dyn Fn(&str) -> bool| {
        let (mods, left) = ServerMods::load(folder, Modules::Run).expect("the folder");
        assert!(left.failed.is_empty(), "{left:?}");
        let mut listed = mods.race_mods(TITLE);
        listed.retain(|m| keep(&m.id));
        mods.load_race(&params(listed), &source).expect("loads").0
    };
    let mut races = [
        ("no module", race(&installed, &|_| false)),
        ("gusts", race(&installed, &|id| id.ends_with("gusts"))),
        (
            "slipstream",
            race(&installed, &|id| id.ends_with("slipstream")),
        ),
        ("all of them", race(&installed, &|_| true)),
        ("one that burns its fuel", race(&busy, &|_| true)),
    ];
    let mut ticks = vec![Vec::new(); races.len()];
    let mut rollbacks = vec![Vec::new(); races.len()];
    // Interleaved, so a busy moment of the machine falls on every race alike.
    for round in 0..120 {
        let start = round * ROLLBACK;
        for (i, (_, race)) in races.iter_mut().enumerate() {
            let confirmed = race.snapshot_sim();
            for n in start..start + ROLLBACK {
                let began = Instant::now();
                race.tick_sim_only(&held(n));
                ticks[i].push(began.elapsed().as_secs_f64() * 1e3);
            }
            let began = Instant::now();
            race.restore_sim(&confirmed);
            for n in start..start + ROLLBACK {
                race.tick_sim_only(&held(n));
            }
            rollbacks[i].push(began.elapsed().as_secs_f64() * 1e3);
        }
    }
    let at = |times: &mut Vec<f64>, q: f64| {
        times.sort_by(f64::total_cmp);
        times[((times.len() - 1) as f64 * q) as usize]
    };
    for (i, (what, race)) in races.iter().enumerate() {
        let reports = race.core.sim.extension_reports();
        let fuel: Vec<_> = reports
            .iter()
            .map(|r| (r.fuel_used, r.faulted.is_some()))
            .collect();
        eprintln!(
            "{what}: tick p50 {:.3} ms p99 {:.3} ms | rollback of 30 p50 {:.2} ms p99 {:.2} ms | \
             {} modules, fuel and fault {fuel:?}",
            at(&mut ticks[i], 0.5),
            at(&mut ticks[i], 0.99),
            at(&mut rollbacks[i], 0.5),
            at(&mut rollbacks[i], 0.99),
            reports.len(),
        );
        assert!(reports.iter().all(|r| r.faulted.is_none()), "{what}");
    }
    // The others are for a Time Trial or a Speed Lap and say so (`oag_wants_race`).
    assert_eq!(races[3].1.core.sim.extension_reports().len(), 4);
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}
