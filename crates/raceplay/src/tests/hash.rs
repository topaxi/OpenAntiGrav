//! The race hash: what it must see move, and what two identical races must
//! agree on.
//!
//! Split out of `race.rs`'s inline `#[cfg(test)] mod tests` under the 200-line
//! rule in `scripts/check-file-size.py`. Shared fixtures live in the parent
//! `tests.rs`.

use super::*;
use oag_gameplay::PlayerInputs;

/// The pad half of the determinism gate, and the reason it is here rather
/// than in `crates/gameplay/tests/determinism.rs`: the timers live on
/// `Race`, and this fixture is the only one that builds a `Race` **with no
/// disc**, so it is the only one that can run in CI on all three OSes.
///
/// The scenario is `docs/gameplay/pickups.md`'s own worked example of a
/// silent divergence: **a pad refresh timer one tick out**. Nothing about it
/// shows in the craft's dynamics until the pickup itself differs, thousands
/// of ticks later.
#[test]
fn a_pad_refresh_timer_one_tick_out_moves_the_race_hash() {
    let mut race = race_with_weapon_pads(Mode::SingleRace, enveloping_pad(), 1.0);
    let mut buttons = Buttons::new();
    for _ in 0..30 {
        race.tick(&PlayerInputs::single(buttons.tick(CROSS)));
    }
    let before = race.core.sim.state_hash();

    // The craft has not moved and nothing it carries has changed - only how
    // long the pad has left to cool down.
    race.core.sim.weapon_pad_refresh_left[0] -= race.core.sim.dt();
    assert_ne!(
        before,
        race.core.sim.state_hash(),
        "a pad timer moved by one tick was invisible to the gate, which is \
         exactly the hole this hash exists to close"
    );
}

/// The broadphase cache is simulation state too: a stale entry changes which
/// tick a pad is next measured on, and therefore which tick it triggers.
#[test]
fn the_pad_distance_cache_moves_the_race_hash() {
    let mut race = race_with_weapon_pads(Mode::SingleRace, enveloping_pad(), 1.0);
    race.tick(&PlayerInputs::none());
    let before = race.core.sim.state_hash();
    race.core.sim.weapon_pad_distance[0][0] += 1.0;
    assert_ne!(before, race.core.sim.state_hash());
}

/// **Both recovery dwells are simulation state**, for the reason the pad
/// timers are: a counter one tick out moves the tick a craft is put back on,
/// and a respawn moves everything after it.
///
/// Neither had a case here until 2026-08-17, and that is the gap worth
/// naming: `two_identical_races_agree_on_the_race_hash_every_tick` passes
/// whether or not these reach the hasher, because two identical runs agree
/// about state that is not hashed at all. Determinism is not coverage.
#[test]
fn both_recovery_dwells_move_the_race_hash() {
    let mut race = race_with_weapon_pads(Mode::SingleRace, enveloping_pad(), 1.0);
    race.tick(&PlayerInputs::none());

    // Slot 1 rather than 0: the player's entry in either counter is never
    // written, so a test on slot 0 would assert the hash sees a field the
    // simulation never moves.
    let before = race.core.sim.state_hash();
    race.core.sim.beneath_ticks[1] += 1;
    let after_lost = race.core.sim.state_hash();
    assert_ne!(
        before, after_lost,
        "the away-from-the-line dwell was invisible to the gate"
    );

    race.core.sim.stalled_ticks[1] += 1;
    let after_stalled = race.core.sim.state_hash();
    assert_ne!(
        after_lost, after_stalled,
        "the stopped-on-the-circuit dwell was invisible to the gate"
    );

    // What the first dwell counts depends on whether the craft left its
    // corridor, so the latch is state on the same terms.
    race.core.sim.beneath_wide[1] = !race.core.sim.beneath_wide[1];
    assert_ne!(
        after_stalled,
        race.core.sim.state_hash(),
        "the corridor latch was invisible to the gate"
    );

    let after_latch = race.core.sim.state_hash();
    race.core.sim.pinned[1].touched(oag_core::math::Vec3::X);
    assert_ne!(
        after_latch,
        race.core.sim.state_hash(),
        "the held-by-the-scenery dwell was invisible to the gate"
    );
}

/// Where a reset would put a craft back is race state: a crumb laid a tick
/// apart, or a speed latched differently, is a reset somewhere else at a
/// different speed (`crate::breadcrumbs`).
#[test]
fn the_reset_crumbs_move_the_race_hash() {
    let mut race = race_with_weapon_pads(Mode::SingleRace, enveloping_pad(), 1.0);
    race.tick(&PlayerInputs::none());
    let before = race.core.sim.state_hash();
    race.core.sim.breadcrumbs[1].push(Vec3::new(500.0, 0.0, 0.0));
    let after_push = race.core.sim.state_hash();
    assert_ne!(before, after_push, "a crumb was invisible to the gate");
    race.core.sim.breadcrumbs[1].lay(Vec3::ZERO, 80.0, 1.0, crate::breadcrumbs::NO_CRUMB_FLAG);
    assert_ne!(
        after_push,
        race.core.sim.state_hash(),
        "the latched speed was invisible to the gate"
    );
}

/// Two races from one seed driven with identical input agree on the whole
/// hash, tick for tick - not only at the end. A run that diverged and
/// converged again would pass a final-state comparison.
#[test]
fn two_identical_races_agree_on_the_race_hash_every_tick() {
    let mut a = race_with_weapon_pads(Mode::SingleRace, enveloping_pad(), 1.0);
    let mut b = race_with_weapon_pads(Mode::SingleRace, enveloping_pad(), 1.0);
    let (mut a_buttons, mut b_buttons) = (Buttons::new(), Buttons::new());

    for tick in 0..240 {
        // A varied script, so the run is not one long coast: fire on tick
        // 5, absorb on 90, thrust throughout.
        let mask = match tick {
            5 => CROSS | SQUARE,
            90 => CROSS | CIRCLE,
            _ => CROSS,
        };
        a.tick(&PlayerInputs::single(a_buttons.tick(mask)));
        b.tick(&PlayerInputs::single(b_buttons.tick(mask)));
        assert_eq!(
            a.core.sim.state_hash(),
            b.core.sim.state_hash(),
            "two identical races diverged on tick {tick}"
        );
    }
}

/// Firing a pickup moves the hash. Without this the two tests above would
/// pass over a scenario where nothing happened.
#[test]
fn the_race_hash_sees_a_pickup_being_spent() {
    let mut race = race_with_weapon_pads(Mode::SingleRace, enveloping_pad(), 1.0);
    let mut buttons = Buttons::new();
    race.tick(&PlayerInputs::single(buttons.tick(CROSS)));
    assert!(race.core.ship_pickup().is_some(), "nothing to spend");

    let held = race.core.sim.state_hash();
    race.tick(&PlayerInputs::single(buttons.tick(CROSS | SQUARE)));
    assert_ne!(held, race.core.sim.state_hash());
}

/// Two builds that hash one circuit differently refuse each other online, and the discs'
/// own values stand in `oag_pure`'s table: what is only derived from the circuit stays out.
#[test]
fn the_circuit_hash_reads_the_circuit_and_nothing_derived_from_it() {
    let race = race_with_a_grid();
    assert_eq!(race.core.sim.circuit_hash(), 0x0259_ae86_8fb9_8026);
}
