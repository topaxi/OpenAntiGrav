use super::*;
use oag_physics::maglock::ramp;

/// Every hit/miss sequence the probe can produce reads back exactly: the
/// blend's own ramp is the only thing [`contact_this_tick`] sees, so a
/// sequence that rises, saturates, falls and bottoms out covers each branch.
#[test]
fn the_ramp_reads_back_as_the_probe_it_was_given() {
    let probes = [
        false, true, true, true, true, true, true, true, false, false, true, false, false, false,
        false, false, false, true, false, true, true, false,
    ];
    let mut blend = 0.0;
    for (tick, &hit) in probes.iter().enumerate() {
        let next = ramp(blend, hit);
        assert_eq!(
            contact_this_tick(blend, next),
            hit,
            "tick {tick}: {blend} -> {next}"
        );
        blend = next;
    }
}
