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

/// Pure, HD, 2048 and Omega say so in their own data (HD:
/// `docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md`, "The lay point"). Pulse's anchor is
/// measured the same and not wired
/// (`docs/ghidra/functions/psp-pulse-usa/mine.md`, "A real press lays at the rear
/// anchor").
#[test]
fn the_titles_with_a_read_anchor_lay_from_the_rear() {
    for title in [
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ] {
        assert!(
            title.looks.laid_from_rear.applies_everywhere(),
            "{}",
            title.name
        );
    }
}

/// The lives of a five-mine volley as laid: `Mine_PlaceAt` adds `0.6` for each mine already live,
/// and the running original's five read 7.0, 7.6, 8.2, 8.8 and 9.4.
#[test]
fn each_mine_of_an_hd_volley_outlasts_the_last_by_0_6() {
    for (on, step) in [(false, 0.0), (true, 0.6)] {
        let mut race = race_with_a_grid();
        race.core.sim.laid_from_rear = true;
        race.core.sim.laid_mines_outlive_the_last = on;
        race.core.sim.weapons = Some(Arc::new(one_mine_table()));
        race.core.sim.world.ships[0].pickup.weapon = Some(oag_tables::weapons::Weapon::Mine);
        race.core.sim.world.ships[0].pickup.begin_drop(5);
        for _ in 0..30 {
            race.tick(&PlayerInputs::none());
        }
        let slots = &race.core.sim.world.projectiles.slots;
        let lives: Vec<f32> = slots
            .iter()
            .filter(|p| p.kind == Some(oag_tables::weapons::Weapon::Mine))
            .map(|p| p.age + p.lifetime)
            .collect();
        assert_eq!(lives.len(), 5);
        for pair in lives.windows(2) {
            assert!((pair[1] - pair[0] - step).abs() < 1e-3, "{on}: {lives:?}");
        }
    }
    let looks = &oag_hd::TITLE.looks;
    assert!(looks.laid_mines_outlive_the_last.applies_everywhere());
}
