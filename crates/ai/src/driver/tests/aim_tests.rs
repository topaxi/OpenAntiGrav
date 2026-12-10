//! Lining up an unguided shot ([`Driver::toward_target`]): toward the rival on a
//! straight, held off the walls, and nothing without a weapon or too close.
//!
//! One theme of `driver.rs`'s tests - see [`super`] for the fixtures.
//! [`an_armed_driver_steers_toward_the_rival_it_would_shoot`] goes through
//! [`Driver::drive`], so the term cannot be correct and unwired.

use super::*;
use crate::{Shot, Unguided};

/// A craft `range` units ahead on the straight, `offset` to the right.
fn ahead(range: f32, offset: f32, armed: bool) -> Field {
    let forward = (range * range - offset * offset).max(0.0).sqrt();
    Field {
        ahead: Some(Rival {
            slot: 2,
            gap: forward,
            offset,
            closing: 0.0,
            drift: 0.0,
            range,
            cos_bearing: forward / range,
        }),
        // A Rocket on Pulse gains about 45 units a second on its own craft.
        armed: armed.then_some(Shot {
            weapon: Unguided::Rocket,
            pressed: false,
            gain: 45.0,
            delay: 0.0,
            held: 0.0,
        }),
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

/// [`ahead`]'s armed rival, drifting `drift` units a second to the right.
fn drifting(range: f32, offset: f32, drift: f32) -> Field {
    let mut field = ahead(range, offset, true);
    if let Some(rival) = field.ahead.as_mut() {
        rival.drift = drift;
    }
    field
}

/// Whether the Cannon's trigger is held at `field`'s rival, for a driver that has
/// already noticed it.
fn holds(field: &Field) -> bool {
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
    driver.holds_fire(&ctx)
}

/// A rival dead ahead drifting right is where the shot must go a flight later:
/// the lean goes right of it, though its offset now is zero.
#[test]
fn the_lean_aims_where_the_rival_will_be() {
    assert_eq!(pulled(0.0, &drifting(60.0, 0.0, 0.0)), 0.0);
    let to = pulled(0.0, &drifting(60.0, 0.0, 3.0));
    assert!(to > 2.0, "a rival drifting right pulled the line to {to}");
    let to = pulled(0.0, &drifting(60.0, 0.0, -3.0));
    assert!(to < -2.0, "a rival drifting left pulled the line to {to}");
}

/// A Plasma bolt's charge is part of the lead: the rival drifts through it.
#[test]
fn a_plasma_charge_counts_toward_the_lead() {
    let field = drifting(60.0, 1.0, 3.0);
    let rival = field.ahead.expect("a rival");
    let lead = |delay| {
        super::super::aim::led_miss(
            &rival,
            Shot {
                weapon: Unguided::Plasma,
                pressed: true,
                gain: 45.0,
                delay,
                held: 0.0,
            },
            &Tuning::default().aim.plasma,
        )
        .expect("in reach")
    };
    let now = lead(0.0);
    assert!(
        (now - (1.0 + 3.0 * 60.0 / 45.0)).abs() < 0.01,
        "led to {now}"
    );
    assert!(
        (lead(1.0) - now - 3.0).abs() < 1e-4,
        "a second of charge moved the lead {} from {now}",
        lead(1.0)
    );
}

/// **The trigger waits for the lead.** A Cannon is held at a rival that will be
/// on the nose when the rounds arrive, whatever its offset now, and not at one
/// lined up now that will have drifted a lane by then.
#[test]
fn the_trigger_waits_for_the_lead() {
    assert!(holds(&drifting(60.0, 0.0, 0.0)), "a still rival dead ahead");
    assert!(
        !holds(&drifting(60.0, 0.0, 6.0)),
        "a rival dead ahead that will have drifted 8 right"
    );
    assert!(
        holds(&drifting(60.0, 5.0, -3.75)),
        "a rival 5 right drifting onto the nose"
    );
    let mut charging = drifting(60.0, 0.0, 6.0);
    charging.armed = Some(Shot {
        weapon: Unguided::Plasma,
        pressed: true,
        gain: 45.0,
        delay: 1.0,
        held: 0.0,
    });
    assert!(
        holds(&charging),
        "a shot with a charge to come is lined up by the lean, not the trigger"
    );
    let mut patient = drifting(60.0, 0.0, 6.0);
    patient.armed = Some(Shot {
        weapon: Unguided::Cannon,
        pressed: false,
        gain: 45.0,
        delay: 0.0,
        held: 3.0,
    });
    assert!(
        holds(&patient),
        "held three seconds, the trigger stops waiting for a lead"
    );
    let mut unarmed = drifting(60.0, 0.0, 6.0);
    unarmed.armed = None;
    assert!(
        holds(&unarmed),
        "with no shot measured the gate is as it was"
    );
}
