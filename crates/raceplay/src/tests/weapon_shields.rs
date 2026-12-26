//! The Shield an Autopilot and a locked LeachBeam raise on their firer, and what ends it
//! (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "Raised by an Autopilot or a Leech
//! Beam").

use super::*;
use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_tables::weapons::Weapon;
use oag_title::weapons::WeaponShields;
use oag_weapons::projectile::leach_beam::Kind;

const AUTOPILOT_SECONDS: f32 = 3.5;
const LEACH_SECONDS: f32 = 0.5;

fn table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Autopilot"><Stats absorb="4" time="3.5"/></Weapon>
             <Weapon type="LeachBeam"><Stats absorb="41" damage="42" repair="43"
               slowShipFactor="0.44" lock_min_dist="5" lock_max_dist="450"
               range="460" active_time="0.5" energy_multiplier="1"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Autopilot"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

fn race_under(shields: WeaponShields) -> Race {
    let mut race = race_with_a_grid_sighted(title_sighting(false));
    race.core.sim.weapons = Some(Arc::new(table()));
    race.core.sim.weapon_shields = shields;
    race
}

fn shield(race: &Race, slot: usize) -> f32 {
    race.core.sim.world.ships[slot].physics.shield_pickup_timer
}

/// Holds craft 1 in front of the player for the reticle, or the whole field behind them, then
/// presses fire.
fn fire(race: &mut Race, weapon: Weapon, ahead: Option<f32>) {
    race.core.sim.world.ships[0].pickup.weapon = Some(weapon);
    let body = race.core.sim.world.ships[0].physics.body;
    let mut buttons = Buttons::new();
    buttons.tick(0);
    for tick in 0..=5 {
        if let Some(distance) = ahead {
            let other = &mut race.core.sim.world.ships[1].physics.body;
            other.position = body.position + body.forward() * distance;
            other.linear_velocity = Vec3::ZERO;
        } else {
            for other in &mut race.core.sim.world.ships[1..] {
                other.physics.body.position = body.position - body.forward() * 200.0;
            }
        }
        let input = buttons.tick(if tick == 5 { SQUARE } else { 0 });
        race.tick(&PlayerInputs::single(input));
    }
    assert!(
        race.core.sim.world.ships[0].pickup.weapon.is_none(),
        "{weapon:?} was not fired"
    );
}

/// Within a few ticks of `seconds`: the press's own tick may already have counted down.
fn assert_raised(left: f32, seconds: f32) {
    assert!(
        (seconds - 0.1..=seconds).contains(&left),
        "a Shield of {seconds} s, {left} left"
    );
}

#[test]
fn an_autopilot_raises_the_shield_for_its_own_time_and_takes_it_down() {
    let mut race = race_under(WeaponShields::RAISED);
    fire(&mut race, Weapon::Autopilot, None);
    assert_raised(shield(&race, 0), AUTOPILOT_SECONDS);
    assert!(race.shield_of(0).visible(), "no shell");

    while race.core.sim.world.ships[0].autopilot_timer > 0.0 {
        assert!(shield(&race, 0) > 0.0, "the Shield ended first");
        race.tick(&PlayerInputs::none());
    }
    race.tick(&PlayerInputs::none());
    assert_eq!(shield(&race, 0), 0.0);
}

#[test]
fn a_locked_leach_beam_raises_the_shield_and_one_fired_at_nobody_does_not() {
    let mut race = race_under(WeaponShields::RAISED);
    fire(&mut race, Weapon::LeachBeam, Some(60.0));
    let beam = race.core.sim.world.leach_beams[0].expect("a beam");
    assert_eq!(beam.kind, Kind::Locked);
    assert_raised(shield(&race, 0), LEACH_SECONDS);
    assert!(race.shield_of(0).visible(), "no shell");
    assert_eq!(shield(&race, 1), 0.0, "the target is not shielded");

    let mut race = race_under(WeaponShields::RAISED);
    fire(&mut race, Weapon::LeachBeam, None);
    let beam = race.core.sim.world.leach_beams[0].expect("a beam");
    assert_eq!(beam.kind, Kind::Unlocked);
    assert_eq!(shield(&race, 0), 0.0);
}

#[test]
fn neither_weapon_raises_a_shield_where_the_title_does_not() {
    for shields in [WeaponShields::NONE, WeaponShields::ENDED] {
        let mut race = race_under(shields);
        fire(&mut race, Weapon::Autopilot, None);
        assert_eq!(shield(&race, 0), 0.0, "{shields:?}: Autopilot");
        let mut race = race_under(shields);
        fire(&mut race, Weapon::LeachBeam, Some(60.0));
        assert_eq!(shield(&race, 0), 0.0, "{shields:?}: LeachBeam");
    }
}

#[test]
fn an_opponents_autopilot_and_leach_beam_raise_its_shield() {
    for (weapon, seconds) in [
        (Weapon::Autopilot, AUTOPILOT_SECONDS),
        (Weapon::LeachBeam, LEACH_SECONDS),
    ] {
        let mut race = race_under(WeaponShields::RAISED);
        race.core.sim.set_opponent_autopilot(true);
        race.core.sim.set_held_weapon_fires_after(Some(1));
        race.core.sim.world.ships[1].pickup.weapon = Some(weapon);
        let body = race.core.sim.world.ships[1].physics.body;
        race.core.sim.world.ships[0].physics.body.position = body.position + body.forward() * 60.0;
        for _ in 0..600 {
            race.spend_opponent_pickup(
                1,
                &oag_physics::ShipControls::default(),
                &oag_ai::Field::EMPTY,
            );
            if race.core.sim.world.ships[1].pickup.weapon.is_none() {
                break;
            }
        }
        assert_eq!(shield(&race, 1), seconds, "{weapon:?}");
        assert!(race.shield_of(1).visible(), "{weapon:?}: no shell");
        assert_eq!(shield(&race, 0), 0.0, "{weapon:?}: the target");
    }
}

#[test]
fn a_weapons_shield_protects_and_says_nothing() {
    let mut race = race_under(WeaponShields::RAISED);
    race.core.sim.drain_cues();
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Autopilot);
    let mut buttons = Buttons::new();
    buttons.tick(0);
    race.tick(&PlayerInputs::single(buttons.tick(SQUARE)));
    race.tick(&PlayerInputs::none());
    assert!(shield(&race, 0) > 0.0);
    assert!(
        !race.core.shield_is_up(0),
        "the held Shield voice must stay off"
    );
    assert!(
        !race
            .core
            .sim
            .drain_cues()
            .iter()
            .any(|event| event.cue == Cue::ShieldActive),
        "the announcer must not speak"
    );
    let ship = &mut race.core.sim.world.ships[0];
    let before = ship.physics.shield;
    let hit = oag_physics::damage::apply_weapon(
        &mut ship.physics,
        &ship.handling.dimensions,
        10.0,
        oag_physics::damage::DamageRules::default(),
    );
    assert!(hit.absorbed);
    assert_eq!(ship.physics.shield, before);
}

#[test]
fn a_weapon_replaces_a_longer_shield_and_its_end_takes_down_a_picked_up_one() {
    let mut race = race_under(WeaponShields::RAISED);
    race.core.sim.world.ships[0].raise_shield(5.0);
    fire(&mut race, Weapon::LeachBeam, Some(60.0));
    assert_raised(shield(&race, 0), LEACH_SECONDS);

    // An add-on event raises none, but still ends one.
    for (shields, left) in [(WeaponShields::ENDED, false), (WeaponShields::NONE, true)] {
        let mut race = race_under(shields);
        race.core.sim.world.ships[0].raise_shield(5.0);
        fire(&mut race, Weapon::LeachBeam, None);
        for _ in 0..90 {
            race.tick(&PlayerInputs::none());
        }
        assert_eq!(race.core.sim.world.leach_beams_live(), 0);
        assert_eq!(shield(&race, 0) > 0.0, left, "{shields:?}");
    }
}

#[test]
fn an_absorb_that_cancels_the_autopilot_takes_the_shield_down() {
    let mut race = race_under(WeaponShields::RAISED);
    fire(&mut race, Weapon::Autopilot, None);
    race.core.sim.autopilot_absorb_cancels = true;
    race.spend_pickup_under_autopilot(0, true);
    assert_eq!(race.core.sim.world.ships[0].autopilot_timer, 0.0);
    assert_eq!(shield(&race, 0), 0.0);
}

/// A replay's hand-back borrows the Autopilot's timer without being a pickup.
#[test]
fn the_end_of_a_hand_back_leaves_the_shield_alone() {
    for cancelled in [false, true] {
        let mut race = race_under(WeaponShields::RAISED);
        let half_a_tick = race.core.sim.dt() * 0.5;
        let ship = &mut race.core.sim.world.ships[0];
        ship.raise_shield(5.0);
        ship.handback = true;
        ship.autopilot_timer = half_a_tick;
        if cancelled {
            race.spend_pickup_under_autopilot(0, true);
        } else {
            race.core.tick_autopilot(0);
        }
        assert_eq!(race.core.sim.world.ships[0].autopilot_timer, 0.0);
        assert_eq!(shield(&race, 0), 5.0, "cancelled: {cancelled}");
    }
}
