//! A craft contact on this driver's own hull: the lift for a nose pushing a
//! craft in line ahead, and the original's contact push
//! (`Driver::feel_craft_contact`).

use super::*;

/// The hull's collision half-width for a Pulse craft (`6 * 0.75 / 2`).
const HALF_WIDTH: f32 = 2.25;

fn context<'a>(line: &'a Line, tuning: &'a Tuning) -> Context<'a> {
    Context {
        air_trim: 0.0,
        pack_lead: None,
        line,
        tuning,
        pilot: &Pilot::BALANCED,
        field: &Field::EMPTY,
        yaw_ceiling: None,
        airbrakes: None,
        plan: None,
    }
}

fn thrust_after(contact: Option<Vec3>) -> f32 {
    let tuning = Tuning::default();
    let line = straight_with_corridor();
    let state = craft(Vec3::ZERO, 40.0);
    let mut driver = Driver::seeded(11);
    if let Some(point) = contact {
        driver.feel_craft_contact(&state.body, HALF_WIDTH, point);
    }
    driver.drive(&state, &context(&line, &tuning)).thrust
}

#[test]
fn a_driver_whose_nose_pushes_a_craft_in_line_lifts_fully() {
    let free = thrust_after(None);
    assert!(
        free > 0.5,
        "the fixture should be on the throttle, got {free}"
    );
    // The pair's midpoint five units in front of the nose, half a unit across.
    assert_eq!(thrust_after(Some(Vec3::new(0.5, 0.0, -5.0))), 0.0);
}

#[test]
fn a_contact_at_the_tail_or_beside_the_hull_is_not_a_lift() {
    let free = thrust_after(None);
    // Behind: this craft is the one being pushed.
    assert_eq!(thrust_after(Some(Vec3::new(0.0, 0.0, 5.0))), free);
    // In front but past the hull's half-width: a rival alongside, not in line.
    assert_eq!(thrust_after(Some(Vec3::new(3.0, 0.0, -2.0))), free);
}

#[test]
fn the_lift_lasts_one_drive() {
    let tuning = Tuning::default();
    let line = straight_with_corridor();
    let state = craft(Vec3::ZERO, 40.0);
    let mut driver = Driver::seeded(11);
    driver.feel_craft_contact(&state.body, HALF_WIDTH, Vec3::new(0.0, 0.0, -5.0));
    assert_eq!(driver.drive(&state, &context(&line, &tuning)).thrust, 0.0);
    assert!(driver.drive(&state, &context(&line, &tuning)).thrust > 0.5);
}

/// A straight of 2,000 samples two units apart: a 4,000-unit lap, so one ring
/// slot (`1/4000` lap) a unit, and a sample a tick at [`STEP`].
fn long_straight() -> Line {
    let points: Vec<Vec3> = (0..2000)
        .map(|step| Vec3::new(0.0, 0.0, -2.0 * step as f32))
        .collect();
    let corridor = points
        .iter()
        .map(|_| Frame {
            lateral: Vec3::X,
            left: -8.0,
            right: 8.0,
        })
        .collect();
    Line::with_corridor(points, corridor)
}

/// Units a tick the fixture craft covers, so ring slots a tick.
const STEP: f32 = 2.0;

/// The aim's offset across the line, in units, for `ticks` drives down
/// [`long_straight`] at [`STEP`] a tick, with `contacts` felt before the
/// first.
fn across_over(contacts: &[Vec3], ticks: usize) -> Vec<f32> {
    let tuning = Tuning::default();
    let line = long_straight();
    let mut driver = Driver::seeded(11);
    let mut out = Vec::with_capacity(ticks);
    for tick in 0..ticks {
        let state = craft(Vec3::new(0.0, 0.0, -100.0 - STEP * tick as f32), 120.0);
        if tick == 0 {
            for &point in contacts {
                driver.feel_craft_contact(&state.body, HALF_WIDTH, point);
            }
        }
        let ctx = context(&line, &tuning);
        driver.drive(&state, &ctx);
        let aim = line.aim(driver.index as usize, 40.0);
        let lateral = aim.corridor.expect("fixture has a corridor").lateral;
        let personality = driver.personality(&Pilot::BALANCED);
        out.push(
            driver
                .drift(&aim, 40.0, &ctx, &personality, None)
                .dot(lateral),
        );
    }
    out
}

/// How far the contact moved the aim each tick: with contacts less without.
fn pushed(contacts: &[Vec3], ticks: usize) -> Vec<f32> {
    let free = across_over(&[], ticks);
    across_over(contacts, ticks)
        .iter()
        .zip(free)
        .map(|(with, without)| with - without)
        .collect()
}

#[test]
fn the_contact_push_steers_away_from_the_contact() {
    // `Body::right` is `+X` on this fixture: a point on the left pushes right.
    let from_left = pushed(&[Vec3::new(-1.0, 0.0, -5.0); 3], 90);
    let from_right = pushed(&[Vec3::new(1.0, 0.0, -5.0); 3], 90);
    let most = |v: &[f32]| {
        v.iter()
            .copied()
            .fold(0.0_f32, |a, b| if b.abs() > a.abs() { b } else { a })
    };
    assert!(most(&from_left) > 0.1, "{from_left:?}");
    assert!(most(&from_right) < -0.1, "{from_right:?}");
}

/// The original's law (`Ai_PlanLane` and the ring): a push changes the lane
/// target, the ring is appended toward it at the far end, and the aim meets
/// it only as the craft travels on. Not on the tick it was felt, and by no
/// more than the ring's lateral cap (`0.015` lane units a slot) per slot
/// travelled.
#[test]
fn a_contact_push_reaches_the_aim_over_many_slots_never_in_one_tick() {
    let ticks = 120;
    let moved = pushed(&[Vec3::new(-1.0, 0.0, -5.0); 10], ticks);
    assert_eq!(
        moved[0], 0.0,
        "the push reached the aim on the tick it was felt"
    );
    let first = moved
        .iter()
        .position(|&m| m != 0.0)
        .expect("the push never reached the aim");
    // The aim stands about 40 slots ahead and the ring's far end 80: about
    // 40 slots, 20 ticks at two slots a tick.
    assert!(first >= 10, "the push reached the aim after {first} ticks");
    // One lane unit is the room on that side times the corridor use.
    let tuning = Tuning::default();
    let unit = 8.0 * tuning.corridor_use * Personality::from_seed(11).width;
    for pair in moved.windows(2) {
        let step = (pair[1] - pair[0]).abs();
        assert!(
            step <= 0.015 * STEP * unit + 1e-4,
            "the aim moved {step} in a tick, over the ring's cap of {}",
            0.015 * STEP * unit
        );
    }
    let peak = moved.iter().copied().fold(0.0_f32, f32::max);
    assert!(peak > 0.5, "the push barely arrived: peak {peak}");
}

#[test]
fn the_contact_push_adds_per_contact_clamps_and_decays() {
    let state = craft(Vec3::ZERO, 40.0);
    let mut driver = Driver::seeded(11);
    let left = Vec3::new(-1.0, 0.0, -5.0);
    driver.feel_craft_contact(&state.body, HALF_WIDTH, left);
    assert_eq!(f32::from_bits(driver.contact_push), CONTACT_PUSH);
    for _ in 0..20 {
        driver.feel_craft_contact(&state.body, HALF_WIDTH, left);
    }
    assert_eq!(f32::from_bits(driver.contact_push), CONTACT_PUSH_MAX);
    let tuning = Tuning::default();
    let line = straight_with_corridor();
    driver.drive(&state, &context(&line, &tuning));
    assert_eq!(
        f32::from_bits(driver.contact_push),
        CONTACT_PUSH_MAX * CONTACT_PUSH_DECAY
    );
}
