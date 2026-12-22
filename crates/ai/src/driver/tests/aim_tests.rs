//! Lining up an unguided shot ([`Driver::toward_target`]): toward the rival on a
//! straight, held off the walls, and nothing without a weapon or too close.
//!
//! One theme of `driver.rs`'s tests - see [`super`] for the fixtures.
//! [`an_armed_driver_steers_toward_the_rival_it_would_shoot`] goes through
//! [`Driver::drive`], so the term cannot be correct and unwired.

use super::*;
use crate::{Shot, Unguided};

/// A craft `range` units ahead on the straight, `offset` to the right, with a Cannon
/// held (the weapon whose lean is on by default) if `armed`.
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
        // A shot on Pulse gains about 45 units a second on its own craft.
        armed: armed.then_some(Shot {
            weapon: Unguided::Cannon,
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
    pulled_with(offset, field, &Tuning::default())
}

/// [`pulled`] under `tuning`.
fn pulled_with(offset: f32, field: &Field, tuning: &Tuning) -> f32 {
    let line = straight_with_corridor();
    let pilot = Pilot::BALANCED;
    let ctx = Context {
        air_trim: 0.0,
        line: &line,
        tuning,
        pilot: &pilot,
        field,
        yaw_ceiling: None,
        airbrakes: None,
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
                    airbrakes: None,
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
    holds_with(field, &Tuning::default())
}

/// [`holds`] under `tuning`.
fn holds_with(field: &Field, tuning: &Tuning) -> bool {
    let line = straight_with_corridor();
    let pilot = Pilot::BALANCED;
    let ctx = Context {
        air_trim: 0.0,
        line: &line,
        tuning,
        pilot: &pilot,
        field,
        yaw_ceiling: None,
        airbrakes: None,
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

/// A shot's delay (a Plasma bolt's charge) is part of a full lead: the rival drifts
/// through it.
#[test]
fn a_charge_counts_toward_a_full_lead() {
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
            &Tuning::default().aim.cannon,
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

/// `field` with its shot named `weapon` (pressed for a Plasma bolt charging), held
/// `held` seconds with `delay` to go.
fn holding(mut field: Field, weapon: Unguided, pressed: bool, delay: f32, held: f32) -> Field {
    field.armed = Some(Shot {
        weapon,
        pressed,
        gain: 45.0,
        delay,
        held,
    });
    field
}

/// **The defaults the sweep chose** (`docs/gameplay/ai.md`, "Per weapon"): the Cannon
/// and the Rocket lean; the Plasma keeps its offset bit for bit.
#[test]
fn by_default_the_plasma_does_not_lean() {
    let rival = ahead(120.0, 4.0, true);
    for (weapon, pressed) in [(Unguided::Plasma, false), (Unguided::Plasma, true)] {
        let field = holding(rival, weapon, pressed, 0.5, 0.0);
        assert_eq!(
            pulled(0.5, &field).to_bits(),
            0.5f32.to_bits(),
            "a {weapon:?} (pressed {pressed}) leaned"
        );
    }
    for weapon in [Unguided::Cannon, Unguided::Rocket] {
        let to = pulled(0.0, &holding(rival, weapon, false, 0.0, 0.0));
        assert!(to > 2.0, "a {weapon:?} pulled the line only to {to}");
    }
}

/// **Each weapon leans on its own pull**: the Rocket's pull moves a Rocket's line and
/// nothing else, the Cannon's turned off stops a Cannon's lean alone.
#[test]
fn each_weapon_leans_on_its_own_pull() {
    let mut tuning = Tuning::default();
    tuning.aim.rocket.pull = 0.8;
    tuning.aim.cannon.pull = 0.0;
    let rival = ahead(120.0, 4.0, true);
    let rocket = pulled_with(
        0.0,
        &holding(rival, Unguided::Rocket, false, 0.0, 0.0),
        &tuning,
    );
    assert!(
        rocket > 2.0,
        "a Rocket with a pull pulled the line only to {rocket}"
    );
    let cannon = pulled_with(
        0.0,
        &holding(rival, Unguided::Cannon, false, 0.0, 0.0),
        &tuning,
    );
    assert_eq!(cannon, 0.0, "a Cannon with no pull leaned to {cannon}");
    tuning.aim.rocket.pull = 0.4;
    let half = pulled_with(
        0.0,
        &holding(rival, Unguided::Rocket, false, 0.0, 0.0),
        &tuning,
    );
    assert!(
        (half - rocket / 2.0).abs() < 1e-4,
        "half the pull went {half}, against {rocket} for the whole"
    );
}

/// **Each weapon's trigger waits on its own lead**: a rival that will have drifted 8
/// units by the time the rounds arrive is shot at by a weapon whose miss limit is 10,
/// and not by one whose limit is 4; a weapon whose patience is 1 s stops waiting at
/// 1.5 s held, one whose patience is 3 s does not.
#[test]
fn each_weapon_waits_on_its_own_lead() {
    let mut tuning = Tuning::default();
    tuning.aim.cannon.lead_miss = 10.0;
    let drifting = drifting(60.0, 0.0, 6.0);
    assert!(holds_with(
        &holding(drifting, Unguided::Cannon, false, 0.0, 0.0),
        &tuning
    ));
    assert!(!holds_with(
        &holding(drifting, Unguided::Rocket, false, 0.0, 0.0),
        &tuning
    ));
    let mut tuning = Tuning::default();
    tuning.aim.rocket.patience = 1.0;
    assert!(holds_with(
        &holding(drifting, Unguided::Rocket, false, 0.0, 1.5),
        &tuning
    ));
    assert!(!holds_with(
        &holding(drifting, Unguided::Cannon, false, 0.0, 1.5),
        &tuning
    ));
}

/// The lead share: a weapon that predicts none of the drift aims where the rival is.
#[test]
fn a_weapon_with_no_lead_aims_at_the_rival_now() {
    let mut tuning = Tuning::default();
    let drifting = drifting(60.0, 0.0, 3.0);
    let led = pulled_with(0.0, &drifting, &tuning);
    assert!(led > 2.0, "a full lead pulled the line to {led}");
    tuning.aim.cannon.lead = 0.0;
    let now = pulled_with(0.0, &drifting, &tuning);
    assert_eq!(
        now, 0.0,
        "a rival dead ahead with no lead pulled the line to {now}"
    );
}

/// Each weapon's range floor and ceiling bound its own lean.
#[test]
fn each_weapon_leans_inside_its_own_range() {
    let rival = ahead(120.0, 4.0, true);
    let mut tuning = Tuning::default();
    assert!(pulled_with(0.0, &rival, &tuning) > 2.0);
    tuning.aim.cannon.min_range = 130.0;
    assert_eq!(pulled_with(0.0, &rival, &tuning), 0.0, "inside the floor");
    tuning.aim.cannon.min_range = 40.0;
    tuning.aim.cannon.max_range = Some(100.0);
    assert_eq!(pulled_with(0.0, &rival, &tuning), 0.0, "past the ceiling");
    tuning.aim.rocket.max_range = Some(100.0);
    tuning.aim.cannon.max_range = None;
    assert!(
        pulled_with(0.0, &rival, &tuning) > 2.0,
        "the Rocket's ceiling bounded the Cannon"
    );
}

/// The lean's timing: it starts once the pickup has been held `lean_after`, and lets go
/// of a pressed shot `let_go` before it leaves; an unpressed pickup ignores `let_go`.
#[test]
fn the_lean_starts_and_lets_go_on_the_weapons_own_timing() {
    let rival = ahead(120.0, 4.0, true);
    let mut tuning = Tuning::default();
    tuning.aim.cannon.lean_after = 2.0;
    let cannon = |held| holding(rival, Unguided::Cannon, false, 0.0, held);
    assert_eq!(
        pulled_with(0.0, &cannon(1.0), &tuning),
        0.0,
        "held 1 s of 2"
    );
    assert!(
        pulled_with(0.0, &cannon(2.5), &tuning) > 2.0,
        "held 2.5 s of 2"
    );
    tuning.aim.plasma.pull = 0.8;
    tuning.aim.plasma.let_go = 0.5;
    let plasma = |pressed, delay| holding(rival, Unguided::Plasma, pressed, delay, 0.0);
    assert_eq!(
        pulled_with(0.0, &plasma(true, 0.3), &tuning),
        0.0,
        "0.3 s of charge left, inside the let-go"
    );
    assert!(
        pulled_with(0.0, &plasma(true, 0.8), &tuning) > 2.0,
        "0.8 s left"
    );
    assert!(
        pulled_with(0.0, &plasma(false, 0.3), &tuning) > 2.0,
        "a Plasma not yet pressed"
    );
}

/// **A level's aim reaches the driver**: a Skilled tuning leans a Rocket's line toward the
/// rival by its share of Ace's lean, and a Novice one does not lean at all.
#[test]
fn a_lower_level_leans_less_toward_the_rival() {
    let rival = ahead(120.0, 4.0, true);
    let field = holding(rival, Unguided::Rocket, false, 0.0, 0.0);
    let measured = Tuning::default();
    let lean = |level: crate::Difficulty| {
        let mut tuning = measured;
        tuning.aim = level.tune(&measured).aim;
        pulled_with(0.0, &field, &tuning)
    };
    let ace = lean(crate::Difficulty::Ace);
    let skilled = lean(crate::Difficulty::Skilled);
    assert!(ace > 2.0, "an Ace pulled the line only to {ace}");
    let share = crate::Difficulty::Skilled.aim_skill(Unguided::Rocket).pull;
    assert!(
        (skilled - ace * share).abs() < 1e-4,
        "a Skilled lean went {skilled}, against {ace} at Ace and a {share} share"
    );
    assert_eq!(lean(crate::Difficulty::Novice), 0.0);
}

/// A Skilled, Novice or Ace driver's tuning, the aim alone taken from the level.
fn aiming_as(level: crate::Difficulty) -> Tuning {
    let measured = Tuning::default();
    Tuning {
        aim: level.tune(&measured).aim,
        ..measured
    }
}

/// **A lower level's patience reaches the trigger**: a Rocket held 2 s at a rival no
/// level's miss limit accepts is let go by Skilled, whose wait has run out, and not by
/// Ace; held 1 s both still wait, and a Novice never does.
#[test]
fn a_lower_level_waits_less_for_a_lead() {
    use crate::Difficulty::{Ace, Novice, Skilled};
    let rocket = |held| {
        holding(
            drifting(60.0, 10.0, 0.0),
            Unguided::Rocket,
            false,
            0.0,
            held,
        )
    };
    assert!(holds_with(&rocket(2.0), &aiming_as(Skilled)));
    assert!(!holds_with(&rocket(2.0), &aiming_as(Ace)));
    assert!(!holds_with(&rocket(1.0), &aiming_as(Skilled)));
    assert!(holds_with(&rocket(0.0), &aiming_as(Novice)));
}

/// **A lower level's wider miss reaches the trigger**: a Rocket just picked up, at a rival
/// 6 units across with no drift to lead, is fired by Skilled and held by Ace.
#[test]
fn a_lower_level_accepts_a_wider_miss() {
    use crate::Difficulty::{Ace, Skilled};
    let field = holding(drifting(60.0, 6.0, 0.0), Unguided::Rocket, false, 0.0, 0.0);
    assert!(holds_with(&field, &aiming_as(Skilled)));
    assert!(!holds_with(&field, &aiming_as(Ace)));
}

/// **A mod's `[ai-aim]` reaches the aim**: each value lands on its own weapon's field, the
/// first of two patches setting one value wins, and an empty list changes nothing.
#[test]
fn a_mods_aim_values_land_on_their_own_weapon() {
    use oag_tables::weapons::Weapon;
    use oag_tables::weapons::aim::{AimField, AimPatch};
    let base = crate::AimTuning::default();
    assert_eq!(base.patched(&[]), base);
    let patches = [
        AimPatch::new(Weapon::Rocket, AimField::Pull, 0.25).unwrap(),
        AimPatch::new(Weapon::Rocket, AimField::Pull, 0.9).unwrap(),
        AimPatch::new(Weapon::Cannon, AimField::MaxRange, 300.0).unwrap(),
        AimPatch::new(Weapon::Plasma, AimField::Lead, 0.5).unwrap(),
        AimPatch::new(Weapon::Plasma, AimField::LetGo, 0.2).unwrap(),
    ];
    let aim = base.patched(&patches);
    assert_eq!(aim.rocket.pull, 0.25, "the first of two wins");
    assert_eq!(aim.cannon.max_range, Some(300.0));
    assert_eq!(aim.plasma.lead, 0.5);
    assert_eq!(aim.plasma.let_go, 0.2);
    assert_eq!(
        crate::WeaponAim {
            pull: base.rocket.pull,
            ..aim.rocket
        },
        base.rocket,
        "a Rocket value it did not set moved"
    );
    for field in AimField::ALL {
        let one = base.patched(&[AimPatch::new(Weapon::Cannon, field, 0.5).unwrap()]);
        assert_ne!(one.cannon, base.cannon, "{field:?} reached nothing");
        assert_eq!(
            (one.rocket, one.plasma),
            (base.rocket, base.plasma),
            "{field:?}"
        );
    }
}
