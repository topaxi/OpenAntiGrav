//! A track's channels between what moves on it and a module
//! (`docs/formats/track-file.md`, "Channels: events between a track and mods").

use oag_ext_abi::channel_key;
use oag_physics::collide::moving::{Run, Way};
use oag_race::COUNTDOWN_TICKS;
use oag_trackfile::art::motion::{Back, Repeat};
use oag_trackfile::sends::{On, Send};

use super::extension_channels::with_modules::{emitter, heard, listener, relay};
use super::movers::{AT, gated, replayed_from, run, start_with, trigger};
use crate::Race;

/// What the clock sends reaches a module at its next call, with its value and from the track, and
/// an animation of the picture on the same channel, which needs no module.
#[test]
fn a_module_and_the_picture_hear_what_the_clock_sends() {
    let mut track = oag_trackfile::fixture::oval();
    track.channels = vec!["test/clock".into()];
    track.sends = vec![Send {
        channel: "test/clock".into(),
        on: On::Go,
        after: 1.0,
        every: None,
        values: vec![2.5],
    }];
    let key = channel_key("test/clock");
    let mut race = start_with(track, 2, 7, &[listener("test.b")]);
    let start = oag_mesh::mesh::Start {
        channel: key,
        value: Some(2.5),
    };
    // The tick that ends one second after GO sends it.
    run(&mut race, COUNTDOWN_TICKS as usize + 59);
    assert_eq!(race.channel_started(start), None);
    run(&mut race, 1);
    let at = race.core.sim.world.tick;
    assert_eq!(race.channel_started(start), Some((at - 1) as f32 / 60.0));
    assert_eq!(heard(&race, 0).count, 0, "its next call is the next tick's");
    run(&mut race, 200);
    let heard = heard(&race, 0);
    assert_eq!((heard.count, heard.slot, heard.value), (1, 0, 2.5));
    assert_eq!(heard.from, oag_ext_abi::TRACK_SENDER);
    assert_eq!((heard.channel, u64::from(heard.tick)), (key, at));
}

/// A gate that waits for two channels only modules send, and a box before it that sends a third.
fn track() -> oag_trackfile::Track {
    let mut track = gated(&[(0.0, 0.0), (2.0, 1.0)], Repeat::Clamp);
    trigger(&mut track, AT - 8);
    track.triggers[0].emits = Some("test/near".into());
    track.channels = vec!["test/near".into()];
    track.movers[0].on = Some("test.opens/open".into());
    track.movers[0].back = Some(Back {
        on: "test.shuts/shut".into(),
        value: None,
        gives_way: 0.0,
    });
    track
}

/// One module opens the gate for the craft before it, the other shuts it at tick `shut`.
fn driven(shut: u32) -> Race {
    let modules = [
        relay("test.opens", "test/near", ("test.opens/open", 1.0)),
        emitter(
            "test.shuts",
            shut,
            &[("test.shuts/shut", 1.0)],
            &["test.shuts/shut"],
        ),
    ];
    start_with(track(), 3, 7, &modules)
}

fn gate(race: &Race) -> Run {
    race.core.sim.movers.runs()[0]
}

/// The tick the first module opens the gate in: the one after the first craft is in the box.
fn opened() -> u32 {
    let mut race = driven(0);
    let near = channel_key("test/near");
    while gate(&race).since().is_none() {
        run(&mut race, 1);
        assert!(race.core.sim.world.tick < 1800, "nobody opened it");
    }
    let sim = &race.core.sim;
    let since = gate(&race).since().expect("just now");
    // In the box at the end of one tick, heard and answered in the next, and moving in the third.
    assert_eq!(since, sim.world.tick);
    assert_eq!(sim.extensions.last_fired(near, None), Some(since - 2));
    assert_eq!(gate(&race).way(), Way::On);
    u32::try_from(since - 1).expect("a short race")
}

/// A module opens the gate and another turns it round in mid-movement; where both send in one
/// tick it opens.
#[test]
fn a_module_opens_and_shuts_a_gate() {
    let at = opened();
    let mut race = driven(at + 60);
    run(&mut race, at as usize + 61);
    let now = race.core.sim.world.tick;
    assert_eq!(
        (gate(&race).way(), gate(&race).since()),
        (Way::Back, Some(now))
    );
    assert_eq!(gate(&race).elapsed(now + 200), 0, "it is shut again");

    let mut race = driven(at);
    run(&mut race, at as usize + 1);
    let now = race.core.sim.world.tick;
    assert_eq!(
        (gate(&race).way(), gate(&race).since()),
        (Way::On, Some(now))
    );
}

/// The same race from a snapshot before either order, over both.
#[test]
fn a_gate_modules_drive_is_the_same_after_a_rewind() {
    let at = opened();
    let mut race = driven(at + 60);
    run(&mut race, at as usize - 20);
    let kept = race.snapshot_sim();
    run(&mut race, 400);
    let straight = (race.core.sim.state_hash(), gate(&race));
    // Opened, shut, and opened again for the next craft.
    assert_eq!(straight.1.way(), Way::On);
    assert!(straight.1.since() > Some(u64::from(at) + 61));
    race.restore_sim(&kept);
    assert_eq!(gate(&race), Run::default());
    run(&mut race, 400);
    assert_eq!((race.core.sim.state_hash(), gate(&race)), straight);
}

/// A replay runs the modules again and has the gate where the race had it.
#[test]
fn a_replay_has_a_gate_modules_drive_where_the_race_had_it() {
    let gate = replayed_from(&|| driven(900), 1500);
    assert_eq!((gate.way(), gate.since()), (Way::Back, Some(901)));
}

/// The mod examples' Switchyard with a whole field on it: it loads with nothing to say about its
/// gates, each of the four opens and shuts, its module answers the switch for the leader alone, and
/// no gate holds a craft until it is put back. `None` where the submodule is not checked out.
#[test]
fn the_switchyard_example_opens_and_shuts_every_gate() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/mods/examples/switchyard");
    if !root.join("oag-mod.toml").is_file() {
        eprintln!("the mod-examples submodule has no switchyard; skipped");
        return;
    }
    let loaded = oag_trackfile::read(&root.join("tracks/switchyard.track.toml")).expect("reads");
    assert_eq!(loaded.warnings, Vec::<String>::new());
    let wasm = std::fs::read(root.join("ext/switchyard.wasm")).expect("the committed module");
    let mut module = listener("oag.switchyard");
    module.read = std::sync::Arc::new(move || Ok(wasm.clone()));
    module.memory_pages = 2;
    module.state_bytes = 0;
    module.channels.publishes = vec!["oag.switchyard/yard-shut".into()];

    let mut race = start_with(loaded.track, 8, 1, &[module]);
    let gates = race.core.sim.movers.runs().len();
    assert_eq!(gates, 4);
    let mut ways = vec![Vec::new(); gates];
    let fired = |race: &Race, name| (race.core.sim.extensions).last_fired(channel_key(name), None);
    run(&mut race, 1);
    let (mut opened, mut refused) = (Vec::new(), Vec::new());
    for _ in 0..9000 {
        run(&mut race, 1);
        for (gate, ways) in race.core.sim.movers.runs().iter().zip(&mut ways) {
            if gate.since().is_some() && ways.last() != Some(&gate.way()) {
                ways.push(gate.way());
            }
        }
        // The tick just run, and what was sent in it and in the one before.
        let ran = race.core.sim.world.tick - 1;
        let open = fired(&race, "oag.switchyard/yard-open");
        if open == Some(ran) {
            opened.push(ran);
        }
        if open == Some(ran - 1) && fired(&race, "oag.switchyard/yard-shut") == Some(ran) {
            refused.push(ran);
        }
    }
    assert!(ways.iter().all(|ways| ways.len() >= 2), "{ways:?}");
    assert!(
        !refused.is_empty() && refused.len() < opened.len(),
        "{refused:?} of {opened:?}"
    );
    for slot in 0..8 {
        assert_eq!(race.core.sim.respawns_of(slot), 0, "craft {slot}");
    }
}
