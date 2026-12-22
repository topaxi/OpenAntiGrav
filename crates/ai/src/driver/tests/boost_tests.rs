//! [`Driver::affords_boost`]: the gate an opponent's Turbo is fired on.

use super::*;
use crate::SpeedPlan;

/// `peak` for `ticks` from the start of `line`, on `plan`, with this
/// project's tuning, no hull ceiling and no hull weight.
fn affords(line: &Line, plan: Option<&SpeedPlan>, peak: f32, ticks: f32) -> bool {
    affords_weighed(line, plan, peak, ticks, None)
}

/// [`affords`] for a hull of `gravity`.
fn affords_weighed(
    line: &Line,
    plan: Option<&SpeedPlan>,
    peak: f32,
    ticks: f32,
    gravity: Option<crate::Gravity>,
) -> bool {
    let tuning = Tuning::default();
    Driver::default().affords_boost(
        &Context {
            air_trim: 0.0,
            pack_lead: None,
            line,
            tuning: &tuning,
            pilot: &Pilot::BALANCED,
            field: &Field::EMPTY,
            yaw_ceiling: None,
            airbrakes: None,
            plan,
        },
        peak,
        ticks,
        gravity,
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

/// The website's ship: grounded gravity 30, airborne 90 (`oag_raceplay::track_race::ship`).
const SITE_GRAVITY: crate::Gravity = crate::Gravity {
    grounded: 30.0,
    flight: 90.0,
};

/// A road that climbs at 0.25 radians, then crests over 357 units back to level (curvature
/// 0.0007: the website circuit's lead-out out of its loop, measured off its line), turning `bend` radians per unit
/// to the right from the crest on, with a corridor 12 units either side.
fn crest_line(bend: f32) -> Line {
    const STEP: f32 = 5.0;
    let mut points = Vec::new();
    let mut lateral = Vec::new();
    let (mut at, mut heading) = (Vec3::ZERO, 0.0f32);
    for k in 0..400 {
        let s = k as f32 * STEP;
        let climb = if s < 100.0 {
            0.0
        } else if s < 200.0 {
            0.25 * (s - 100.0) / 100.0
        } else if s < 300.0 {
            0.25
        } else {
            (0.25 * (1.0 - (s - 300.0) / 357.0)).max(0.0)
        };
        if s >= 300.0 {
            heading += bend * STEP;
        }
        let forward = Vec3::new(heading.sin(), 0.0, -heading.cos());
        points.push(at);
        lateral.push(Frame {
            lateral: forward.cross(Vec3::Y).normalize_or_zero(),
            left: -12.0,
            right: 12.0,
        });
        at += forward * (STEP * climb.cos()) + Vec3::Y * (STEP * climb.sin());
    }
    Line::with_corridor(points, lateral)
}

/// A boost that leaves the road over a crest is refused where the road turns under the
/// flight: the craft flies straight and comes down further off the line than the corridor
/// is wide. The corner model
/// alone affords it (both the crest and the bend are gentle), which is how a Turbo fired out
/// of the website circuit's loop put a craft over the wall beyond the lead-out.
#[test]
fn a_boost_that_flies_a_crest_off_a_turning_road_is_refused() {
    let line = crest_line(1.0 / 2000.0);
    let plan = SpeedPlan::unlimited(&line);
    assert!(affords(&line, Some(&plan), 380.0, 90.0));
    assert!(!affords_weighed(
        &line,
        Some(&plan),
        380.0,
        90.0,
        Some(SITE_GRAVITY)
    ));
}

/// The same crest at a speed the road holds, or on a road that runs straight on, affords the
/// boost: the check refuses a flight that comes down off the road, not every hop.
#[test]
fn a_crest_the_road_holds_or_lands_on_affords_the_boost() {
    let turning = crest_line(1.0 / 2000.0);
    let plan = SpeedPlan::unlimited(&turning);
    assert!(affords_weighed(
        &turning,
        Some(&plan),
        180.0,
        90.0,
        Some(SITE_GRAVITY)
    ));
    let straight_on = crest_line(0.0);
    let plan = SpeedPlan::unlimited(&straight_on);
    assert!(affords_weighed(
        &straight_on,
        Some(&plan),
        380.0,
        90.0,
        Some(SITE_GRAVITY)
    ));
}
