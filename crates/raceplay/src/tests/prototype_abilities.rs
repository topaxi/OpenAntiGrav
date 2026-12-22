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

/// What an absorb of a Cannon with `rounds` of its 30 left pays, the fixture's `absorb` being 20.
fn absorbed(by_magazine: bool, rounds: u8) -> f32 {
    let mut race = holding_a_cannon();
    race.core.sim.cannon_absorb_by_magazine = by_magazine;
    race.core.sim.world.ships[0].pickup.cannon_rounds = rounds;
    press_absorb(race).0 - 10.0
}

/// 2048's `Craft_AbsorbHeldWeapon` pays `absorb * rounds / magazine` for an ungifted Cannon
/// (`docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md`, "Absorb").
#[test]
fn an_absorbed_cannon_pays_the_share_of_the_magazine_left() {
    for (rounds, paid) in [(30, 20.0), (15, 10.0), (1, 20.0 / 30.0)] {
        let got = absorbed(true, rounds);
        assert!((got - paid).abs() < 1.0e-3, "{rounds} rounds paid {got}");
        let whole = absorbed(false, rounds);
        assert!(
            (whole - 20.0).abs() < 1.0e-3,
            "Pulse's whole figure: {whole}"
        );
    }
}

/// The pool after `ticks` idle ticks of a Time Trial (damage off) starting at `shield`.
fn recovered(recovery: oag_physics::Recovery, shield: f32, ticks: u32) -> f32 {
    let mut race = race_with_weapon_table(Mode::TimeTrial, Vec::new(), 0.0, table());
    race.core.sim.world.tick = oag_race::COUNTDOWN_TICKS;
    race.core.sim.damage_recovery = recovery;
    race.core.sim.world.ships[0].physics.shield = shield;
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
    }
    race.core.sim.world.ships[0].physics.shield
}

/// 2048's damage-off arm is `max(shield + 10 * dt, 20)`: a craft above the floor keeps
/// climbing, one below is raised to it at once.
#[test]
fn a_damage_off_craft_recovers_at_the_titles_rate_and_floor() {
    let vita = oag_physics::Recovery {
        per_second: 10.0,
        floor: 20.0,
    };
    let above = recovered(vita, 50.0, 60);
    assert!((above - 60.0).abs() < 1.0e-3, "{above}");
    let pulse = recovered(oag_physics::Recovery::PULSE, 50.0, 60);
    assert!((pulse - 54.0).abs() < 1.0e-3, "{pulse}");
    // Raised to the floor in the first tick, whichever of the contact pass and the
    // integrator reaches it first.
    let below = recovered(vita, 1.0, 1);
    assert!((20.0..20.2).contains(&below), "below the floor: {below}");
}

/// A new pad counts and posts the prototype's cue once; staying on it does neither.
#[test]
fn a_counted_pad_posts_the_prototypes_cue_once() {
    let mut race = race_with_pads(Mode::SingleRace, enveloping_pad());
    race.core.sim.world.ships[0].armament.pad_meter = Some(10);
    let posted = |race: &mut Race| {
        race.tick(&PlayerInputs::none());
        race.core
            .sim
            .drain_cues()
            .iter()
            .filter(|event| event.cue == oag_gameplay::cue::Cue::SpeedupPadProto)
            .count()
    };
    let mut counted = Vec::new();
    for tick in 0..12 {
        // Leaving the pad and arriving again.
        if tick % 2 == 0 {
            race.core.sim.pad_current[0] = None;
        }
        let cues = posted(&mut race);
        counted.push((cues, race.core.sim.world.ships[0].pad_meter.count));
    }
    let want: Vec<(usize, u8)> = (0..12)
        .map(|tick| (usize::from(tick % 2 == 0), tick / 2 + 1))
        .collect();
    assert_eq!(counted, want);
}

/// A craft with no meter posts nothing on a pad.
#[test]
fn a_craft_with_no_meter_posts_no_prototype_cue() {
    let mut race = race_with_pads(Mode::SingleRace, enveloping_pad());
    race.tick(&PlayerInputs::none());
    assert!(
        race.core
            .sim
            .drain_cues()
            .iter()
            .all(|event| event.cue != oag_gameplay::cue::Cue::SpeedupPadProto)
    );
    assert_eq!(race.core.sim.world.ships[0].pad_meter.count, 0);
}

/// The speed after two seconds of throttle for a craft with `count` of 10 pads counted and a
/// 250 engine range, the Feisar prototype's.
fn speed_with(count: u8, meter: bool) -> f32 {
    let mut race = race_with_weapon_table(Mode::SingleRace, Vec::new(), 0.0, table());
    race.core.sim.world.tick = oag_race::COUNTDOWN_TICKS;
    let ship = &mut race.core.sim.world.ships[0];
    if meter {
        ship.armament.pad_meter = Some(10);
    }
    ship.armament.pad_engine_range = 250.0;
    ship.pad_meter.count = count;
    ship.handling.engine.amount = 1.0;
    let mut buttons = Buttons::new();
    for _ in 0..120 {
        race.tick(&PlayerInputs::single(buttons.tick(CROSS)));
    }
    race.core.sim.world.ships[0]
        .physics
        .body
        .linear_velocity
        .length()
}

/// The count reaches the force law: below the middle the craft is slower than one with no
/// meter, at the middle equal, above faster.
#[test]
fn the_counted_pads_move_the_engine_in_the_step() {
    let stock = speed_with(0, false);
    let [empty, middle, full] = [0, 5, 10].map(|count| speed_with(count, true));
    assert_eq!(middle, stock);
    assert!(empty < stock && full > stock, "{empty} {stock} {full}");
}

/// The count is part of the `World`: a race restored from a copy of it flies on with the same
/// pads, and hashes as the one it was copied from.
#[test]
fn a_restored_race_keeps_its_counted_pads() {
    let metered = || {
        let mut race = race_with_pads(Mode::SingleRace, enveloping_pad());
        race.core.sim.world.ships[0].armament.pad_meter = Some(10);
        race
    };
    let hash = |race: &Race| oag_gameplay::hash_world(&race.core.sim.world);
    let count = |race: &Race| race.core.sim.world.ships[0].pad_meter.count;
    let mut race = metered();
    race.tick(&PlayerInputs::none());
    assert_eq!(count(&race), 1);
    let saved = race.core.sim.world.clone();

    let mut restored = metered();
    assert_ne!(hash(&restored), hash(&race));
    restored.core.sim.world = saved;
    assert_eq!(count(&restored), 1);
    assert_eq!(hash(&restored), hash(&race));

    let mut emptied = race.core.sim.world.clone();
    emptied.ships[0].pad_meter = Default::default();
    assert_ne!(
        oag_gameplay::hash_world(&emptied),
        hash(&race),
        "the count is hashed"
    );
}
