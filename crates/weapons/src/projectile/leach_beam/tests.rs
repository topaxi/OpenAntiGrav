//! What the LeachBeam's link, lifetime and transfer in [`super`] are asserted to
//! do. Split under the 200-line cap on inline test modules.

use super::*;
use crate::test_craft::Ship;
use oag_core::math::Vec3;
use oag_physics::DamageRules;
use oag_physics::damage::CraftState;

/// The Race table's own LeachBeam, as parsed off `pulse-psp-usa.chd` - see
/// `docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`.
fn stats() -> LeachBeamStats {
    LeachBeamStats {
        absorb: 10.0,
        lock_min_dist: 10.0,
        lock_max_dist: 200.0,
        damage: 0.1,
        repair: 0.1,
        slow_ship_factor: 0.8,
        range: 250.0,
        active_time: 3.0,
        energy_multiplier: 50.0,
    }
}

fn rules() -> DamageRules {
    DamageRules {
        weapons: true,
        damage: true,
        fixed: None,
        recovery: oag_physics::Recovery::PULSE,
    }
}

/// Two craft, both racing, `apart` units from each other on the x axis and
/// along the course, each with a shield pool part-drained so a repair has room
/// to land.
fn field(apart: f32) -> [Ship; MAX_SHIPS] {
    let mut ships: [Ship; MAX_SHIPS] = std::array::from_fn(|_| Ship::default());
    for (index, ship) in ships.iter_mut().enumerate().take(2) {
        ship.active = true;
        ship.handling.dimensions.shield = 100.0;
        ship.physics.shield = 50.0;
        ship.physics.body.position = Vec3::new(apart * index as f32, 0.0, 0.0);
        ship.standing.progress = Some(apart * index as f32);
    }
    ships
}

/// The course the craft race on, long enough that no test gap folds.
const COURSE: f32 = 5000.0;

const DT: f32 = 1.0 / 60.0;

#[test]
fn a_locked_beam_carries_its_authored_numbers() {
    let beam = Beam::locked(0, 1, &stats());
    assert_eq!(beam.owner, 0);
    assert_eq!(beam.target, 1);
    assert_eq!(beam.kind, Kind::Locked);
    assert_eq!(beam.range, 250.0);
    assert_eq!(beam.active_time, 3.0);
    assert!(beam.connected());
}

/// The whole of `LeachBeam_InitUnlocked`'s contribution: it does nothing, and
/// then it stops.
#[test]
fn a_beam_fired_with_no_lock_drains_nobody_and_expires_on_its_own_clock() {
    let mut ships = field(50.0);
    let mut beam = Beam::unlocked(0, &stats());
    let before = ships[1].physics.shield;

    let mut ticks = 0;
    loop {
        let report = beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
        ticks += 1;
        assert!(!report.drained, "an unlocked beam drained somebody");
        if report.retired {
            break;
        }
        assert!(ticks < 600, "an unlocked beam never expired");
    }

    assert_eq!(ships[1].physics.shield, before);
    // The age, not the tick count: `age` accumulates `dt`, so 45 additions of
    // `1.0 / 60.0` land a hair under `0.75` and the beam retires on the 46th.
    assert!(
        beam.age >= UNLOCKED_FIZZLE_SECONDS && beam.age < UNLOCKED_FIZZLE_SECONDS + DT,
        "fizzled at {} rather than {UNLOCKED_FIZZLE_SECONDS}",
        beam.age
    );
    assert!((44..=46).contains(&ticks), "fizzled after {ticks} ticks");
}

/// `energy_multiplier` is a one-shot on each half, so tick one is fifty times
/// tick two and tick three is the same as tick two.
#[test]
fn the_first_draining_tick_costs_the_multiplier_and_the_rest_do_not() {
    let mut ships = field(50.0);
    let mut beam = Beam::locked(0, 1, &stats());

    let victim_before = ships[1].physics.shield;
    let shooter_before = ships[0].physics.shield;
    beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
    let first_taken = victim_before - ships[1].physics.shield;
    let first_given = ships[0].physics.shield - shooter_before;

    let victim_mid = ships[1].physics.shield;
    let shooter_mid = ships[0].physics.shield;
    beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
    let second_taken = victim_mid - ships[1].physics.shield;
    let second_given = ships[0].physics.shield - shooter_mid;

    assert!(
        (first_taken - 5.0).abs() < 1e-4,
        "first tick took {first_taken}, not damage * energy_multiplier"
    );
    assert!(
        (first_given - 5.0).abs() < 1e-4,
        "first tick gave {first_given}, not repair * energy_multiplier"
    );
    assert!(
        (second_taken - 0.1).abs() < 1e-4,
        "second tick took {second_taken}, not the bare damage"
    );
    assert!(
        (second_given - 0.1).abs() < 1e-4,
        "second tick gave {second_given}, not the bare repair"
    );
}

/// The transfer is conservative on the Race table, which authors `damage` and
/// `repair` equal - so the field's total energy does not move while a beam
/// holds. Not a law of the weapon (Eliminator authors them apart); a check that
/// this build spends the two attributes on the two craft the right way round.
#[test]
fn what_the_victim_loses_the_shooter_gains_on_the_race_table() {
    let mut ships = field(50.0);
    let mut beam = Beam::locked(0, 1, &stats());
    let total_before = ships[0].physics.shield + ships[1].physics.shield;
    for _ in 0..10 {
        beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
    }
    let total_after = ships[0].physics.shield + ships[1].physics.shield;
    assert!(
        (total_before - total_after).abs() < 1e-3,
        "{total_before} became {total_after}"
    );
    assert!(ships[1].physics.shield < ships[0].physics.shield);
}

#[test]
fn a_target_that_pulls_beyond_range_breaks_the_link_and_the_beam_lingers() {
    let mut ships = field(50.0);
    let mut beam = Beam::locked(0, 1, &stats());
    assert!(
        beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink)
            .drained
    );

    ships[1].physics.body.position = Vec3::new(300.0, 0.0, 0.0);
    let report = beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
    assert!(report.disconnected, "300 units apart and still connected");
    assert!(!report.retired, "retired without lingering");
    assert!(!beam.connected());

    let broken_at = beam.disconnected_at.expect("a broken link records when");
    let mut ticks = 0;
    while !beam
        .advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink)
        .retired
    {
        ticks += 1;
        assert!(ticks < 600, "a disconnected beam never retired");
    }
    assert!(beam.age >= broken_at + DISCONNECT_LINGER_SECONDS);
}

/// A beam nobody breaks still lets go on `active_time`.
#[test]
fn a_held_link_lets_go_on_its_authored_active_time() {
    let mut ships = field(50.0);
    let mut beam = Beam::locked(0, 1, &stats());
    let mut drained_ticks = 0;
    loop {
        let report = beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
        if report.drained {
            drained_ticks += 1;
        }
        if report.disconnected {
            break;
        }
        assert!(beam.age < 10.0, "a beam outlived its active_time");
    }
    assert!(
        (beam.age - 3.0).abs() <= DT,
        "let go at {} rather than active_time",
        beam.age
    );
    // Every tick before the one that let go drained, none after (the rule, not the
    // accumulation drift, as above).
    assert!(
        (178..=180).contains(&drained_ticks),
        "drained on {drained_ticks} ticks of a three-second beam"
    );
}

/// `LeachBeam_Drain`'s first line: the *shooter*'s own shield stops the whole
/// transfer, not just its own half.
#[test]
fn a_shielded_shooter_leaches_nothing() {
    let mut ships = field(50.0);
    ships[0].physics.shield_pickup_timer = 1.0;
    let mut beam = Beam::locked(0, 1, &stats());
    let victim_before = ships[1].physics.shield;
    let shooter_before = ships[0].physics.shield;
    beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
    assert_eq!(ships[1].physics.shield, victim_before);
    assert_eq!(ships[0].physics.shield, shooter_before);
}

/// A shielded *target* is a disconnect, not a swallowed hit - the original
/// tests the target's shield in `LeachBeam_UpdatePool`'s link gate, before it
/// ever reaches the drain.
#[test]
fn a_shielded_target_breaks_the_link() {
    let mut ships = field(50.0);
    ships[1].physics.shield_pickup_timer = 1.0;
    let mut beam = Beam::locked(0, 1, &stats());
    let report = beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
    assert!(report.disconnected);
    assert!(!report.drained);
}

/// `Ship_ApplyPendingWeaponDamage`'s `kind == 7` arm: every draining tick
/// arms the victim's one-shot thrust scale with the authored `slowShipFactor`,
/// and the shooter's own throttle is untouched.
#[test]
fn every_draining_tick_arms_the_victims_thrust_scale_and_not_the_shooters() {
    let mut ships = field(50.0);
    let mut beam = Beam::locked(0, 1, &stats());

    for _ in 0..3 {
        // The composition root consumes it between ticks; model that.
        ships[1].pending_thrust_scale = 1.0;
        let report = beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
        assert!(report.drained);
        assert_eq!(ships[1].pending_thrust_scale, 0.8);
        assert_eq!(ships[0].pending_thrust_scale, 1.0);
    }
}

/// The arm sits inside the racing gate: a victim already blowing up takes no
/// damage from `Ship_Damage` and no throttle either.
#[test]
fn a_victim_that_is_not_racing_is_not_throttled() {
    let mut ships = field(50.0);
    ships[1].physics.craft_state = oag_physics::damage::CraftState::Destroyed;
    let mut beam = Beam::locked(0, 1, &stats());

    beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
    assert_eq!(ships[1].pending_thrust_scale, 1.0);
}

/// `LeachBeam_UpdatePool` breaks the link unless `Ship_State` is 1 for both
/// craft: a kill (Destroyed, then Eliminated) lets go of the beam.
#[test]
fn a_kill_breaks_the_link() {
    for state in [CraftState::Destroyed, CraftState::Eliminated] {
        let mut ships = field(50.0);
        let mut beam = Beam::locked(0, 1, &stats());
        assert!(
            beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink)
                .drained
        );
        ships[1].physics.craft_state = state;
        let report = beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
        assert!(report.disconnected, "{state:?} target kept the link");
        assert!(!report.drained);
    }
}

/// The same check on the shooter: a beam does not outlive its owner's death.
#[test]
fn a_dead_shooter_breaks_the_link() {
    let mut ships = field(50.0);
    let mut beam = Beam::locked(0, 1, &stats());
    ships[0].physics.craft_state = CraftState::Destroyed;
    assert!(
        beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink)
            .disconnected
    );
}

/// A broken link never re-forms: the respawned target is not drained again.
#[test]
fn a_respawned_target_is_not_drained() {
    let mut ships = field(50.0);
    let mut beam = Beam::locked(0, 1, &stats());
    ships[1].physics.craft_state = CraftState::Eliminated;
    assert!(
        beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink)
            .disconnected
    );
    ships[1].physics.craft_state = CraftState::Racing;
    let shield = ships[1].physics.shield;
    for _ in 0..10 {
        assert!(
            !beam
                .advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink)
                .drained
        );
    }
    assert_eq!(ships[1].physics.shield, shield);
    assert!(!beam.connected());
}

#[test]
fn a_trip_period_is_clamped_at_both_ends_and_linear_between() {
    use trip::{
        PERIOD_MAX_LENGTH, PERIOD_MAX_SECONDS, PERIOD_MIN_LENGTH, PERIOD_MIN_SECONDS, period,
    };
    assert_eq!(period(0.0), PERIOD_MIN_SECONDS);
    assert_eq!(period(PERIOD_MIN_LENGTH), PERIOD_MIN_SECONDS);
    assert_eq!(period(PERIOD_MAX_LENGTH), PERIOD_MAX_SECONDS);
    assert_eq!(period(10_000.0), PERIOD_MAX_SECONDS);
    // `LeachBall_Advance` takes the magnitude first.
    assert_eq!(period(-50.0), period(50.0));
    let midpoint = (PERIOD_MIN_LENGTH + PERIOD_MAX_LENGTH) / 2.0;
    let expected = (PERIOD_MIN_SECONDS + PERIOD_MAX_SECONDS) / 2.0;
    assert!((period(midpoint) - expected).abs() < 1e-6);
}

#[test]
fn a_trip_wraps_once_a_period_and_keeps_the_remainder() {
    let mut elapsed = 0.0;
    let ticks_per_period = (trip::PERIOD_MIN_SECONDS / DT).round() as u32;
    let mut wraps = 0;
    for _ in 0..ticks_per_period * 3 {
        if trip::advance(&mut elapsed, DT, trip::PERIOD_MIN_LENGTH) {
            wraps += 1;
            assert!(elapsed < DT + 1e-6, "elapsed {elapsed}");
        }
    }
    assert_eq!(wraps, 3);
}

/// **HD's cadence: a transfer once a ball trip, not once a tick.** Between
/// arrivals nothing moves; at each arrival `damage` leaves the victim (times
/// `energy_multiplier` the first time) and `repair` reaches the shooter. Two
/// craft 20 apart make the shortest trip, 0.3 s, 18 ticks, and the first trip
/// starts once the beam is held, 0.7 s (42 ticks) after the fire.
#[test]
fn a_per_trip_beam_moves_energy_only_when_the_ball_arrives() {
    let stats = LeachBeamStats {
        damage: 1.5,
        repair: 1.5,
        energy_multiplier: 2.0,
        ..stats()
    };
    let mut ships = field(trip::PERIOD_MIN_LENGTH);
    ships[1].physics.shield = 90.0;
    let mut beam = Beam::locked(0, 1, &stats).per_trip();
    let mut taken = Vec::new();
    for tick in 0..100 {
        let before = ships[1].physics.shield;
        let report = beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
        let lost = before - ships[1].physics.shield;
        assert_eq!(report.drained, lost > 0.0, "tick {tick}");
        if lost > 0.0 {
            taken.push((tick, lost));
        }
    }
    let ticks: Vec<_> = taken.iter().map(|(tick, _)| *tick).collect();
    assert_eq!(
        ticks,
        [59, 77, 95],
        "held at tick 42, then an arrival every 18 ticks"
    );
    assert!((taken[0].1 - 3.0).abs() < 1e-4, "first trip {}", taken[0].1);
    assert!(
        (taken[1].1 - 1.5).abs() < 1e-4,
        "second trip {}",
        taken[1].1
    );
}

/// The trip's length is the gap along the course, `0x000d0398`, not the
/// distance in space: two craft side by side across a hairpin, close in space
/// and far apart on the course, make the longest trip.
#[test]
fn the_trip_period_reads_the_track_gap_not_the_straight_distance() {
    let stats = stats();
    let mut ships = field(trip::PERIOD_MIN_LENGTH);
    ships[1].standing.progress = Some(400.0);
    let mut beam = Beam::locked(0, 1, &stats).per_trip();
    let mut arrivals = Vec::new();
    for tick in 0..163 {
        if beam
            .advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink)
            .drained
        {
            arrivals.push(tick);
        }
    }
    // Two seconds after the hold: two 1.0 s trips, where 20 units in space
    // would make six.
    assert_eq!(arrivals.len(), 2, "arrivals at ticks {arrivals:?}");
    assert!(
        arrivals[0] >= 101,
        "the first arrival a second into the hold, {arrivals:?}"
    );
}

#[test]
fn the_gap_folds_into_half_a_lap_either_way() {
    assert_eq!(trip::gap(Some(10.0), Some(30.0), 1000.0), 20.0);
    assert_eq!(trip::gap(Some(30.0), Some(10.0), 1000.0), -20.0);
    // Either side of the line: the target just past it, the shooter just short.
    assert_eq!(trip::gap(Some(990.0), Some(5.0), 1000.0), 15.0);
    assert_eq!(trip::gap(Some(5.0), Some(990.0), 1000.0), -15.0);
    assert_eq!(
        trip::gap(None, Some(5.0), 1000.0),
        1000.0,
        "not located: the course length"
    );
}

/// No transfer before the beam is held: the ball's clock starts with state 4
/// (`trip::HELD_AFTER_SECONDS`), so nothing drains during the ball's flight
/// and the reveal, however short the trip.
#[test]
fn nothing_drains_before_the_beam_is_held() {
    let mut ships = field(trip::PERIOD_MIN_LENGTH);
    let mut beam = Beam::locked(0, 1, &stats()).per_trip();
    let before_held = (trip::HELD_AFTER_SECONDS / DT) as u32;
    for tick in 0..before_held {
        let report = beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
        assert!(!report.drained, "tick {tick}");
    }
    assert_eq!(beam.trip, Some(0.0), "the ball's clock has not started");
}

/// The firer's `weapon_damage_multiplier` scales what the victim loses and not what the firer
/// is repaid, and the victim's own is not read.
#[test]
fn the_firers_damage_multiplier_scales_the_drain_and_not_the_repair() {
    let tick = |firer: f32, victim: f32| {
        let mut ships = field(50.0);
        ships[0].damage_multiplier = firer;
        ships[1].damage_multiplier = victim;
        let mut beam = Beam::locked(0, 1, &stats());
        beam.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
        (
            50.0 - ships[1].physics.shield,
            ships[0].physics.shield - 50.0,
        )
    };
    let (taken, given) = tick(1.0, 1.0);
    assert!((taken - 5.0).abs() < 1e-4 && (given - 5.0).abs() < 1e-4);
    let (taken, given) = tick(0.5, 1.0);
    assert!((taken - 2.5).abs() < 1e-4, "took {taken}");
    assert!((given - 5.0).abs() < 1e-4, "repaid {given}");
    let (taken, _) = tick(1.0, 0.5);
    assert!(
        (taken - 5.0).abs() < 1e-4,
        "the victim's multiplier was read"
    );
}

/// 2048's own events raise the firer's Shield with the beam: the drain goes on under it, where
/// the other events stop it.
#[test]
fn the_firers_own_shield_stops_the_drain_only_where_a_shield_ends_the_link() {
    let taken = |law| {
        let mut ships = field(50.0);
        ships[0].physics.shield_pickup_timer = 3.0;
        let before = ships[1].physics.shield;
        Beam::locked(0, 1, &stats()).advance(&mut ships, 2, rules(), COURSE, DT, law);
        before - ships[1].physics.shield
    };
    assert_eq!(taken(ShieldLaw::EndsLink), 0.0);
    assert!(taken(ShieldLaw::HoldsLink) > 0.0);
}

/// A target that raises its Shield breaks the link on every event but 2048's own, where it loses
/// nothing, the firer gains nothing, and the drain comes back when the Shield ends.
#[test]
fn a_shielded_target_holds_the_link_only_where_the_law_says_so() {
    let mut ships = field(50.0);
    ships[1].physics.shield_pickup_timer = 1.0;
    let before = [ships[0].physics.shield, ships[1].physics.shield];
    let mut broken = Beam::locked(0, 1, &stats());
    broken.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::EndsLink);
    assert!(!broken.connected());

    let mut held = Beam::locked(0, 1, &stats());
    held.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::HoldsLink);
    assert!(held.connected());
    assert_eq!([ships[0].physics.shield, ships[1].physics.shield], before);

    ships[1].physics.shield_pickup_timer = 0.0;
    held.advance(&mut ships, 2, rules(), COURSE, DT, ShieldLaw::HoldsLink);
    assert!(
        ships[1].physics.shield < before[1],
        "the drain never came back"
    );
}
