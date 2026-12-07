//! [`Driver::affords_boost`]: the gate an opponent's Turbo is fired on.

use super::*;
use crate::SpeedPlan;

/// `peak` for `ticks` from the start of `line`, on `plan`, with this
/// project's tuning and no hull ceiling.
fn affords(line: &Line, plan: Option<&SpeedPlan>, peak: f32, ticks: f32) -> bool {
    let tuning = Tuning::default();
    Driver::default().affords_boost(
        &Context {
            air_trim: 0.0,
            line,
            tuning: &tuning,
            pilot: &Pilot::BALANCED,
            field: &Field::EMPTY,
            yaw_ceiling: None,
            plan,
        },
        peak,
        ticks,
    )
}

#[test]
fn a_straight_with_no_braking_ahead_affords_a_boost() {
    let line = straight();
    let plan = SpeedPlan::unlimited(&line);
    assert!(affords(&line, Some(&plan), 300.0, 60.0));
    assert!(affords(&line, None, 300.0, 60.0));
}

/// The plan's braking zone is the refusal the corner model alone missed: a
/// straight line with a target of 80 halfway down it.
#[test]
fn a_braking_zone_inside_the_boosted_stretch_refuses_it() {
    let line = straight();
    let plan = SpeedPlan::unlimited(&line).with_target(30, 80.0);
    // 300 for 60 ticks covers 300 units, sample 30 is 300 units in.
    assert!(!affords(&line, Some(&plan), 300.0, 61.0));
    // Short of it, the same plan affords the boost.
    assert!(affords(&line, Some(&plan), 300.0, 30.0));
}

/// The corner model still refuses where a plan reads unbounded: a plan's
/// target is infinite wherever its search never had to slow.
#[test]
fn a_corner_refuses_a_boost_even_on_an_unbounded_plan() {
    let line = right_hand_corner(60.0);
    let plan = SpeedPlan::unlimited(&line);
    assert!(!affords(&line, Some(&plan), 300.0, 30.0));
}

/// A takeoff inside the boosted stretch refuses it: a boost carried onto a jump's lip flies
/// the craft past the landing. Past the takeoff, the same straight affords it again.
#[test]
fn a_takeoff_inside_the_boosted_stretch_refuses_it() {
    let points: Vec<Vec3> = (0..200)
        .map(|step| Vec3::new(0.0, 0.0, -10.0 * step as f32))
        .collect();
    // No floor under samples 100 to 149, so the run-up before sample 100 is a takeoff.
    let unsupported = (0..200).map(|step| (100..150).contains(&step)).collect();
    let line = Line::new(points).with_unsupported(unsupported);
    assert!(line.is_takeoff(99));
    let plan = SpeedPlan::unlimited(&line);
    // 300 for 60 ticks covers 300 units from sample 0: short of the run-up.
    assert!(affords(&line, Some(&plan), 300.0, 60.0));
    // 300 for 200 ticks covers 1,000 units, across the run-up.
    assert!(!affords(&line, Some(&plan), 300.0, 200.0));
}
