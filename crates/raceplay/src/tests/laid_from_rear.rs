//! Where a charge is laid: at the rear anchor for Pure, at the body for a title
//! that does not.

use super::*;
use oag_gameplay::PlayerInputs;

/// The Mine's laid position, as its distance behind the craft's body along its
/// own forward, after one tick of a one-charge drop.
fn laid_back_by(from_rear: bool) -> f32 {
    let mut race = race_with_a_grid();
    race.core.sim.laid_from_rear = from_rear;
    race.core.sim.weapons = Some(Arc::new(one_mine_table()));
    race.core.sim.world.ships[0].pickup.weapon = Some(oag_tables::weapons::Weapon::Mine);
    race.core.sim.world.ships[0].pickup.begin_drop(1);
    race.tick(&PlayerInputs::none());
    let body = race.core.sim.world.ships[0].physics.body;
    let laid = race
        .core
        .sim
        .world
        .projectiles
        .slots
        .iter()
        .find(|p| p.kind == Some(oag_tables::weapons::Weapon::Mine))
        .expect("the drop laid a mine")
        .position;
    (body.position - laid).dot(body.forward())
}

/// Pure's `Mine_Init` and `Bomb_Init` take the rear anchor, measured 4.875
/// behind the body. Dropping the rule puts Pure's charges back inside the hull,
/// where the original's are not.
#[test]
fn a_title_that_lays_from_the_rear_starts_its_charge_behind_the_body() {
    let at_body = laid_back_by(false);
    let at_rear = laid_back_by(true);
    assert!(
        at_body.abs() < 0.5,
        "without the rule, at the body: {at_body}"
    );
    assert!(
        (at_rear - 4.875).abs() < 0.5,
        "with it, at the rear anchor: {at_rear}"
    );
}

/// Pure, 2048 and Omega say so in their own data. Pulse's anchor is measured the same and not wired
/// (`docs/ghidra/functions/psp-pulse-usa/mine.md`, "A real press lays at the rear
/// anchor").
#[test]
fn the_titles_with_a_read_anchor_lay_from_the_rear() {
    for title in [oag_pure::TITLE, oag_2048::TITLE, oag_omega::TITLE] {
        assert!(
            title.looks.laid_from_rear.applies_everywhere(),
            "{}",
            title.name
        );
    }
}
