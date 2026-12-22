use std::io::Write as _;

use flate2::Compression;
use flate2::write::DeflateEncoder;

use super::*;
use crate::{Header, Recorder, Replay};

fn track() -> StateTrack {
    let mut track = StateTrack::default();
    for tick in [0u64, 1, 2, 7, 300] {
        let record: Vec<u8> = (0..40 + tick as u8 % 9).map(|i| i ^ tick as u8).collect();
        track.push(tick, &record);
    }
    track
}

fn deflated(plain: &[u8]) -> Vec<u8> {
    let mut deflate = DeflateEncoder::new(Vec::new(), Compression::default());
    deflate.write_all(plain).unwrap();
    deflate.finish().unwrap()
}

#[test]
fn a_track_round_trips_and_is_cut_at_a_tick() {
    let track = track();
    let read = StateTrack::decode(&track.encode()).unwrap();
    assert_eq!(read, track);
    assert_eq!(read.len(), 5);
    assert_eq!(read.get(7).map(<[u8]>::len), Some(47));
    assert_eq!(read.get(3), None);
    let mut cut = read;
    cut.truncate(7);
    assert_eq!(cut.last_tick(), Some(2));
    assert_eq!(cut.get(2), track.get(2));
    assert_eq!(cut.held_bytes(), 40 + 41 + 42);
}

#[test]
fn a_lying_table_is_refused() {
    let lies: [(&str, Vec<u8>); 6] = [
        ("a count with no table", vec![200, 1]),
        ("a record past the bytes", vec![1, 0, 9, 1, 2]),
        ("bytes past the records", vec![1, 0, 1, 1, 2]),
        (
            "a tick past a word",
            vec![1, 0xff, 0xff, 0xff, 0xff, 0x7f, 0],
        ),
        ("a record past the cap", vec![1, 0, 0xff, 0xff, 0x7f]),
        ("nothing at all", Vec::new()),
    ];
    for (what, plain) in lies {
        assert!(StateTrack::decode(&deflated(&plain)).is_err(), "{what}");
    }
    // One record a byte over the cap, with a table that is otherwise true.
    let mut long = vec![1, 0, 0x81, 0x80, 0x04];
    long.resize(long.len() + MOST_RECORD + 1, 0);
    assert!(
        StateTrack::decode(&deflated(&long)).is_err(),
        "over the cap"
    );
    assert!(
        StateTrack::decode(&[0xff; 32]).is_err(),
        "no deflate stream"
    );
}

/// A replay is a file people share: cut anywhere or with any byte changed, it is refused.
#[test]
fn a_file_with_states_is_refused_cut_or_altered() {
    let mut recorder = Recorder::new(Header::new("t", "c", "single_race", "venom", "f", 1), 9);
    for tick in 0..120u64 {
        recorder.record(&oag_gameplay::PlayerInputs::none(), || tick);
        recorder.record_state(&[tick as u8; 30]);
    }
    let replay = recorder.finish();
    let bytes = replay.to_bytes();
    assert_eq!(Replay::from_bytes(&bytes).unwrap(), replay);
    for cut in 0..bytes.len() {
        assert!(Replay::from_bytes(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    for at in 0..bytes.len() {
        let mut bent = bytes.clone();
        bent[at] ^= 0x41;
        // Either refused, or a byte nothing reads (the reserved word) and the same race.
        if let Ok(read) = Replay::from_bytes(&bent) {
            assert_eq!(read, replay, "byte {at}");
        }
    }
}

/// A checksum is no defence against a file written to lie: the track's own bounds are.
#[test]
fn a_track_longer_than_the_race_is_refused() {
    let mut recorder = Recorder::new(Header::new("t", "c", "single_race", "venom", "f", 1), 9);
    recorder.record(&oag_gameplay::PlayerInputs::none(), || 0);
    let mut replay = recorder.finish();
    replay.states.push(5, &[1]);
    assert!(Replay::from_bytes(&replay.to_bytes()).is_err());
}
