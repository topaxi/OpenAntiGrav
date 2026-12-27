//! The lights of a title with its own table: each law at a few ages, and that a detonation or
//! a flight reaches the frame's list in a race.

use super::super::table::{
    FlashKind, bomb_records, fading_record, plasma_blast_record, quake_records,
};
use super::*;
use oag_tables::weapons::Weapon;
use oag_title::weapon_lights::WeaponLights;

fn table_of(title: &'static oag_title::Title) -> &'static WeaponLights {
    title.weapon_lights.expect("this title has its own lights")
}

fn race_of(title: &'static oag_title::Title) -> Race {
    let mut race = race_with_a_grid();
    race.view.hd_trail_active = true;
    race.view.weapon_lights = Some(table_of(title));
    race
}

fn added(race: &Race) -> Vec<SpuLight> {
    race.hd_spu_lights()[race.hd_engine_lights().len()..].to_vec()
}

#[test]
fn only_2048_and_omega_have_their_own_table() {
    for title in [oag_hd::TITLE, oag_pulse::TITLE, oag_pure::TITLE] {
        assert!(title.weapon_lights.is_none(), "{}", title.name);
    }
    table_of(oag_2048::TITLE);
    table_of(oag_omega::TITLE);
}

/// 2048's blast shrinks as `(1 - t / 1.5)^2`, loses green with it and is linear.
#[test]
fn a_2048_bomb_shrinks_to_nothing_over_a_second_and_a_half() {
    let table = table_of(oag_2048::TITLE);
    let at = Vec3::new(1.0, 2.0, 3.0);
    let [near, far] = bomb_records(table, at, 0.0).unwrap();
    assert_eq!(near.position, [1.0, 2.0, 3.0, 1.0]);
    assert_eq!(near.colour, [500.0, 200.0, 50.0, 40.0]);
    assert_eq!(far.colour, [20.0, 5.0, 0.5, 100.0]);
    let [near, far] = bomb_records(table, at, 0.75).unwrap();
    assert_eq!(near.colour, [500.0, 125.0, 50.0, 10.0]);
    assert_eq!(far.colour, [20.0, 5.0, 0.5, 25.0]);
    assert!(bomb_records(table, at, 1.5).is_none());
}

/// Omega's races are HD-lineage modes: its blast holds its reach to 1.5 s.
#[test]
fn an_omega_bomb_runs_hds_phases_with_no_exponent() {
    let [near, far] = bomb_records(table_of(oag_omega::TITLE), Vec3::ZERO, 1.0).unwrap();
    assert_eq!(near.colour[3], 40.0);
    assert_eq!(far.colour[3], 100.0);
    assert_eq!((near.position[3], far.position[3]), (1.0, 1.0));
}

#[test]
fn the_2048_rocket_and_missile_blasts_fade_as_the_square() {
    let table = table_of(oag_2048::TITLE);
    let wall = fading_record(Vec3::ZERO, table.rocket_wall, 0.2).unwrap();
    assert_eq!(wall.colour, [50.0, 20.0, 5.0, 15.0]);
    assert!(fading_record(Vec3::ZERO, table.rocket_wall, 0.4).is_none());
    let missile = fading_record(Vec3::ZERO, table.missile_blast, 0.25).unwrap();
    assert_eq!(missile.colour, [50.0, 20.0, 5.0, 20.0]);
    assert!(fading_record(Vec3::ZERO, table.missile_blast, 0.5).is_none());
}

#[test]
fn the_plasma_detonation_reaches_less_as_one_minus_the_square() {
    let blast = table_of(oag_2048::TITLE).plasma_blast;
    let half = plasma_blast_record(Vec3::ZERO, blast, 0.65).unwrap();
    assert_eq!(half.colour, [2.0, 6.0, 20.0, 75.0]);
    assert!(plasma_blast_record(Vec3::ZERO, blast, 1.3).is_none());
    let omega = table_of(oag_omega::TITLE).plasma_blast;
    assert_eq!(omega.light.colour, [14.0, 10.0, 14.0]);
}

#[test]
fn the_quake_pair_stands_above_and_along_the_road() {
    let table = table_of(oag_2048::TITLE);
    let [high, trailing] = quake_records(table, -Vec3::X, Vec3::X, Vec3::Y);
    assert_eq!(high.position, [0.0, 10.0, 0.0, 1.0]);
    assert_eq!(high.colour, [30.0, 6.0, 0.1, 100.0]);
    assert_eq!(trailing.position, [0.0, 0.0, 30.0, 1.0]);
    assert_eq!(trailing.colour, [700.0, 50.0, 0.0, 23.0]);
}

/// A 2048 Bomb detonation reaches the frame: dropping the spawn, the pool's advance or the
/// list's read fails this.
#[test]
fn a_2048_bomb_detonation_lights_the_frame_until_it_is_spent() {
    let mut race = race_of(oag_2048::TITLE);
    race.view.ignite_blast(
        &race.core,
        Weapon::Bomb,
        Vec3::new(3.0, 4.0, 5.0),
        None,
        Quat::IDENTITY,
    );
    let lights = added(&race);
    assert_eq!(lights.len(), 2);
    assert_eq!(lights[0].position, [3.0, 4.0, 5.0, 1.0]);
    for _ in 0..100 {
        race.view.advance_bomb_blast_models(1.0 / 60.0);
    }
    assert!(added(&race).is_empty());
}

/// The craft hit is one submission: one tick, then gone. The wall hit keeps burning.
#[test]
fn a_2048_rocket_hit_on_a_craft_lights_one_tick() {
    let mut race = race_of(oag_2048::TITLE);
    race.view.ignite_blast(
        &race.core,
        Weapon::Rocket,
        Vec3::ONE,
        Some(1),
        Quat::IDENTITY,
    );
    race.view
        .ignite_blast(&race.core, Weapon::Rocket, Vec3::ONE, None, Quat::IDENTITY);
    race.view.advance_bomb_blast_models(1.0 / 60.0);
    assert_eq!(added(&race).len(), 2);
    race.view.advance_bomb_blast_models(1.0 / 60.0);
    let left = added(&race);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].colour[..3], [50.0, 20.0, 5.0]);
}

/// The track blast's pool holds three.
#[test]
fn a_fourth_wall_blast_raises_no_light() {
    let mut race = race_of(oag_2048::TITLE);
    for _ in 0..4 {
        race.view
            .start_light_flash(FlashKind::RocketWall, Vec3::ZERO, 0.0);
    }
    assert_eq!(added(&race).len(), 3);
}

/// HD's own laws do not run beside the table's.
#[test]
fn a_title_with_a_table_takes_no_hd_bomb_record() {
    let mut race = race_of(oag_omega::TITLE);
    race.view.hd_bomb_blast = true;
    race.view.hd_bomb_blasts[0] = Some(crate::bomb_blast::hd::HdBlast::new(Vec3::ZERO, Vec3::Y));
    assert!(added(&race).is_empty());
}

/// A raised Shield lights the road from two units over its craft, whoever holds it, while the
/// shell is drawn. Zone Battle's gate keeps it off.
#[test]
fn a_raised_shield_lights_every_mode_but_zone_battle() {
    for title in [oag_2048::TITLE, oag_omega::TITLE] {
        let mut race = race_of(title);
        assert!(added(&race).is_empty(), "{}: no Shield is up", title.name);
        for slot in [0, 1] {
            race.view.shield[slot].activate();
        }
        let lights = added(&race);
        assert_eq!(lights.len(), 2, "{}", title.name);
        let craft = race.view.ship_model_matrix_of(&race.core, 1);
        let at = craft.w_axis.truncate() + craft.y_axis.truncate().normalize() * 2.0;
        assert_eq!(lights[1].position, [at.x, at.y, at.z, 1.0]);
        assert_eq!(lights[1].colour, [2.0, 9.0, 10.0, 5.0]);

        race.core.sim.world.zone_battle = Some(Default::default());
        assert!(added(&race).is_empty(), "{}: Zone Battle", title.name);
    }
}
