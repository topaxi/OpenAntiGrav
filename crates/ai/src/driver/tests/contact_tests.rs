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

fn across_after(contacts: &[Vec3]) -> f32 {
    let tuning = Tuning::default();
    let line = straight_with_corridor();
    let state = craft(Vec3::ZERO, 40.0);
    let mut driver = Driver::seeded(11);
    for &point in contacts {
        driver.feel_craft_contact(&state.body, HALF_WIDTH, point);
    }
    let aim = line.aim(0, 40.0);
    let lateral = aim.corridor.expect("fixture has a corridor").lateral;
    driver
        .drift(
            &aim,
            40.0,
            &context(&line, &tuning),
            &driver.personality(&Pilot::BALANCED),
            None,
        )
        .dot(lateral)
}

#[test]
fn the_contact_push_steers_away_from_the_contact() {
    let free = across_after(&[]);
    // `Body::right` is `+X` on this fixture: a point on the left pushes right.
    let from_left = across_after(&[Vec3::new(-1.0, 0.0, -5.0)]);
    let from_right = across_after(&[Vec3::new(1.0, 0.0, -5.0)]);
    assert!(from_left > free + 0.1, "{from_left} against {free}");
    assert!(from_right < free - 0.1, "{from_right} against {free}");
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
