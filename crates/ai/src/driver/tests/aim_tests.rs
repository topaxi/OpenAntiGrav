//! Lining up an unguided shot ([`Driver::toward_target`]): toward the rival on a
//! straight, held off the walls, and nothing without a weapon or too close.
//!
//! One theme of `driver.rs`'s tests - see [`super`] for the fixtures.
//! [`an_armed_driver_steers_toward_the_rival_it_would_shoot`] goes through
//! [`Driver::drive`], so the term cannot be correct and unwired.

use super::*;

/// A craft `range` units ahead on the straight, `offset` to the right.
fn ahead(range: f32, offset: f32, armed: bool) -> Field {
    let forward = (range * range - offset * offset).max(0.0).sqrt();
    Field {
        ahead: Some(Rival {
            slot: 2,
            gap: forward,
            offset,
            closing: 0.0,
            range,
            cos_bearing: forward / range,
        }),
        armed,
        ..Field::EMPTY
    }
}

/// `offset` after the aim pull, for a driver at the line's start that has already
/// noticed everything in `field`.
fn pulled(offset: f32, field: &Field) -> f32 {
    let line = straight_with_corridor();
    let tuning = Tuning::default();
    let pilot = Pilot::BALANCED;
    let ctx = Context {
        air_trim: 0.0,
        line: &line,
        tuning: &tuning,
        pilot: &pilot,
        field,
        yaw_ceiling: None,
        plan: None,
        pack_lead: None,
    };
    let mut driver = Driver::seeded(11);
    driver.reflex.advance(field, 0);
    let aim = line.aim(0, 40.0);
    let frame = aim.corridor.expect("the fixture has a corridor");
    let body = craft(Vec3::ZERO, 100.0).body;
    driver.toward_target(offset, &ctx, &aim, &frame, &body)
}

#[test]
fn an_armed_driver_leans_toward_a_lined_up_rival() {
    let to = pulled(0.0, &ahead(120.0, 4.0, true));
    assert!(
        (2.0..=4.0).contains(&to) && to > 2.0,
        "a rival 4 right pulled the line to {to}"
    );
    let to = pulled(0.0, &ahead(120.0, -4.0, true));
    assert!(
        (-4.0..-2.0).contains(&to),
        "a rival 4 left pulled the line to {to}"
    );
}

#[test]
fn an_unarmed_driver_keeps_its_offset_bit_for_bit() {
    for offset in [0.0, -0.0, 1.5, -3.25] {
        assert_eq!(
            pulled(offset, &ahead(120.0, 4.0, false)).to_bits(),
            f32::to_bits(offset)
        );
    }
}

#[test]
fn a_rival_too_close_or_out_of_the_cone_is_not_chased() {
    assert_eq!(
        pulled(1.0, &ahead(30.0, 2.0, true)),
        1.0,
        "a lean at a ram's range"
    );
    assert_eq!(
        pulled(1.0, &ahead(60.0, 30.0, true)),
        1.0,
        "a lean outside the cone"
    );
    assert_eq!(
        pulled(1.0, &ahead(400.0, 2.0, true)),
        1.0,
        "a lean out of range"
    );
}

/// A rival hugging the wall (the corridor is 8 either side) is aimed at from
/// inside the margin, never from the wall.
#[test]
fn a_rival_on_the_wall_is_aimed_at_from_inside_the_margin() {
    let to = pulled(0.0, &ahead(190.0, 8.0, true));
    assert!(
        to > 0.0 && to < 8.0 * 0.6 + 1e-4,
        "leaned to {to}, past the margin"
    );
}

/// **The lean reaches the steering command**: two identical drivers with the same
/// rival ahead, one holding a weapon, must steer differently, the armed one
/// toward the rival.
#[test]
fn an_armed_driver_steers_toward_the_rival_it_would_shoot() {
    let line = straight_with_corridor();
    let tuning = Tuning {
        reaction_ticks: 0,
        ..Tuning::default()
    };
    let pilot = Pilot::BALANCED;
    let state = craft(Vec3::ZERO, 100.0);
    let steer = |field: &Field| {
        let mut driver = Driver::seeded(11);
        driver
            .drive(
                &state,
                &Context {
                    air_trim: 0.0,
                    line: &line,
                    tuning: &tuning,
                    pilot: &pilot,
                    field,
                    yaw_ceiling: None,
                    plan: None,
                    pack_lead: None,
                },
            )
            .steer_x
    };
    let unarmed = steer(&ahead(120.0, 5.0, false));
    let armed = steer(&ahead(120.0, 5.0, true));
    assert!(
        armed > unarmed + 1e-3,
        "a rival 5 to the right: steering {armed} armed against {unarmed} unarmed"
    );
}
