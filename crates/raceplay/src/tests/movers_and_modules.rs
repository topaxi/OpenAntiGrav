//! A track's channels between what moves on it and a module
//! (`docs/formats/track-file.md`, "Channels: events between a track and mods").

use oag_ext_abi::channel_key;
use oag_race::COUNTDOWN_TICKS;
use oag_trackfile::sends::{On, Send};

use super::extension_channels::with_modules::{heard, listener};
use super::movers::{run, start_with};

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
