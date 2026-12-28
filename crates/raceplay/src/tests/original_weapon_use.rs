//! `FireLaw::Original` spends a Mine, a Bomb and a Cannon as well as the forward weapons,
//! at every difficulty, and an Eliminator's absorb raises the Shield
//! (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`).

use super::*;
use oag_tables::weapons::Weapon;

const SLOT: usize = 1;

/// The grid fixture in an Eliminator on the original's law, on a Novice's pilot, whose own
/// trigger is zero, with `weapon` in [`SLOT`]'s hands past the hold time. `odds` multiplies
/// the fire roll and `absorb` the absorb roll.
fn holding(
    table: oag_tables::weapons::WeaponStats,
    weapon: Weapon,
    odds: f32,
    absorb: f32,
) -> Race {
    let mut race = race_with_a_grid();
    for state in &mut race.core.sim.world.race {
        state.mode = Mode::Eliminator;
    }
    race.core.sim.weapons = Some(Arc::new(table));
    let row = |name: &str| {
        format!(r#"<{name} useAgainstPlayer="{odds}" useAgainstAI="{odds}" absorb="{absorb}"/>"#)
    };
    let xml = format!(
        "<WeaponAIStats>{}{}{}</WeaponAIStats>",
        row("Mines"),
        row("Bomb"),
        row("Cannon")
    );
    race.core.sim.weapon_ai = Some(Arc::new(
        oag_tables::weapons::ai::parse(&xml).expect("the fixture odds must parse"),
    ));
    race.core.sim.set_fire_law(crate::FireLaw::Original);
    Arc::make_mut(&mut race.core.sim.ai_pilots)[SLOT].trigger = oag_ai::Span {
        low: 0.0,
        high: 0.0,
    };
    let ship = &mut race.core.sim.world.ships[SLOT];
    ship.pickup.weapon = Some(weapon);
    ship.weapon_ai.held_ticks = oag_ai::weapon_ai::HOLD_TICKS;
    race
}

/// A craft on [`SLOT`]'s nose, so an aimed weapon has a target in its path.
fn put_a_target_on_the_nose(race: &mut Race) {
    let ships = &mut race.core.sim.world.ships;
    let body = &ships[SLOT].physics.body;
    let (position, forward) = (body.position, body.forward());
    let target = &mut ships[0].physics;
    target.body.position = position + forward * 100.0;
    target.body.linear_velocity = forward * 150.0;
    target.craft_state = oag_physics::CraftState::Racing;
}

fn decide(race: &mut Race) {
    race.spend_opponent_pickup(
        SLOT,
        &oag_physics::ShipControls::default(),
        &oag_ai::Field::EMPTY,
    );
}

#[test]
fn a_mine_is_laid_on_the_original_roll_by_a_pilot_with_no_trigger_of_its_own() {
    // Odds that pass any roll, then odds that pass none.
    let mut sure = holding(one_mine_table(), Weapon::Mine, 1.0e6, 0.0);
    decide(&mut sure);
    assert!(
        sure.core.sim.world.ships[SLOT].pickup.is_dropping(),
        "the passed roll laid nothing"
    );

    let mut never = holding(one_mine_table(), Weapon::Mine, 1.0e-9, 0.0);
    decide(&mut never);
    let held = &never.core.sim.world.ships[SLOT].pickup;
    assert_eq!(held.weapon, Some(Weapon::Mine));
    assert!(!held.is_dropping(), "laid on a failed roll");
}

#[test]
fn a_cannon_fires_off_the_held_trigger_and_not_off_the_decision() {
    let rounds = |race: &Race| {
        race.core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .filter(|p| p.kind == Some(Weapon::Cannon) && p.owner == SLOT as u8)
            .count()
    };
    let seed = |held: bool| {
        (0..)
            .find(|&seed| oag_ai::weapon_ai::cannon_trigger_held(seed) == held)
            .expect("both draws exist")
    };
    for held in [true, false] {
        // The decision passes every time: it must fire nothing by itself.
        let mut race = holding(one_cannon_table(), Weapon::Cannon, 1.0e6, 0.0);
        race.core.sim.world.ships[SLOT].driver.seed = seed(held);
        for _ in 0..30 {
            decide(&mut race);
            race.advance_cannons(&oag_gameplay::PlayerInputs::none());
        }
        assert_eq!(rounds(&race) > 0, held, "trigger held: {held}");
        assert_eq!(
            race.core.sim.world.ships[SLOT].pickup.weapon.is_none(),
            held,
            "an unheld trigger keeps the Cannon, a held one empties it"
        );
    }
}

/// Omega's weapon AI holds the use button itself after a passed fire, and the Cannon fires off
/// it: the seed's share of held triggers is not asked
/// (`docs/ghidra/functions/ps4-omega-eu/opponent-cannon.md`).
#[test]
fn where_the_weapon_ai_writes_the_held_byte_a_cannon_fires_off_the_decision_alone() {
    let rounds = |race: &Race| {
        race.core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .filter(|p| p.kind == Some(Weapon::Cannon) && p.owner == SLOT as u8)
            .count()
    };
    let seed = |held: bool| {
        (0..)
            .find(|&seed| oag_ai::weapon_ai::cannon_trigger_held(seed) == held)
            .expect("both draws exist")
    };
    for share in [true, false] {
        // The decision passes every time: every craft fires, whatever its seed's share.
        let mut passes = holding(wall_fixture_weapons_table(), Weapon::Cannon, 1.0e6, 0.0);
        put_a_target_on_the_nose(&mut passes);
        passes.core.sim.fire_terms.cannon_held_by_decision = true;
        passes.core.sim.world.ships[SLOT].driver.seed = seed(share);
        for _ in 0..30 {
            decide(&mut passes);
            passes.advance_cannons(&oag_gameplay::PlayerInputs::none());
        }
        assert!(
            rounds(&passes) > 0,
            "share {share}: the passed roll fired nothing"
        );

        // The decision never passes: no craft fires, whatever its seed's share.
        let mut fails = holding(wall_fixture_weapons_table(), Weapon::Cannon, 1.0e-9, 0.0);
        put_a_target_on_the_nose(&mut fails);
        fails.core.sim.fire_terms.cannon_held_by_decision = true;
        fails.core.sim.world.ships[SLOT].driver.seed = seed(share);
        for _ in 0..60 {
            decide(&mut fails);
            fails.advance_cannons(&oag_gameplay::PlayerInputs::none());
        }
        assert_eq!(
            rounds(&fails),
            0,
            "share {share}: fired off the heap's byte"
        );
        assert_eq!(
            fails.core.sim.world.ships[SLOT].pickup.weapon,
            Some(Weapon::Cannon)
        );
    }
}

/// One passed fire holds the button for [`oag_ai::weapon_ai::TRIGGER_TICKS`], the passes in
/// between decide nothing, and the next pass that passes holds it again.
#[test]
fn a_passed_fire_holds_a_cannons_trigger_for_its_time_and_the_next_one_holds_it_again() {
    let mut race = holding(wall_fixture_weapons_table(), Weapon::Cannon, 1.0e6, 0.0);
    put_a_target_on_the_nose(&mut race);
    race.core.sim.fire_terms.cannon_held_by_decision = true;
    let held = |race: &Race| race.core.sim.world.ships[SLOT].weapon_ai.trigger_held();
    let time = usize::from(oag_ai::weapon_ai::TRIGGER_TICKS);
    assert!(!held(&race));
    for pass in 1..=time {
        decide(&mut race);
        assert!(held(&race), "pass {pass}");
        assert_eq!(race.core.sim.cannon_trigger_held(SLOT), Some(true));
    }
    decide(&mut race);
    assert!(!held(&race), "let go on the pass after the time");
    assert_eq!(race.core.sim.cannon_trigger_held(SLOT), Some(false));
    decide(&mut race);
    assert!(held(&race), "the next passed fire holds it again");
}

/// Letting go between two squeezes of one tick: a title whose release zeroes the reload clock
/// fires on each, Pulse's clock waits out what is left of the first round's reload
/// (`docs/ghidra/functions/ps4-omega-eu/opponent-cannon.md`).
#[test]
fn a_release_zeroes_the_cannons_reload_only_where_the_title_says() {
    let squeeze = |buttons: u32| {
        let mut input = oag_gameplay::input::Input::new();
        input.begin_frame(buttons);
        oag_gameplay::PlayerInputs::single(oag_gameplay::InputSnapshot {
            buttons: input,
            ..oag_gameplay::InputSnapshot::new()
        })
    };
    let down = oag_gameplay::input::Button::Square.bit();
    for (zeroes, expected) in [(true, 2), (false, 1)] {
        let mut race = holding(one_cannon_table(), Weapon::Cannon, 1.0e-9, 0.0);
        race.core.sim.cannon_release_zeroes_clock = zeroes;
        let person = &mut race.core.sim.world.ships[0].pickup;
        person.weapon = Some(Weapon::Cannon);
        for buttons in [down, 0, down] {
            race.advance_cannons(&squeeze(buttons));
        }
        let fired = race
            .core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .filter(|p| p.kind == Some(Weapon::Cannon) && p.owner == 0)
            .count();
        assert_eq!(fired, expected, "zeroes: {zeroes}");
    }
}

/// A Cannon that is gone lets the button go, whatever is left of its time.
#[test]
fn a_cannon_that_is_gone_lets_the_trigger_go() {
    let mut race = holding(wall_fixture_weapons_table(), Weapon::Cannon, 1.0e6, 0.0);
    put_a_target_on_the_nose(&mut race);
    race.core.sim.fire_terms.cannon_held_by_decision = true;
    decide(&mut race);
    assert!(race.core.sim.world.ships[SLOT].weapon_ai.trigger_held());
    race.core.sim.world.ships[SLOT].pickup.weapon = None;
    decide(&mut race);
    assert!(!race.core.sim.world.ships[SLOT].weapon_ai.trigger_held());
}

#[test]
fn an_opponents_eliminator_absorb_raises_the_shield() {
    let table = super::eliminator::mine_and_unpicked_shield_table();
    let mut race = holding(table, Weapon::Mine, 1.0e-9, 1.0e6);
    race.core.sim.world.ships[SLOT].physics.shield = 10.0;
    decide(&mut race);
    let ship = &race.core.sim.world.ships[SLOT];
    assert_eq!(ship.pickup.weapon, None, "the absorb kept the weapon");
    assert_eq!(ship.physics.shield_pickup_timer, 1.25, "no Shield went up");
    assert_eq!(ship.physics.shield, 10.0, "an Eliminator pays no energy");
}
