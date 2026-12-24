//! The speed plan on a synthetic stadium: two straights and two hairpins on a
//! flat floor, no disc image anywhere.
//!
//! **The hull and the circuit are invented**, round numbers in the shape of
//! `tests/closed_loop_real_geometry.rs`'s own fixture, per ADR-0006. With no
//! walls on a plane, "failure" here is the [`Course::off_line`] excursion: a
//! craft that runs wide of the hairpin by more than that. The disc-backed half
//! is `crates/raceplay/tests/speed_plan_ground_truth.rs`.

use oag_core::math::{Quat, Vec3, sin_cos};
use oag_physics::{
    Body, Environment, Handling, Ray, RaycastHit, Raycaster, ShipState, Surface, params,
};

use super::*;

/// An infinite horizontal floor at `y = 0`.
struct Plane;

impl Raycaster for Plane {
    fn raycast(&self, ray: Ray, _skip: Option<u32>, _include_reset: bool) -> Option<RaycastHit> {
        if ray.direction.y >= -1.0e-4 {
            return None;
        }
        let distance = ray.origin.y / -ray.direction.y;
        if distance < 0.0 || distance > ray.length {
            return None;
        }
        Some(RaycastHit {
            point: ray.origin + ray.direction * distance,
            normal: Vec3::Y,
            distance,
            surface: Surface::Floor,
            vertex_scalar: 1.0,
            collider: 0,
            triangle: None,
        })
    }

    fn raycast_all(
        &self,
        ray: Ray,
        skip: Option<u32>,
        include_reset: bool,
        out: &mut [Option<RaycastHit>],
    ) -> usize {
        match (self.raycast(ray, skip, include_reset), out.first_mut()) {
            (Some(hit), Some(slot)) => {
                *slot = Some(hit);
                1
            }
            _ => 0,
        }
    }
}

/// A craft that can drive and brake, with invented numbers.
fn handling() -> Handling {
    Handling {
        engine: params::Engine {
            accelcap: 60.0,
            amount: 1.0,
            ..Default::default()
        },
        turning: params::Turning {
            amount: 1.0,
            gain: 400.0,
            falloff: 400.0,
        },
        antigrav: params::Antigrav {
            grip_ground: 40.0,
            grip_air: 2.0,
            ride_height: 10.0,
            rebound: 1.0,
            ..Default::default()
        },
        physical: params::Physical {
            mass: 1.0,
            normal_gravity: 20.0,
            track_gravity: 20.0,
            ..Default::default()
        },
        dimensions: params::Dimensions {
            width: 4.0,
            height: 2.0,
            length: 8.0,
            shield: 100.0,
            ..Default::default()
        },
        airbrake: params::Airbrake {
            amount: 0.0005,
            drag: 1.0,
            gain: 400.0,
            falloff: 400.0,
            turn: 2.0,
            slidegrip: 0.004,
            sideshift: 20.0,
        },
        brakes: params::Brakes {
            amount: -0.4,
            gain: 400.0,
            falloff: 400.0,
        },
        ..Handling::ZERO
    }
}

/// The tuning this invented craft is steered with: the closed-loop fixture's.
fn tuning() -> Tuning {
    Tuning {
        lateral_accel: 55.0,
        ..Tuning::default()
    }
}

/// How far wide of its line the craft may run before the plan calls it off.
const OFF_LINE: f32 = 15.0;

/// A stadium: straights of `straight`, hairpins of `radius`. Built through
/// `oag_core::math::sin_cos`, so the fixture is the same bits everywhere. The
/// platform gate is
/// `tests/determinism.rs`; `a_build_is_bit_identical_twice` below only checks
/// that two builds in one process agree.
fn stadium(radius: f32, straight: f32) -> Line {
    let spacing = 2.5f32;
    let mut points = Vec::new();
    let half = straight * 0.5;
    let steps = (straight / spacing) as usize;
    for step in 0..steps {
        points.push(Vec3::new(
            radius,
            0.0,
            -half + straight * step as f32 / steps as f32,
        ));
    }
    let arc = (std::f32::consts::PI * radius / spacing) as usize;
    for step in 0..arc {
        let (s, c) = sin_cos(std::f32::consts::PI * step as f32 / arc as f32);
        points.push(Vec3::new(radius * c, 0.0, half + radius * s));
    }
    for step in 0..steps {
        points.push(Vec3::new(
            -radius,
            0.0,
            half - straight * step as f32 / steps as f32,
        ));
    }
    for step in 0..arc {
        let (s, c) = sin_cos(std::f32::consts::PI * (1.0 + step as f32 / arc as f32));
        points.push(Vec3::new(radius * c, 0.0, -half + radius * s));
    }
    Line::new(points)
}

/// A craft at rest on the line at `index`, nose along it.
fn placed(line: &Line, index: usize) -> ShipState {
    let handling = handling();
    let here = line.point(index);
    let heading = (line.point(index + 1) - here).normalize_or_zero();
    let mut state = ShipState {
        body: Body {
            position: here + Vec3::Y * handling.antigrav.ride_height * 0.5,
            orientation: Quat::from_rotation_arc(Vec3::NEG_Z, heading),
            mass: handling.physical.mass,
            ..Body::default()
        },
        ..ShipState::default()
    };
    oag_physics::damage::reset(&mut state, &handling.dimensions);
    state
}

fn craft(line: &Line) -> Craft {
    Craft {
        handling: handling(),
        start: placed(line, 0),
        start_index: 0,
    }
}

thread_local! {
    /// [`Course::drive_again`] for every course this thread's tests make.
    static DRIVE_AGAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `f` with every run from the grid driven in full.
fn driving_again<T>(f: impl FnOnce() -> T) -> T {
    DRIVE_AGAIN.set(true);
    let out = f();
    DRIVE_AGAIN.set(false);
    out
}

/// Builds the plan for a stadium.
fn build_on(line: &Line) -> (SpeedPlan, Report) {
    let respawn = |index: usize| placed(line, index);
    let course = Course {
        line,
        samples: &[],
        raycaster: &Plane,
        env: Environment::default(),
        dt: 1.0 / 60.0,
        off_line: OFF_LINE,
        respawn: &respawn,
        reset: &|_, _, _| false,
        max_airborne: f32::INFINITY,
        beneath: f32::INFINITY,
        beneath_ticks: 0,
        pad: &|_, _| None,
        drive_again: DRIVE_AGAIN.get(),
    };
    SpeedPlan::build(&course, &craft(line), &tuning())
}

/// Runs `plan`'s own verification lap pair and returns its report.
fn verify(line: &Line, plan: &SpeedPlan) -> Report {
    let respawn = |index: usize| placed(line, index);
    let course = Course {
        line,
        samples: &[],
        raycaster: &Plane,
        env: Environment::default(),
        dt: 1.0 / 60.0,
        off_line: OFF_LINE,
        respawn: &respawn,
        reset: &|_, _, _| false,
        max_airborne: f32::INFINITY,
        beneath: f32::INFINITY,
        beneath_ticks: 0,
        pad: &|_, _| None,
        drive_again: DRIVE_AGAIN.get(),
    };
    let craft = craft(line);
    let yaw = crate::hull_yaw_ceiling(&craft.handling, &craft.start.body);
    let mut report = Report::default();
    plan.clone().verify(
        &course,
        &craft,
        &tuning(),
        yaw,
        &mut report,
        1.0,
        &mut driven::Driven::default(),
    );
    report
}

fn tight() -> Line {
    stadium(50.0, 1500.0)
}

#[test]
fn full_throttle_runs_wide_of_the_hairpins() {
    // The premise every other test leans on: without a plan the craft does not
    // get round. If this ever passes clean, the fixture stopped testing anything.
    let line = tight();
    let report = verify(&line, &SpeedPlan::unlimited(&line));
    assert!(
        report.verify_failures > 0,
        "an unplanned craft got round clean, so the fixture is too easy: {report:?}"
    );
}

#[test]
fn the_built_plan_gets_round_clean() {
    let line = tight();
    let (plan, report) = build_on(&line);
    assert_eq!(report.verify_failures, 0, "{report:?}");
    assert!(report.unresolved.is_empty(), "{report:?}");
    assert!(report.verify_lap_ticks.is_some(), "{report:?}");
    // Re-verified from outside the build, so the report is not the only witness.
    assert_eq!(verify(&line, &plan).verify_failures, 0);
}

#[test]
fn the_plan_limits_the_hairpins_and_not_the_straights() {
    let line = tight();
    let (plan, _) = build_on(&line);
    let n = line.len();
    let straight = (1500.0 / 2.5) as usize;
    let arc = n / 2 - straight;
    let apex = straight + arc / 2;
    assert!(
        plan.ceiling(apex).is_finite(),
        "the first hairpin's apex is unlimited"
    );
    // Mid-straight the plan asks for a speed far past the hairpin's: the
    // straight is driven flat out, not at a corner speed.
    let mid = straight / 3;
    assert!(
        plan.target(mid) > 3.0 * plan.ceiling(apex),
        "mid-straight target {} against apex ceiling {}",
        plan.target(mid),
        plan.ceiling(apex)
    );
}

#[test]
fn the_backward_pass_brakes_before_the_corner_not_in_it() {
    let line = tight();
    let (plan, _) = build_on(&line);
    // The first sample with a finite ceiling is where the learned limit
    // starts; the braking zone is the stretch before it whose target is
    // finite only because of the backward pass.
    // Searched from mid-straight: the far hairpin's exit wraps onto sample 0.
    let straight = (1500.0 / 2.5) as usize;
    let first_limit = (straight / 2..line.len())
        .find(|&i| plan.ceiling(i).is_finite())
        .expect("a hairpin is limited");
    let before = first_limit - 5;
    assert!(plan.ceiling(before).is_infinite());
    assert!(
        plan.target(before).is_finite(),
        "nothing brakes ahead of the first limited sample"
    );
    let zone: Vec<f32> = (before - 20..=first_limit)
        .map(|i| plan.target(i))
        .collect();
    assert!(
        zone.windows(2).all(|pair| pair[1] <= pair[0]),
        "the braking zone is not monotone: {zone:?}"
    );
}

#[test]
fn the_backward_pass_is_the_braking_law_and_nothing_else() {
    // One limited sample on an otherwise free line: every sample before it
    // reads `v0^2 = v1^2 + 2 a ds` off the one after, with `a` the table's,
    // until the speed is past anything the table could brake from.
    let line = stadium(50.0, 1500.0);
    let mut plan = SpeedPlan::unlimited(&line);
    // A strong, flat brake, so the zone ends well inside the ring.
    let mut sum = [0.0f32; 64];
    let mut count = [0u32; 64];
    sum[0] = 1000.0;
    count[0] = 1;
    plan.decel = Decel::from_samples(&sum, &count);
    let at = 400;
    plan.ceiling[at] = 30.0;
    plan.derive_targets();
    assert_eq!(plan.target(at), 30.0);
    assert!(
        plan.target(at + 1).is_infinite(),
        "braking leaks past the limit"
    );
    for i in (at - 50..at).rev() {
        let next = plan.target(i + 1);
        let a = plan.decel().at(next);
        let expected = (next * next + 2.0 * a * plan.spacing[i]).sqrt();
        assert_eq!(plan.target(i).to_bits(), expected.to_bits(), "sample {i}");
    }
    // And a held sample neither brakes nor is braked through.
    plan.hold[at - 10] = true;
    plan.derive_targets();
    assert!(plan.target(at - 10).is_infinite());
    assert!(plan.target(at - 11).is_infinite());
    assert!(plan.target(at - 9).is_finite());
}

#[test]
fn a_build_is_bit_identical_twice() {
    let line = tight();
    let (a, ra) = build_on(&line);
    let (b, rb) = build_on(&line);
    let bits = |plan: &SpeedPlan| -> Vec<u32> {
        (0..plan.len())
            .flat_map(|i| [plan.ceiling(i).to_bits(), plan.target(i).to_bits()])
            .collect()
    };
    assert_eq!(bits(&a), bits(&b));
    assert_eq!(ra, rb);
}

/// A run that reads back what the run before it drove (`driven`) learns the
/// plan and the report, step counts included, that driving every run in full
/// does: a build on three stadiums, and the plan adapted to a slower hull.
#[test]
fn reading_a_run_back_learns_the_plan_driving_it_again_does() {
    for line in [tight(), stadium(30.0, 600.0), stadium(120.0, 900.0)] {
        let read_back = build_on(&line);
        let driven = driving_again(|| build_on(&line));
        assert_eq!(read_back, driven);
        let slow = slower_turning(&line, 0.6);
        let adapt = || {
            on_course(&line, |course| {
                read_back.0.adapt(course, &slow, &tuning(), STEP_BUDGET)
            })
        };
        assert_eq!(adapt(), driving_again(adapt));
    }
}

/// A rescued tick on a multiple of `CHECK_EVERY` leaves two marks, the run as
/// the tick left it and the run as put back. A verification reads the record
/// back through the rescue, a learning pass only up to the failure, and once a
/// rewind has landed on the first mark the tick is no longer one a
/// verification would repeat: it would put the craft back, the record did not.
#[test]
fn a_rewind_onto_the_mark_before_a_rescue_is_not_read_back_as_rescued() {
    let line = tight();
    on_course(&line, |course| {
        let craft = craft(&line);
        let yaw = crate::hull_yaw_ceiling(&craft.handling, &craft.start.body);
        let plan = SpeedPlan::unlimited(&line);
        let mut run = SpeedPlan::start_run(&craft);
        let mut known = driven::Driven::default();
        known.begin(run);
        for tick in 1..=CHECK_EVERY {
            let (_, mut lived) = course.lived(&mut run, &craft, &tuning(), yaw, |_| (1.0, 0.0));
            if tick == CHECK_EVERY {
                lived.failure = Some(Failure::Stalled);
            }
            known.push(lived, &run);
        }
        let left = run;
        let mut put_back = run;
        put_back.progress += RESPAWN_SKIP as i64;
        known.respawn(put_back);
        let keep = |known: &driven::Driven, reader| {
            let run = known
                .clone()
                .keep_for(&plan, course, 1.0, NEVER_STUCK, u64::MAX, reader)
                .expect("a record from the grid");
            (run.tick, run.progress)
        };
        assert_eq!(
            keep(&known, driven::Reader::Verify),
            (CHECK_EVERY, put_back.progress)
        );
        assert_eq!(keep(&known, driven::Reader::Learn).0, 0);

        let back = known.rewind(left.progress);
        assert_eq!((back.tick, back.progress), (CHECK_EVERY, left.progress));
        assert_eq!(keep(&known, driven::Reader::Verify).0, 0);
    });
}

#[test]
fn the_follower_brakes_in_proportion_and_never_while_under() {
    assert_eq!(longitudinal(50.0, 60.0), (1.0, 0.0));
    assert_eq!(longitudinal(60.0, 60.0), (1.0, 0.0));
    let (thrust, brake) = longitudinal(61.0, 60.0);
    assert_eq!(thrust, 0.0);
    assert!(brake > 0.0 && brake < 1.0);
    assert_eq!(longitudinal(90.0, 60.0), (0.0, 1.0));
    assert_eq!(longitudinal(10.0, f32::INFINITY), (1.0, 0.0));
}

#[test]
fn a_brake_keeps_the_differential_it_is_folded_with() {
    // `right - left` survives whole whatever the brake, so the yaw the driver
    // asked for is not traded away for the deceleration.
    for brake in [0.0f32, 0.3, 0.9, 1.0] {
        for differential in [-0.6f32, 0.0, 0.25] {
            let (left, right) = airbrakes(brake, differential);
            assert!(
                (right - left - differential).abs() < 1e-6,
                "{brake} {differential}"
            );
            assert!((0.0..=1.0).contains(&left) && (0.0..=1.0).contains(&right));
        }
    }
}

#[test]
fn an_unmeasured_speed_borrows_the_nearest_measured_one_below() {
    let mut sum = [0.0f32; 64];
    let mut count = [0u32; 64];
    sum[5] = 100.0;
    count[5] = 2;
    sum[9] = 300.0;
    count[9] = 3;
    let decel = Decel::from_samples(&sum, &count);
    assert_eq!(decel.at(55.0), 50.0 * 0.8);
    assert_eq!(decel.at(75.0), 50.0 * 0.8);
    assert_eq!(decel.at(95.0), 100.0 * 0.8);
    assert_eq!(decel.at(500.0), 100.0 * 0.8);
    assert_eq!(decel.at(5.0), 50.0 * 0.8);
    assert_eq!(
        Decel::from_samples(&[0.0; 64], &[0; 64]),
        Decel::FALLBACK,
        "nothing measured is the fallback"
    );
}

/// A craft at `speed` along the stadium's first straight.
fn moving(line: &Line, speed: f32) -> ShipState {
    let mut state = placed(line, 10);
    let heading = (line.point(11) - line.point(10)).normalize_or_zero();
    state.body.linear_velocity = heading * speed;
    state
}

#[test]
fn a_driver_on_a_plan_brakes_for_the_plan_and_not_without_it() {
    // The wiring: `Context::plan` is what decides the longitudinal controls
    // when it is there. A straight the corner model would take flat out, with
    // a plan that says 20, is braked for; the same plan unlimited is not.
    let line = tight();
    let tuning = tuning();
    let state = moving(&line, 60.0);
    let mut slow = SpeedPlan::unlimited(&line);
    slow.ceiling.fill(20.0);
    slow.derive_targets();

    let drive = |plan: Option<&SpeedPlan>| {
        let mut driver = Driver {
            index: 10,
            ..Driver::default()
        };
        driver.drive(
            &state,
            &Context {
                plan,
                ..Context::new(&line, &tuning)
            },
        )
    };
    let braked = drive(Some(&slow));
    assert_eq!(braked.thrust, 0.0);
    assert!(braked.airbrake_left > 0.0 && braked.airbrake_right > 0.0);

    let free = drive(Some(&SpeedPlan::unlimited(&line)));
    assert_eq!(free.thrust, 1.0);
    assert_eq!(
        drive(None).thrust,
        1.0,
        "the corner model brakes on a straight"
    );
}

#[test]
fn a_plan_of_a_different_line_is_ignored() {
    // A plan whose length is not the line's was built for another layout, and
    // following it would brake at the wrong places.
    let line = tight();
    let tuning = tuning();
    let state = moving(&line, 60.0);
    let other = stadium(40.0, 300.0);
    let mut wrong = SpeedPlan::unlimited(&other);
    wrong.ceiling.fill(20.0);
    wrong.derive_targets();
    let mut driver = Driver {
        index: 10,
        ..Driver::default()
    };
    let controls = driver.drive(
        &state,
        &Context {
            plan: Some(&wrong),
            ..Context::new(&line, &tuning)
        },
    );
    assert_eq!(controls.thrust, 1.0);
}

#[test]
fn a_lower_level_holds_its_share_of_the_plans_pace_on_a_straight() {
    // An unlimited plan whose verification did 60 here: an Ace at 60 holds
    // the throttle, a level with a 0.88 pace share brakes to it.
    let line = tight();
    let state = moving(&line, 60.0);
    let mut plan = SpeedPlan::unlimited(&line);
    plan.pace.fill(60.0);
    let drive = |level: crate::Difficulty| {
        let tuning = level.tune(&tuning());
        let mut driver = Driver {
            index: 10,
            ..Driver::default()
        };
        driver.drive(
            &state,
            &Context {
                plan: Some(&plan),
                ..Context::new(&line, &tuning)
            },
        )
    };
    assert_eq!(drive(crate::Difficulty::Ace).thrust, 1.0);
    assert_eq!(drive(crate::Difficulty::Elite).thrust, 1.0);
    let novice = drive(crate::Difficulty::Novice);
    assert_eq!(novice.thrust, 0.0);
    assert!(novice.airbrake_left > 0.0);
}

/// `f` on the stadium course `build_on` drives.
fn on_course<T>(line: &Line, f: impl FnOnce(&Course<'_, Plane>) -> T) -> T {
    let respawn = |index: usize| placed(line, index);
    let course = Course {
        line,
        samples: &[],
        raycaster: &Plane,
        env: Environment::default(),
        dt: 1.0 / 60.0,
        off_line: OFF_LINE,
        respawn: &respawn,
        reset: &|_, _, _| false,
        max_airborne: f32::INFINITY,
        beneath: f32::INFINITY,
        beneath_ticks: 0,
        pad: &|_, _| None,
        drive_again: DRIVE_AGAIN.get(),
    };
    f(&course)
}

/// The fixture's hull, turning at `share` of its rate.
fn slower_turning(line: &Line, share: f32) -> Craft {
    let mut craft = craft(line);
    craft.handling.turning.amount *= share;
    craft
}

#[test]
fn a_plan_adapted_to_its_own_hull_is_the_same_plan() {
    let line = tight();
    let (plan, _) = build_on(&line);
    let (adapted, report) = on_course(&line, |course| {
        plan.adapt(course, &craft(&line), &tuning(), STEP_BUDGET)
    });
    assert_eq!(report.passes, 0, "{report:?}");
    assert_eq!(report.verify_failures, 0, "{report:?}");
    assert_eq!(adapted, plan);
}

#[test]
fn a_slower_turning_hull_adapts_the_plan_to_a_clean_lap() {
    let line = tight();
    let (plan, _) = build_on(&line);
    let slow = slower_turning(&line, 0.6);
    let yaw = crate::hull_yaw_ceiling(&slow.handling, &slow.start.body);
    // The premise: the plan as learned puts the slower hull off its line.
    let as_learned = on_course(&line, |course| {
        let mut report = Report::default();
        plan.clone().verify(
            course,
            &slow,
            &tuning(),
            yaw,
            &mut report,
            1.0,
            &mut driven::Driven::default(),
        );
        report
    });
    assert!(as_learned.verify_failures > 0, "{as_learned:?}");
    let (adapted, report) = on_course(&line, |course| {
        plan.adapt(course, &slow, &tuning(), STEP_BUDGET)
    });
    assert_eq!(report.verify_failures, 0, "{report:?}");
    assert_eq!(report.verify_respawns, 0, "{report:?}");
    assert_eq!(adapted.learned_yaw(), Some(yaw));
    let total = |plan: &SpeedPlan| {
        (0..plan.len())
            .map(|i| plan.ceiling(i).min(UNLIMITED))
            .sum::<f32>()
    };
    assert!(
        total(&adapted) < total(&plan),
        "nothing was lowered for the slower hull"
    );
}

#[test]
fn a_slower_turning_hull_follows_a_plan_at_the_ratio_of_the_yaw_ceilings() {
    let line = tight();
    let (plan, _) = build_on(&line);
    let learned = plan.learned_yaw().expect("a built plan knows its hull");
    assert_eq!(plan.share_for(Some(learned * 0.5)), 0.5);
    assert_eq!(plan.share_for(Some(learned * 2.0)), 1.0);
    assert_eq!(plan.share_for(None), 1.0);
    assert_eq!(SpeedPlan::unlimited(&line).share_for(Some(0.1)), 1.0);
}

#[test]
fn a_plan_followed_at_a_lower_share_multiplies_the_yaw_ratio() {
    let line = tight();
    let (plan, _) = build_on(&line);
    let learned = plan.learned_yaw().expect("a built plan knows its hull");
    let lowered = plan.at_share(0.5);
    assert_eq!(lowered.share_for(Some(learned * 0.5)), 0.25);
    assert_eq!(lowered.share_for(Some(learned * 2.0)), 0.5);
    assert_eq!(
        plan.share_for(Some(learned * 0.5)),
        0.5,
        "the original is untouched"
    );
}

fn trace(index: u32, airborne: bool, beneath: bool, full: bool) -> Trace {
    Trace {
        tick: 0,
        index,
        speed: 100.0,
        airborne,
        beneath,
        full,
    }
}

#[test]
fn the_trace_keeps_the_road_a_craft_left_through_a_long_fall() {
    let mut recent = Vec::new();
    for index in 0..400 {
        push_trace(&mut recent, trace(index, false, false, true));
    }
    assert!(
        recent.len() <= LOOKBACK_TICKS * 6,
        "on the road it is bounded"
    );
    // Four seconds in the air, then a road under the line: neither is the
    // road the craft left.
    for _ in 0..240 {
        push_trace(&mut recent, trace(400, true, false, true));
    }
    for _ in 0..400 {
        push_trace(&mut recent, trace(400, false, true, true));
    }
    let on_the_road = recent.iter().filter(|t| !t.airborne && !t.beneath).count();
    assert!(
        on_the_road >= LOOKBACK_TICKS,
        "{on_the_road} ticks of the road it left are still in the trace"
    );
}

#[test]
fn a_craft_on_a_road_under_its_line_left_the_road_where_it_took_off() {
    let line = stadium(30.0, 200.0);
    let mut recent: Vec<Trace> = (0..60).map(|i| trace(i, false, false, i < 30)).collect();
    recent.extend((0..10).map(|_| trace(60, true, false, true)));
    recent.extend((0..90).map(|_| trace(61, false, true, true)));
    // The plan braked on the way there and the line crosses no gap: it ran
    // wide, and holding the run-up would lift what the failure should lower.
    assert_eq!(
        Cause::of(Failure::Beneath, 0.0, &recent, &line, &[]),
        Cause::LeftTheRoad(60)
    );
    // Where the line itself leaves the road in that flight, it fell short of
    // a jump: hold the run-up the plan braked on.
    let mut unsupported = vec![false; line.len()];
    unsupported[60] = true;
    let gapped = stadium(30.0, 200.0).with_unsupported(unsupported);
    assert_eq!(
        Cause::of(Failure::Beneath, 0.0, &recent, &gapped, &[]),
        Cause::ShortOfTheLip(60)
    );
    // With no flight in the trace it drove down: lower what led there.
    let driven: Vec<Trace> = recent.iter().filter(|t| !t.airborne).copied().collect();
    assert_eq!(
        Cause::of(Failure::Beneath, 0.0, &driven, &line, &[]),
        Cause::LeftTheRoad(60)
    );
}

/// Ticks a craft on the floor 30 units under a straight line with a corridor
/// 5 units either side, whose latch was raised `offset` units across it (a
/// grounded tick beside the line: the latch rises on no airborne tick), and
/// returns the first failure in 30 ticks.
fn under_the_line_from(offset: f32) -> Option<Failure> {
    let points: Vec<Vec3> = (0..200)
        .map(|i| Vec3::new(0.0, 30.0, -(i as f32) * 2.0))
        .collect();
    let frames = vec![
        crate::Frame {
            lateral: Vec3::X,
            left: -5.0,
            right: 5.0,
        };
        points.len()
    ];
    let line = Line::with_corridor(points, frames);
    let samples = vec![
        Some(oag_physics::TrackSample {
            position: Vec3::ZERO,
            down: Vec3::NEG_Y,
        });
        line.len()
    ];
    let respawn = |index: usize| placed(&line, index);
    let course = Course {
        line: &line,
        samples: &samples,
        raycaster: &Plane,
        env: Environment::default(),
        dt: 1.0 / 60.0,
        off_line: 1_000.0,
        respawn: &respawn,
        reset: &|_, _, _| false,
        max_airborne: f32::INFINITY,
        beneath: 15.0,
        beneath_ticks: 10,
        pad: &|_, _| None,
        drive_again: false,
    };
    let craft = craft(&line);
    let yaw = crate::hull_yaw_ceiling(&craft.handling, &craft.start.body);
    let mut run = SpeedPlan::start_run(&craft);
    run.state.body.position = line.point(0) + Vec3::X * offset;
    let coast = |_: &Run, _: &ShipControls| (0.0, 0.0);
    let first = course.tick(&mut run, &craft, &tuning(), yaw, coast);
    assert_eq!(first.failure, None, "in the air at the line's level");
    run.wide = latch_wide(
        false,
        line.outside_the_corridor(0, run.state.body.position),
        false,
    );
    run.state.body.position.y = craft.handling.antigrav.ride_height * 0.5;
    run.state.body.linear_velocity = Vec3::ZERO;
    (0..30).find_map(|_| course.tick(&mut run, &craft, &tuning(), yaw, coast).failure)
}

#[test]
fn the_latch_needs_the_margin_and_a_grounded_tick_off_the_line() {
    let line = {
        let points: Vec<Vec3> = (0..10).map(|i| Vec3::new(0.0, 30.0, -(i as f32))).collect();
        let frames = vec![
            crate::Frame {
                lateral: Vec3::X,
                left: -5.0,
                right: 5.0,
            };
            points.len()
        ];
        Line::with_corridor(points, frames)
    };
    let at = |x: f32| line.outside_the_corridor(0, line.point(0) + Vec3::X * x);
    assert!(
        !at(5.0 + crate::line::WIDE_MARGIN - 0.1),
        "within the margin is inside"
    );
    assert!(at(5.0 + crate::line::WIDE_MARGIN + 0.1));
    assert!(
        latch_wide(false, true, false),
        "grounded, off the line, outside: rises"
    );
    assert!(
        !latch_wide(false, true, true),
        "never from an airborne tick"
    );
    assert!(latch_wide(true, false, true), "a flight holds it");
    assert!(latch_wide(true, false, true), "under the line holds it");
    assert!(
        !latch_wide(true, false, false),
        "back inside on the road lowers it"
    );
}

#[test]
fn a_road_under_the_line_is_a_failure_for_a_craft_that_left_its_corridor() {
    assert_eq!(under_the_line_from(12.0), Some(Failure::Beneath));
    assert_eq!(
        under_the_line_from(2.0),
        None,
        "inside its corridor the craft is where the line's road is"
    );
}

#[test]
fn a_wall_after_landing_from_a_held_run_up_over_a_gap_landed_long() {
    let line = stadium(30.0, 200.0);
    let mut unsupported = vec![false; line.len()];
    unsupported[60] = true;
    let gapped = stadium(30.0, 200.0).with_unsupported(unsupported);
    let mut recent: Vec<Trace> = (0..60).map(|i| trace(i, false, false, true)).collect();
    recent.extend((0..10).map(|_| trace(60, true, false, true)));
    recent.extend((61..75).map(|i| trace(i, false, false, true)));
    let mut hold = vec![false; line.len()];
    for held in &mut hold[30..60] {
        *held = true;
    }
    assert_eq!(
        Cause::of(Failure::Wall, 0.0, &recent, &gapped, &hold),
        Cause::LandedLong(60)
    );
    // A run-up the plan never held, or a flight over no gap, is a corner
    // taken too fast as before.
    assert_eq!(
        Cause::of(Failure::Wall, 0.0, &recent, &gapped, &[]),
        Cause::TooFast
    );
    assert_eq!(
        Cause::of(Failure::Wall, 0.0, &recent, &line, &hold),
        Cause::TooFast
    );
}

#[test]
fn a_long_landing_lowers_the_lip_one_step_and_a_short_one_raises_it_back() {
    let line = stadium(30.0, 200.0);
    let mut plan = SpeedPlan::unlimited(&line);
    plan.hold[50] = true;
    // The lip: the craft sits on one sample for many ticks.
    let run_up: Vec<Trace> = (0..20)
        .map(|_| Trace {
            speed: 50.0,
            ..trace(50, false, false, true)
        })
        .collect();
    assert_eq!(plan.slow_held_run_up(&run_up), 1);
    assert_eq!(plan.ceiling(50), 50.0 * 0.96, "one step, not one per tick");
    assert!(
        plan.holds(50),
        "a corner past the landing still does not brake through it"
    );
    assert_eq!(plan.hold_run_up(&run_up), 1);
    assert_eq!(plan.ceiling(50), 50.0 * 0.96 / 0.96);
}

/// The stadium's floor as collision, and a wall standing one unit right of the
/// line on the first straight between `from` and `to` along it, inside the
/// hull's half-width, so a craft on its line touches it.
fn pinched(line: &Line, from: f32, to: f32) -> oag_physics::collide::CollisionWorld {
    use oag_physics::collide::{CollisionWorld, TriangleSoup};
    let x = line.point(0).x + 1.0;
    let z0 = line.point(0).z;
    let mut world = CollisionWorld::new();
    world.push(TriangleSoup::new(
        vec![
            [-1_000.0, 0.0, -2_000.0],
            [1_000.0, 0.0, -2_000.0],
            [1_000.0, 0.0, 2_000.0],
            [-1_000.0, 0.0, 2_000.0],
        ],
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        Surface::Floor,
        0,
    ));
    world.push(TriangleSoup::new(
        vec![
            [x, -1.0, z0 + from],
            [x, 20.0, z0 + from],
            [x, 20.0, z0 + to],
            [x, -1.0, z0 + to],
        ],
        vec![[0, 2, 1], [0, 3, 2]],
        Vec::new(),
        Surface::Wall,
        1,
    ));
    world
}

/// **Open defect**: a wall met on the climb from the grid, past its first place
/// on the line, should bring each sample of the lookback down one step from the
/// slowest the craft did there, however many ticks the craft spent on it. Today
/// [`SpeedPlan::lower`] steps once per tick, so a sample held `k` ticks drops by
/// 0.96 to the `k`th power in one failure (`docs/gameplay/ai.md`, "The climb
/// from the grid"). The pinch is met 28 samples out at about 197 u/s, four to
/// five ticks to a sample. Run with `OAG_REVIEW_FINDINGS=1` to see it fail.
#[test]
#[ignore = "open defect: one wall steps a sample once per tick (OAG_REVIEW_FINDINGS=1)"]
fn a_wall_on_the_climb_lowers_each_sample_once() {
    if std::env::var_os("OAG_REVIEW_FINDINGS").is_none() {
        return;
    }
    // Every sixth sample of the tight stadium: 15 units apart, as coarse as
    // the fixture oval's line, so a tick covers a fraction of a sample.
    let tight = tight();
    let line = Line::new(
        (0..tight.len())
            .step_by(6)
            .map(|i| tight.point(i))
            .collect(),
    );
    let world = pinched(&line, 420.0, 450.0);
    let respawn = |index: usize| placed(&line, index);
    let course = Course {
        line: &line,
        samples: &[],
        raycaster: &world,
        env: Environment::default(),
        dt: 1.0 / 60.0,
        off_line: OFF_LINE,
        respawn: &respawn,
        reset: &|_, _, _| false,
        max_airborne: f32::INFINITY,
        beneath: f32::INFINITY,
        beneath_ticks: 0,
        pad: &|_, _| None,
        drive_again: true,
    };
    let craft = craft(&line);
    let yaw = crate::hull_yaw_ceiling(&craft.handling, &craft.start.body);
    // One learning pass from an unlimited plan, cut off at `budget` steps.
    let learned = |budget: u64| {
        let mut plan = SpeedPlan::unlimited(&line);
        plan.yaw = Some(yaw);
        plan.derive_targets();
        let mut report = Report::default();
        plan.learn(
            &course,
            &craft,
            &tuning(),
            yaw,
            &mut report,
            Pass {
                budget,
                stuck: NEVER_STUCK,
                lowering: Lowering::Window,
                margin: 1.0,
            },
            &mut driven::Driven::default(),
        );
        (plan, report)
    };
    // The step of the first failure: the least budget that lowers anything.
    let (mut lo, mut hi) = (1u64, 4_000u64);
    assert!(learned(hi).1.lowerings > 0, "the pinch is never met");
    while lo < hi {
        let mid = (lo + hi) / 2;
        if learned(mid).1.lowerings > 0 {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let (plan, report) = learned(hi);

    // The same run, full throttle from the grid with nothing learned, up to that tick.
    let rows = probe::drive(
        &course,
        &craft,
        &tuning(),
        f32::INFINITY,
        hi as u32,
        RESPAWN_SKIP,
    );
    let hit = rows.last().expect("a row");
    assert!(
        hit.contact,
        "the run this mirrors fails on its last tick: {hit:?}"
    );
    assert!(
        hit.index >= SITE,
        "the pinch is met past the grid's own place: {hit:?}"
    );
    let mut slowest: BTreeMap<u32, (f32, u32)> = BTreeMap::new();
    for row in &rows {
        let entry = slowest.entry(row.index).or_insert((row.speed, 0));
        entry.0 = entry.0.min(row.speed);
        entry.1 += 1;
    }
    let lowered: Vec<u32> = (0..line.len() as u32)
        .filter(|&i| plan.ceiling(i as usize).is_finite())
        .collect();
    assert!(!lowered.is_empty());
    assert!(
        lowered
            .iter()
            .any(|i| slowest.get(i).is_some_and(|s| s.1 > 1)),
        "the lookback holds a sample several ticks long: {slowest:?}"
    );
    for &i in &lowered {
        let (speed, _) = slowest[&i];
        let once = (speed * 0.96).max(STALL_SPEED * 4.0);
        assert!(
            plan.ceiling(i as usize) >= once * 0.9999,
            "sample {i}: ceiling {} under one step of {speed} ({once})",
            plan.ceiling(i as usize)
        );
    }
    assert_eq!(report.lowerings as usize, lowered.len(), "{report:?}");
}

#[test]
fn a_plan_with_a_short_table_is_not_consistent() {
    let line = crate::Line::new(vec![oag_core::math::Vec3::ZERO, oag_core::math::Vec3::X]);
    let whole = SpeedPlan::unlimited(&line);
    assert!(whole.is_consistent());
    let mut short = whole.clone();
    short.spacing.pop();
    assert!(!short.is_consistent());
    let mut clearing = whole;
    clearing.clearing = vec![0.0];
    assert!(!clearing.is_consistent());
}
