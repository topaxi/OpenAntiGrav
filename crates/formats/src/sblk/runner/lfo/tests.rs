use oag_bytes::ByteOrder;

use super::{Modulators, Record, cosine};

/// A big-endian record, as HD's banks store it.
fn record(slot: u8, target: u8, shape: u8, depth: u16, flags: u16, step: u32) -> Option<Record> {
    let mut bytes = vec![slot, target, 0, shape, 0x04, 0x00];
    bytes.extend_from_slice(&depth.to_be_bytes());
    bytes.extend_from_slice(&flags.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    bytes.extend_from_slice(&step.to_be_bytes());
    Record::parse(&bytes, ByteOrder::Big)
}

#[test]
fn the_cosine_quarters_are_the_executable_s_table() {
    // The first eight halfwords of the table at `0x0091e2d0`.
    let head: Vec<i32> = (0..8).map(cosine).collect();
    assert_eq!(
        head,
        [32767, 32766, 32766, 32765, 32764, 32763, 32761, 32759]
    );
    assert_eq!(cosine(0x200), 0);
    assert_eq!(cosine(0x400), -32767);
    assert_eq!(cosine(0x600), 0);
    assert_eq!(cosine(0x7ff), cosine(1));
}

#[test]
fn a_pan_modulator_sweeps_half_a_turn_each_way_and_inverts_on_its_flag() {
    // `~SHIELD`'s second record: depth 1024, so 180 degrees, 400 sound ticks.
    let step = 0x5_1eb8;
    let mut rand = || 0;
    let mut plain = Modulators::default();
    plain.start(record(0, 2, 1, 1024, 0, step).unwrap(), 120, &mut rand);
    assert_eq!(plain.pan(), 179);
    let mut inverted = Modulators::default();
    inverted.start(record(0, 2, 1, 1024, 1, step).unwrap(), 120, &mut rand);
    assert_eq!(inverted.pan(), -180);

    // Applied once at the start and then on every second tick: half a period of
    // 400 ticks is 100 applications, where the wave has gone from top to bottom.
    for tick in 1..=200 {
        plain.tick(tick, &mut rand);
    }
    assert!(plain.pan() <= -179, "{}", plain.pan());
}

#[test]
fn the_slot_is_the_handler_s_and_the_later_link_wins_a_shared_target() {
    let mut rand = || 0;
    let step = 0x8_8888;
    // A second record on the same slot replaces the first.
    let mut shield = Modulators::default();
    shield.start(record(0, 2, 1, 1024, 0, step).unwrap(), 120, &mut rand);
    shield.start(record(0, 2, 1, 1024, 1, step).unwrap(), 120, &mut rand);
    assert_eq!(shield.pan(), -180);
    shield.tick(2, &mut rand);
    assert!(shield.pan() < 0, "the first slot's wave is gone");

    // Two slots on one target: `~LEACHATTACH`'s pair, the inverted one linked last.
    let mut leach = Modulators::default();
    leach.start(record(0, 2, 1, 1024, 0, step).unwrap(), 110, &mut rand);
    leach.start(record(1, 2, 1, 1024, 1, step).unwrap(), 110, &mut rand);
    for tick in 1..=4 {
        leach.tick(tick, &mut rand);
        assert!(leach.pan() < 0, "tick {tick}: {}", leach.pan());
    }

    // Target 0 unlinks.
    leach.start(record(1, 0, 0, 0, 0, 0).unwrap(), 110, &mut rand);
    leach.start(record(0, 0, 0, 0, 0, 0).unwrap(), 110, &mut rand);
    assert!(!leach.active());
}

#[test]
fn a_volume_modulator_only_takes_away_up_to_its_range_of_the_cue_volume() {
    // `~LEACHATTACH`'s tremolo: depth 512 on a cue of 110 is a range of 55.
    let mut rand = || 0;
    let mut tremolo = Modulators::default();
    tremolo.start(record(0, 1, 1, 512, 0, 0xd5_5555).unwrap(), 110, &mut rand);
    assert_eq!(tremolo.volume(), 0);
    let mut seen = Vec::new();
    for tick in 1..=40 {
        tremolo.tick(tick, &mut rand);
        seen.push(tremolo.volume());
    }
    assert_eq!(seen.iter().copied().min(), Some(-55));
    assert!(seen.iter().all(|&v| (-55..=0).contains(&v)), "{seen:?}");
}

#[test]
fn a_random_modulator_holds_a_value_for_half_a_period() {
    // `~MISSILETVL`'s: depth 102 is a range of 3263, a period of 60 sound ticks.
    let mut draws = [0x7fff, 1, 0x4000].into_iter().cycle();
    let mut rand = || draws.next().unwrap();
    let mut modulators = Modulators::default();
    modulators.start(record(0, 4, 5, 102, 0, 0x22_2222).unwrap(), 95, &mut rand);
    // `0x7fff` then an odd draw: the negative full value.
    assert_eq!(modulators.bend(), -3263);
    let mut values = vec![modulators.bend()];
    for tick in 1..=120 {
        modulators.tick(tick, &mut rand);
        values.push(modulators.bend());
    }
    // Held for a stretch, then redrawn: never a smooth ramp.
    let changes = values.windows(2).filter(|w| w[0] != w[1]).count();
    assert!((2..=5).contains(&changes), "{changes} changes: {values:?}");
}

#[test]
fn a_record_this_does_not_run_is_refused() {
    assert!(record(0, 3, 1, 1024, 0, 1).is_none(), "the pitch target");
    assert!(record(0, 5, 1, 1024, 0, 1).is_none(), "a rate target");
    assert!(record(0, 2, 3, 1024, 0, 1).is_none(), "the triangle");
    assert!(record(4, 2, 1, 1024, 0, 1).is_none(), "a fifth slot");
}
