//! The two damage sources that take a pad back off the 2048 prototype's meter, wall contact
//! and weapons, at the places the race charges them
//! (`docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md`, "What drives the meter").

use super::*;

/// Fails if `count_wall_contact` or `charge_weapon_damage` stops reaching the meter, or if a
/// craft under a fired Shield loses a pad to a wall.
#[test]
fn wall_and_weapon_damage_each_take_a_counted_pad_back() {
    let mut race = race_with_weapon_table(
        Mode::SingleRace,
        enveloping_pad(),
        0.0,
        oag_tables::weapons::parse(
            r#"<WeaponStats><Weapon type="Global"><Stats slowdown_limit="0"/></Weapon></WeaponStats>"#,
        )
        .expect("the fixture table must parse"),
    );
    let sim = &mut race.core.sim;
    sim.world.ships[0].armament.pad_meter = Some(10);
    for _ in 0..4 {
        sim.meter_pad(0);
    }
    let count = |sim: &crate::sim::RaceSim| sim.world.ships[0].pad_meter.count;
    let cool = |sim: &mut crate::sim::RaceSim| {
        for _ in 0..60 {
            sim.tick_pad_meters();
        }
    };
    let rules = oag_physics::damage::DamageRules {
        weapons: true,
        damage: true,
        fixed: None,
        recovery: oag_physics::Recovery::PULSE,
    };
    let wall = oag_physics::wall::WallResponse {
        contacts: 1,
        impulse_sum: 100.0,
        ..Default::default()
    };

    sim.count_wall_contact(0, true, &wall, rules);
    assert_eq!(count(sim), 3, "a wall");

    cool(sim);
    let before = sim.shields();
    sim.world.ships[0].physics.shield -= 5.0;
    sim.charge_weapon_damage(&before);
    assert_eq!(count(sim), 2, "a weapon");

    cool(sim);
    sim.world.ships[0].physics.shield_pickup_timer = 1.0;
    sim.count_wall_contact(0, true, &wall, rules);
    assert_eq!(count(sim), 2, "a shielded craft pays nothing");
}
