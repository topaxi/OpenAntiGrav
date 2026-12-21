//! The attributes 2048's prototype crafts author beyond their weapon set
//! (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`).

use super::*;
use oag_gameplay::PlayerInputs;
use oag_tables::weapons::Weapon;

fn table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Cannon"><Stats absorb="20" rounds="30" rate="20" damage_per_bullet="1" slowdown_time="0"/></Weapon>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// A race past its countdown whose craft holds a full Cannon and a half-empty pool.
fn holding_a_cannon() -> Race {
    let mut race = race_with_weapon_table(Mode::SingleRace, Vec::new(), 0.0, table());
    race.core.sim.world.tick = oag_race::COUNTDOWN_TICKS;
    let ship = &mut race.core.sim.world.ships[0];
    ship.pickup.weapon = Some(Weapon::Cannon);
    ship.pickup.cannon_rounds = 30;
    ship.physics.shield = 10.0;
    race
}

/// The pool and the held weapon after one absorb press.
fn press_absorb(mut race: Race) -> (f32, Option<Weapon>) {
    let mut buttons = Buttons::new();
    race.tick(&PlayerInputs::single(buttons.tick(CIRCLE)));
    let ship = &race.core.sim.world.ships[0];
    (ship.physics.shield, ship.pickup.weapon)
}

#[test]
fn an_absorb_pays_the_pool_and_spends_the_weapon() {
    let (shield, weapon) = press_absorb(holding_a_cannon());
    assert!(
        shield >= 30.0 - 1.0,
        "paid the Cannon's absorb figure: {shield}"
    );
    assert_eq!(weapon, None);
}

#[test]
fn a_craft_that_cannot_absorb_still_spends_the_weapon_but_is_paid_nothing() {
    let mut race = holding_a_cannon();
    race.core.sim.world.ships[0].armament.can_absorb = false;
    let (shield, weapon) = press_absorb(race);
    assert!(shield <= 10.0 + 1.0e-3, "no energy: {shield}");
    assert_eq!(weapon, None, "the press still takes the weapon");
}

/// The pool after sixty idle ticks past the countdown, for a craft authoring `rate` a second.
fn pool_after_a_second(mode: Mode, rate: f32) -> f32 {
    let mut race = race_with_weapon_table(mode, Vec::new(), 0.0, table());
    race.core.sim.world.tick = oag_race::COUNTDOWN_TICKS;
    race.core.sim.world.ships[0].armament.regenerate = rate;
    race.core.sim.world.ships[0].physics.shield = 10.0;
    for _ in 0..60 {
        race.tick(&PlayerInputs::none());
    }
    race.core.sim.world.ships[0].physics.shield
}

#[test]
fn a_craft_that_regenerates_regains_its_authored_rate_a_second() {
    let regained =
        pool_after_a_second(Mode::SingleRace, 5.0) - pool_after_a_second(Mode::SingleRace, 0.0);
    assert!((regained - 5.0).abs() < 0.2, "regained {regained}");
}

#[test]
fn the_zone_family_reads_no_regeneration() {
    assert_eq!(
        pool_after_a_second(Mode::Zone, 5.0),
        pool_after_a_second(Mode::Zone, 0.0)
    );
    for mode in [Mode::Zone, Mode::Detonator, Mode::ZoneBattle] {
        assert!(
            !crate::weapons::regeneration::mode_regenerates(mode),
            "{mode:?}"
        );
    }
    assert!(crate::weapons::regeneration::mode_regenerates(
        Mode::SingleRace
    ));
}

#[test]
fn regeneration_is_clamped_at_the_pool_maximum() {
    let mut race = race_with_weapon_table(Mode::SingleRace, Vec::new(), 0.0, table());
    race.core.sim.world.tick = oag_race::COUNTDOWN_TICKS;
    race.core.sim.world.ships[0].armament.regenerate = 1000.0;
    let max = race.core.sim.world.ships[0].handling.dimensions.shield;
    race.core.sim.world.ships[0].physics.shield = max - 1.0;
    race.tick(&PlayerInputs::none());
    assert_eq!(race.core.sim.world.ships[0].physics.shield, max);
}

#[test]
fn an_eliminator_absorb_by_a_craft_that_cannot_absorb_arms_no_shield() {
    let table = oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Cannon"><Stats absorb="20" rounds="30" rate="20" damage_per_bullet="1" slowdown_time="0"/></Weapon>
             <Weapon type="Shield"><Stats absorb="1" time="1.0"/></Weapon>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse");
    let arms_a_shield = |can_absorb: bool| {
        let mut race = race_with_weapon_table(Mode::Eliminator, Vec::new(), 0.0, table.clone());
        let ship = &mut race.core.sim.world.ships[0];
        ship.pickup.weapon = Some(Weapon::Cannon);
        ship.armament.can_absorb = can_absorb;
        race.eliminator_absorb(0);
        let ship = &race.core.sim.world.ships[0];
        assert_eq!(ship.pickup.weapon, None, "the weapon is spent either way");
        ship.physics.shield_pickup_timer > 0.0
    };
    assert!(arms_a_shield(true), "the control arms the Shield");
    assert!(!arms_a_shield(false));
}
