//! A picture-only module (`[extension] simulation = false`): held to picture commands, so the
//! race it runs in is not MODDED and hashes, records and replays as a race without it
//! (`docs/architecture/wasm-extensions/determinism-and-state.md`, "Picture-only modules").
//! `tests/hillside_rain_ground_truth.rs` does it on a real track.

use std::path::PathBuf;

use oag_ext_abi::{Command, Cue, Rgba, Slot};
use oag_gameplay::PlayerInputs;
use oag_replay::{Header, Verifier};

use super::extension_faults::scripted;
use super::extensions::{grid, on, run};
use crate::Race;
use crate::extensions::{Prepared, Scope, Source, check_recorded, prepare, restrict_to};

const TRACK: &str = "picture.track.toml";

fn slot(index: usize) -> Slot {
    Slot::new(index).unwrap()
}

/// A picture-only module sending `commands` every tick.
fn picture(id: &str, commands: &[Command]) -> Source {
    let mut source = scripted(id, "", commands, &[]);
    source.scope = Scope::Picture(Some(PathBuf::from(TRACK)));
    source.pickup = None;
    source
}

fn prepared(sources: &[Source]) -> (Prepared, String) {
    let mut report = Vec::new();
    let props = crate::extensions::TrackProps::default();
    let track = crate::extensions::Track {
        name: "test",
        props: &props,
        speedup_pads: &[],
        weapon_pads: &[],
        paths: &[],
        routes: &[],
    };
    let prepared = prepare(
        sources,
        "wipeout-pulse",
        Some(std::path::Path::new(TRACK)),
        track,
        None,
        &mut report,
    );
    let report = report.join("\n");
    assert!(!report.contains("left out"), "{report}");
    (prepared, report)
}

/// What a picture-only module may send, one of each family.
fn pictures() -> Vec<Command> {
    vec![
        Command::ScreenFill {
            slot: slot(0),
            rgba: Rgba::new(0, 255, 0, 128),
            shader: None,
        },
        Command::FovOffset {
            slot: slot(0),
            degrees: 8.0,
        },
        Command::SetSun { intensity: 0.25 },
        Command::GradeSky { grey: 0.5 },
    ]
}

/// What it may not: each changes the race, or is no picture.
fn writes() -> Vec<Command> {
    vec![
        Command::ScaleThrust {
            slot: slot(1),
            factor: 0.1,
        },
        Command::ShieldDelta {
            slot: slot(1),
            amount: 0.0,
        },
        Command::GivePickup { slot: slot(1) },
        Command::Stun {
            slot: slot(1),
            seconds: 1.0,
        },
        Command::Emit {
            slot: slot(1),
            channel: oag_ext_abi::channel_key("test.write/ping"),
            value: 1.0,
        },
        Command::PlayCue {
            slot: slot(1),
            cue: Cue::Turbo,
        },
    ]
}

fn vanilla(ticks: u32) -> (Race, Vec<u64>) {
    run(grid(Prepared::default()), ticks)
}

#[test]
fn a_picture_only_module_draws_and_the_race_hashes_as_a_vanilla_one() {
    let (modules, report) = prepared(&[picture("test.picture", &pictures())]);
    assert!(report.contains("not MODDED"), "{report}");
    assert!(modules.mod_ids().is_empty(), "a recording lists no module");
    let (race, hashes) = run(grid(modules), 300);
    assert!(!race.core.sim.is_modded());
    assert_eq!(hashes, vanilla(300).1);
    let sim = &race.core.sim;
    assert_eq!(sim.extension_reports()[0].faulted, None);
    assert_eq!(sim.extension_fov_offset(0), 8.0, "it is drawn all the same");
    assert!(sim.extension_fill(0).is_some());
    assert_eq!(sim.extension_sky().sun, 0.25);
}

#[test]
fn a_picture_only_module_that_writes_the_race_is_refused_and_none_of_that_reply_lands() {
    let (_, plain) = vanilla(120);
    for write in writes() {
        // A picture command in the same reply: the whole reply is refused.
        let mut commands = vec![Command::FovOffset {
            slot: slot(0),
            degrees: 8.0,
        }];
        commands.push(write);
        let (modules, _) = prepared(&[picture("test.write", &commands)]);
        let (race, hashes) = run(grid(modules), 120);
        let name = write.kind().name();
        assert_eq!(hashes, plain, "{name}");
        let (_, why) = race.core.sim.extension_reports()[0]
            .faulted
            .clone()
            .unwrap_or_else(|| panic!("{name} was not refused"));
        assert!(
            why.contains(name) && why.contains("not a picture command"),
            "{why}"
        );
        assert_eq!(race.core.sim.extension_fov_offset(0), 0.0, "{name}");
        assert!(race.core.sim.cues.iter().all(|cue| cue.slot != 1), "{name}");
    }
}

#[test]
fn a_picture_only_module_moves_no_simulation_modules_place_or_hash() {
    let halver = || {
        scripted(
            "test.zz",
            "",
            &[Command::ScaleThrust {
                slot: slot(1),
                factor: 0.5,
            }],
            &[],
        )
    };
    // Its id sorts before the simulation module's, which must stay first all the same.
    let alone = run(grid(prepared(&[halver()]).0), 300).1;
    let both = run(
        grid(prepared(&[picture("test.aa", &pictures()), halver()]).0),
        300,
    );
    assert_eq!(both.1, alone);
    assert!(both.0.core.sim.is_modded());
    assert_eq!(both.0.core.sim.mods_used().len(), 1);
}

#[test]
fn a_race_with_a_picture_only_module_sets_a_ghost_and_replays_with_or_without_it() {
    let header = || Header::new("pulse", "test", "single_race", "venom", "default", 7);
    let source = picture("test.picture", &pictures());
    let mut race = grid(prepared(std::slice::from_ref(&source)).0);
    race.start_recording(header());
    for lap_start in [5_u64, 30] {
        while race.core.sim.world.tick < lap_start {
            race.tick(&PlayerInputs::none());
        }
        let standing = &mut race.core.sim.world.ships[0].standing;
        standing.lap += 1;
        standing.lap_start_tick = Some(race.core.sim.world.tick);
        race.tick(&PlayerInputs::none());
    }
    assert!(race.take_new_best_ghost().is_some(), "the lap is a ghost");
    let replay = race.recorded().expect("recording");
    assert!(replay.header.mods.is_empty(), "{:?}", replay.header.mods);

    // The rebuild of a recording that lists no module still runs this one.
    let kept = restrict_to(vec![source, on::module("test.sim", "i32.const 0")], &[]);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].mod_id, "test.picture");
    for modules in [prepared(&kept).0, Prepared::default()] {
        let mut again = grid(modules);
        check_recorded(&replay.header.mods, again.core.sim.mods_used()).expect("the same race");
        let found = Verifier::run(&replay, again.core.sim.state_hash(), |events, inputs| {
            for event in events {
                again.core.sim.apply_event(event).unwrap();
            }
            again.tick(inputs);
            again.core.sim.state_hash()
        });
        assert!(found.is_ok(), "{found:?}");
    }
}
