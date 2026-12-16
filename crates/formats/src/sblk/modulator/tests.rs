//! Hardware-free tests for 2048's `0x04` and `0x1b`. The expected offsets are what the
//! executable's own start and tick write for the same records
//! (`docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md`, "Run").

use super::{Modulators, Offsets, Record};
use crate::sblk::timeline::WalkModel;
use crate::sblk::timeline::tests::{Grain, Spec, build, key, raw};
use crate::sblk::{Bank, HEADER_LEN, SECTION_LEN};
use oag_bytes::ByteOrder;

/// A record of `slot`, `target`, `shape`, `depth`, `flags` and `step`, as a Vita bank holds it.
fn bytes(slot: u8, target: u8, shape: u8, depth: u16, flags: u16, step: u32) -> [u8; 16] {
    let mut out = [0; 16];
    (out[0], out[1], out[3]) = (slot, target, shape);
    out[4..6].copy_from_slice(&1024_u16.to_le_bytes());
    out[6..8].copy_from_slice(&depth.to_le_bytes());
    out[8..10].copy_from_slice(&flags.to_le_bytes());
    out[12..16].copy_from_slice(&step.to_le_bytes());
    out
}

fn record(slot: u8, target: u8, shape: u8, depth: u16, flags: u16, step: u32) -> Record {
    Record::parse(
        &bytes(slot, target, shape, depth, flags, step),
        ByteOrder::Little,
    )
    .expect("runs")
}

/// What `records`, all started at tick 0, do after each application `0..n` (one every two
/// master ticks).
fn applied(records: &[Record], n: u32) -> Vec<Offsets> {
    let mut modulators = Modulators::new(records.iter().map(|&r| (0, r)), 0);
    assert_eq!(
        modulators.offsets(),
        Offsets::default(),
        "a start writes nothing"
    );
    (0..n)
        .map(|_| {
            modulators.tick();
            modulators.tick()
        })
        .collect()
}

#[test]
fn a_pan_cosine_sweeps_a_circle_on_one_half_and_rests_on_the_other() {
    let degrees = |records: &[Record], at: &[(usize, i32)]| {
        let got = applied(records, 400);
        for &(n, want) in at {
            assert_eq!(got[n].degrees, want, "application {n}");
        }
    };
    // `~SHIELD`'s first.
    degrees(
        &[record(0, 2, 1, 1024, 0, 0x4_4444)],
        &[
            (0, 0),
            (119, 0),
            (120, 8),
            (150, 260),
            (200, 307),
            (239, 1),
            (240, 0),
            (399, 311),
        ],
    );
    // `~SHIELD`'s second, inverted, which takes the first one's slot.
    degrees(
        &[
            record(0, 2, 1, 1024, 0, 0x4_4444),
            record(0, 2, 1, 1024, 1, 0x5_1eb8),
        ],
        &[(0, 11), (10, 121), (49, 359), (99, 1), (100, 0), (200, 11)],
    );
    // `~NGP_LEACHATTACH`'s pair on two slots: the later slot writes last.
    degrees(
        &[
            record(0, 2, 1, 1024, 0, 0x8_8888),
            record(1, 2, 1, 1024, 1, 0x8_8888),
        ],
        &[(0, 18), (30, 359), (60, 0), (90, 0), (130, 195)],
    );
    // The flap cues'.
    degrees(
        &[record(0, 2, 1, 51, 0, 0x66_6666)],
        &[(0, 0), (4, 0), (5, 10), (6, 17), (7, 17), (8, 10), (17, 17)],
    );
}

#[test]
fn a_pitch_cosine_swings_both_ways_from_the_authored_note() {
    let got = applied(&[record(0, 3, 1, 460, 0, 0x8_8888)], 181);
    for (n, want) in [
        (0, -179),
        (23, -3279),
        (59, -10),
        (60, 179),
        (90, 3445),
        (120, -179),
        (180, 179),
    ] {
        assert_eq!(got[n].pitch, want, "application {n}");
    }
    assert!(got.iter().all(|o| o.gain == 1.0 && o.degrees == 0));
}

#[test]
fn a_volume_cosine_takes_the_level_down_to_its_depth_and_back_linearly() {
    let got = applied(&[record(0, 1, 1, 512, 0, 0xd5_5555)], 18);
    for (n, want) in [
        (0, 0.991_348),
        (1, 0.875_217_4),
        (2, 0.573_770_9),
        (3, 0.533_242_3),
        (4, 0.814_455_1),
        (12, 0.508_652),
        (17, 0.500_007_6),
    ] {
        assert!((got[n].gain - want).abs() < 1e-5, "{n}: {}", got[n].gain);
    }
}

#[test]
fn a_random_volume_holds_one_draw_for_half_a_period() {
    // Half a period is 0x400 wave units of `2 * step`: 60 applications.
    let got = applied(&[record(0, 1, 5, 1024, 0, 0x8_8888)], 600);
    let mut levels: Vec<f32> = got.iter().map(|o| o.gain).collect();
    levels.dedup();
    assert!((8..=12).contains(&levels.len()), "{levels:?}");
    assert!(levels.iter().all(|l| (0.0..=1.0).contains(l)));
}

#[test]
fn an_unlinking_record_leaves_the_last_offset() {
    let mut modulators = Modulators::new(
        [
            (0, record(0, 2, 1, 1024, 1, 0x5_1eb8)),
            (21, record(0, 0, 1, 0, 0, 0)),
        ],
        0,
    );
    for _ in 0..20 {
        modulators.tick();
    }
    let last = modulators.offsets();
    assert_eq!(last.degrees, 110);
    for _ in 0..50 {
        modulators.tick();
    }
    assert_eq!(modulators.offsets(), last);
}

#[test]
fn a_target_or_shape_that_is_not_run_is_refused() {
    for (target, shape) in [(4, 1), (5, 1), (6, 1), (1, 0), (2, 2), (2, 3), (3, 4)] {
        let bytes = bytes(0, target, shape, 1024, 0, 1);
        assert_eq!(Record::parse(&bytes, ByteOrder::Little), None);
    }
    assert!(Record::parse(&[0; 8], ByteOrder::Little).is_none());
}

/// `grains` as cue `A` of a bank, beside cue `B`'s, with `record` as the parameter record its
/// command 0 names.
fn bank(grains: Vec<Grain>, child: Vec<Grain>, record: [u8; 16]) -> Vec<u8> {
    let mut data = build(&[Spec("A", 100, grains), Spec("B", 100, child)]);
    let block = HEADER_LEN + 2 * SECTION_LEN;
    let parameters = u32::from_le_bytes(data[block + 0x34..block + 0x38].try_into().unwrap());
    let at = block + parameters as usize;
    data[at..at + 16].copy_from_slice(&record);
    data
}

fn vita() -> WalkModel {
    WalkModel {
        vita: true,
        goto_markers: true,
        ..WalkModel::default()
    }
}

#[test]
fn only_2048s_walk_starts_a_modulator() {
    let leach = bytes(0, 3, 1, 460, 0, 0x8_8888);
    let data = bank(
        vec![raw(0x04, 0, 75), key(0, 0, 5)],
        vec![key(16, 0, 0)],
        leach,
    );
    let bank = Bank::parse(&data).expect("parse");
    let cue = bank.cue_named("A").expect("cue");
    let walked = bank.cue_timeline_modelled(&cue, &[], vita());
    assert!(walked.is_complete(), "{:?}", walked.unread);
    assert_eq!(walked.grains[0].tick, 80);
    let [start] = walked.modulators[..] else {
        panic!("{:?}", walked.modulators);
    };
    assert_eq!((start.tick, start.handler), (75, 0));
    assert_eq!(Some(start.record), Record::parse(&leach, ByteOrder::Little));
    assert_eq!(bank.cue_timeline(&cue).unread, vec![0x04]);
}

#[test]
fn a_vita_bend_reaches_the_voices_its_handler_keyed_and_no_childs() {
    let data = bank(
        vec![
            Grain::Child {
                cue: 1,
                delay: 0,
                volume: 100,
            },
            key(0, 0, 0),
            raw(0x1b, 60, 0),
            key(32, 0, 0),
            Grain::Child {
                cue: 1,
                delay: 4,
                volume: 100,
            },
        ],
        vec![key(16, 0, 0)],
        // The first child's record, as `build` writes it, is left alone.
        build_child_record(1, 100),
    );
    let bank = Bank::parse(&data).expect("parse");
    let cue = bank.cue_named("A").expect("cue");
    let walked = bank.cue_timeline_modelled(&cue, &[], vita());
    assert!(walked.is_complete(), "{:?}", walked.unread);
    assert_eq!(walked.bends, vec![60]);
    let bends: Vec<_> = walked
        .grains
        .iter()
        .map(|g| (g.sound.offset, g.bend))
        .collect();
    assert_eq!(
        bends,
        vec![(16, None), (0, Some(0)), (32, Some(0)), (16, None)]
    );
}

fn build_child_record(cue: u32, volume: u32) -> [u8; 16] {
    let mut out = [0; 16];
    out[..4].copy_from_slice(&volume.to_le_bytes());
    out[12..].copy_from_slice(&cue.to_le_bytes());
    out
}

#[test]
fn a_vita_runner_branches_bends_and_hands_its_modulator_over() {
    // `~SHIELD`'s shape: a goto to the branch, a bend, a modulator, a key-on, the stop marker.
    let data = bank(
        vec![
            raw(0x04, 0, 0),
            raw(0x24, 2, 0),
            key(0, 0, 0),
            raw(0x23, 2, 0),
            raw(0x1b, 100, 0),
            key(16, 0, 0),
            raw(0x2b, 0, 0),
            key(32, 0, 0),
        ],
        vec![key(48, 0, 0)],
        bytes(0, 2, 1, 1024, 1, 0x5_1eb8),
    );
    let bank = Bank::parse(&data).expect("parse");
    let cue = bank.cue_named("A").expect("cue");
    let mut runner = bank.cue_runner_modelled(&cue, vita()).expect("runs");
    assert!(runner.modulates_pan());
    let keyed = runner.start(&mut || 0);
    assert_eq!(keyed.len(), 1);
    assert_eq!(keyed[0].sound.offset, 16);
    assert!(
        runner.bend() < -0x7f00,
        "a zero draw is the whole way down: {}",
        runner.bend()
    );
    assert!(runner.ended() && !runner.live());
    let mut modulators = runner.take_modulators().expect("started one");
    assert!(runner.take_modulators().is_none(), "handed over once");
    modulators.tick();
    assert_eq!(modulators.tick().degrees, 11);
    assert_eq!(
        (runner.level(), runner.pan_offset()),
        (1.0, 0),
        "HD's own offsets stay out of it"
    );
}
