//! What a driver does with a weapon it holds and is not firing: absorb it before a
//! pad once it has gone stale, and put a Shield up only against a threat
//! ([`Driver::absorbs_stale`], [`Driver::raises_shield`]).

use super::*;

fn decide<R>(tuning: &Tuning, decision: impl FnOnce(&Driver, &Context<'_>) -> R) -> R {
    let line = straight_with_corridor();
    let pilot = Pilot::BALANCED;
    let field = Field::EMPTY;
    let context = Context {
        air_trim: 0.0,
        pack_lead: None,
        line: &line,
        tuning,
        pilot: &pilot,
        field: &field,
        yaw_ceiling: None,
        airbrakes: None,
        plan: None,
    };
    decision(&Driver::seeded(3), &context)
}

#[test]
fn a_weapon_held_past_its_time_is_absorbed_before_a_pad_in_reach() {
    let tuning = Tuning::default();
    let stale = tuning.stale_absorb_ticks;
    let near = Some(tuning.stale_absorb_reach * 0.5);
    let shot = Patience::Shot;
    assert!(decide(&tuning, |d, c| d.absorbs_stale(c, stale, shot, near)));
    assert!(
        !decide(&tuning, |d, c| d.absorbs_stale(c, stale - 1, shot, near)),
        "absorbed before its time"
    );
    assert!(
        !decide(&tuning, |d, c| d.absorbs_stale(c, stale, shot, None)),
        "absorbed with no pad to take next"
    );
    assert!(
        !decide(&tuning, |d, c| d.absorbs_stale(
            c,
            stale,
            shot,
            Some(tuning.stale_absorb_reach)
        )),
        "absorbed for a pad out of reach"
    );
}

/// A boost waits for a straight, which comes round less often than a rival in the
/// sights, so a Turbo is held longer before it goes stale.
#[test]
fn a_turbo_waits_for_its_straight_longer_than_a_weapon_waits_for_a_shot() {
    let tuning = Tuning::default();
    let near = Some(tuning.stale_absorb_reach * 0.5);
    let shot_stale = tuning.stale_absorb_ticks;
    let boost_stale = tuning.stale_absorb_straight_ticks;
    assert!(boost_stale > shot_stale);
    assert!(!decide(&tuning, |d, c| d.absorbs_stale(
        c,
        shot_stale,
        Patience::Straight,
        near
    )));
    assert!(decide(&tuning, |d, c| d.absorbs_stale(
        c,
        boost_stale,
        Patience::Straight,
        near
    )));
}

#[test]
fn a_shield_goes_up_against_a_near_threat_and_not_otherwise() {
    let tuning = Tuning::default();
    let range = tuning.shield_threat_range;
    assert!(decide(&tuning, |d, c| d.raises_shield(c, Some(range * 0.5))));
    assert!(decide(&tuning, |d, c| d.raises_shield(c, Some(0.0))));
    assert!(!decide(&tuning, |d, c| d.raises_shield(c, None)));
    assert!(!decide(&tuning, |d, c| d.raises_shield(c, Some(range))));
}

/// Whether a driver round a tight bend, with a rival sixty units on inside its cone,
/// fires a weapon flying as `flight` within three hundred ticks.
fn fires_round_a_bend(flight: Flight) -> bool {
    let line = right_hand_corner(100.0);
    let tuning = Tuning::default();
    let pilot = Pilot::BALANCED;
    let field = Field {
        ahead: Some(Rival {
            slot: 4,
            gap: 60.0,
            offset: 0.0,
            closing: 0.0,
            drift: 0.0,
            range: 60.0,
            cos_bearing: 0.98,
        }),
        ..Field::EMPTY
    };
    let context = Context {
        air_trim: 0.0,
        pack_lead: None,
        line: &line,
        tuning: &tuning,
        pilot: &pilot,
        field: &field,
        yaw_ceiling: None,
        airbrakes: None,
        plan: None,
    };
    let state = craft(Vec3::ZERO, 100.0);
    let mut driver = Driver::seeded(11);
    let mut fired = false;
    for _ in 0..300 {
        driver.drive(&state, &context);
        fired |= driver.wants_to_fire_as(&context, flight).is_some();
    }
    fired
}

/// **A shot that does not fly straight is not held to a straight road.** The curvature
/// gate keeps a Rocket out of the wall on the inside of a bend; a Missile homes and a
/// Quake rolls along the road, so on a twisty circuit that gate held them to the flag.
#[test]
fn a_guided_or_road_following_weapon_fires_round_a_bend_a_straight_shot_does_not() {
    assert!(
        !fires_round_a_bend(Flight::Straight),
        "the fixture's bend does not shut the straight-road gate, so it proves nothing"
    );
    assert!(fires_round_a_bend(Flight::Guided));
    assert!(fires_round_a_bend(Flight::Road));
}
