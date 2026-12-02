//! The race feeds the tally the in-race awards beyond the zone step, the kill and the held
//! place: laps, the launch, the pads, the barrel roll and air time, the player's place and the
//! weapon hits, each from the edge the simulation already reports.

use super::*;
use crate::xp_tally::XpTally;
use oag_gameplay::PlayerInputs;
use oag_tables::weapons::Weapon;
use oag_tables::xp::{Awards, Column};

/// Every award these edges pay, at its own index as the value so a swapped pair reads as a
/// wrong total.
fn table() -> Awards {
    let rows: String = [4, 5, 7, 8, 11, 12, 13, 17, 21, 22, 23, 32, 33, 44, 58]
        .iter()
        .map(|i| {
            format!(r#"<Award index="{i}" name="a{i}" zone="{i}" elim="{i}" zombie="{i}" race="{i}" speed="{i}"/>"#)
        })
        .collect();
    Awards::parse(&format!("<XPAwards>{rows}</XPAwards>")).expect("fixture")
}

fn armed(mut race: Race) -> Race {
    race.core.sim.arm_xp(XpTally::new(table(), Column::Race));
    race
}

fn paid(race: &Race, index: u32) -> u32 {
    race.core.sim.xp_tally().expect("armed").times_paid(index)
}

fn past_the_countdown(race: &mut Race, ticks: u64) {
    for _ in 0..oag_race::COUNTDOWN_TICKS + ticks {
        race.tick(&PlayerInputs::none());
    }
}

/// Fails if the launch edge stops feeding the tally.
#[test]
fn a_perfect_launch_pays_boost_start() {
    let mut race = armed(Race::start(
        perfect_start::launch_setup(),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    let mut buttons = Buttons::new();
    for tick in 0..oag_race::COUNTDOWN_TICKS + 40 {
        let press = tick >= oag_race::COUNTDOWN_TICKS + 12;
        race.tick(&PlayerInputs::single(buttons.tick(if press {
            CROSS
        } else {
            0
        })));
    }
    assert_eq!(paid(&race, 11), 1);
}

/// Zone grades no launch, so the same press pays no `Boost start`. Fails if the grader runs in Zone.
#[test]
fn a_zone_launch_pays_no_boost_start() {
    let mut race = armed(Race::start(
        perfect_start::launch_setup_in(oag_race::Mode::Zone),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    let mut buttons = Buttons::new();
    for tick in 0..oag_race::COUNTDOWN_TICKS + 40 {
        let press = tick >= oag_race::COUNTDOWN_TICKS + 12;
        race.tick(&PlayerInputs::single(buttons.tick(if press {
            CROSS
        } else {
            0
        })));
    }
    assert_eq!(paid(&race, 11), 0);
}

/// Fails if the grant stops feeding the tally, or the countdown stops gating it.
#[test]
fn a_pad_pickup_pays_once_the_race_is_on_and_not_on_the_grid() {
    let mut race = armed(race_with_weapon_pads(
        Mode::SingleRace,
        enveloping_pad(),
        1.0,
    ));
    race.tick(&PlayerInputs::none());
    assert!(
        race.core.ship_pickup().is_some(),
        "sanity: the pad granted on the grid"
    );
    assert_eq!(paid(&race, 8), 0, "the grid is not racing");

    past_the_countdown(&mut race, 2);
    race.core.sim.world.ships[0].pickup.weapon = None;
    race.core.sim.weapon_pad_current[0] = None;
    race.core.sim.weapon_pad_distance[0].fill(0.0);
    race.core.sim.weapon_pad_refresh_left.fill(0.0);
    race.tick(&PlayerInputs::none());
    assert!(
        race.core.ship_pickup().is_some(),
        "sanity: the pad granted again"
    );
    assert_eq!(paid(&race, 8), 1);
}

/// One speed pad entry: forgets the entry edge and ticks.
fn enter_the_speed_pad(race: &mut Race) {
    race.core.sim.pad_current[0] = None;
    race.core.sim.pad_distance[0].fill(0.0);
    race.tick(&PlayerInputs::none());
}

/// Fails if the speed pad's entry stops feeding the tally, or a craft facing back down the track
/// starts being paid.
#[test]
fn a_speed_pad_pays_facing_forward_and_not_facing_back() {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::SingleRace;
    setup.speedup_pads = enveloping_pad();
    let mut race = armed(Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    past_the_countdown(&mut race, 2);
    let before = paid(&race, 7);
    enter_the_speed_pad(&mut race);
    assert_eq!(paid(&race, 7), before + 1);

    let body = &mut race.core.sim.world.ships[0].physics.body;
    body.orientation = Quat::from_axis_angle(body.up(), core::f32::consts::PI) * body.orientation;
    assert!(race.core.sim.facing_back(0), "sanity: turned round");
    enter_the_speed_pad(&mut race);
    assert_eq!(paid(&race, 7), before + 1);
}

/// A race over a floor, past the countdown.
fn over_a_floor() -> Race {
    let mut handling = hulled_handling();
    handling.roll_turbotime = 0.5;
    let mut race = armed(Race::start(
        setup_with(
            handling,
            vec![upward_plane(0.0, oag_physics::Surface::Floor)],
        ),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    past_the_countdown(&mut race, 2);
    race
}

/// Puts the player's craft in the air `height` up, falling at `speed`. The fixture pulls
/// nothing down, so the speed is what lands it.
fn launch_from(race: &mut Race, height: f32, speed: f32) {
    let ship = &mut race.core.sim.world.ships[0].physics;
    ship.body.position.y += height;
    ship.body.linear_velocity = Vec3::new(0.0, -speed, 0.0);
    ship.grounded = 0.0;
    ship.grounded_prev = 0.0;
}

/// Ticks until the craft has been in the air and is down again, then a little longer,
/// returning the longest airborne clock seen, in seconds.
fn until_landed(race: &mut Race) -> f32 {
    let mut longest = 0.0_f32;
    for _ in 0..1200 {
        race.tick(&PlayerInputs::none());
        let physics = &race.core.sim.world.ships[0].physics;
        longest = longest.max(physics.time_airborne);
        if longest > 0.0 && physics.grounded > 0.0 {
            for _ in 0..10 {
                race.tick(&PlayerInputs::none());
            }
            return longest;
        }
    }
    panic!("never landed");
}

/// A completed roll landing pays `Barrel roll` once. Fails if the landing payout stops feeding
/// the tally, or one payout pays twice.
#[test]
fn a_landed_barrel_roll_pays_once() {
    let mut race = over_a_floor();
    launch_from(&mut race, 40.0, 40.0);
    let ship = &mut race.core.sim.world.ships[0].physics;
    ship.roll_armed = true;
    ship.roll_phase = 1.0;
    ship.roll_target = 1.0;
    until_landed(&mut race);
    assert!(
        race.core.sim.world.ships[0].physics.roll_payout_timer > 0.0,
        "sanity: the payout was armed"
    );
    assert_eq!(paid(&race, 4), 1);
}

/// Fails if the airborne clock stops feeding the tally, or a short hop starts paying.
#[test]
fn a_long_flight_pays_air_time_and_a_hop_does_not() {
    let mut race = over_a_floor();
    launch_from(&mut race, 8.0, 40.0);
    let hop = until_landed(&mut race);
    assert!(hop < 1.5, "sanity: a short hop, {hop}");
    assert_eq!(paid(&race, 58), 0);
    // A fresh race: a flight much over three seconds is rescued before it lands.
    let mut race = over_a_floor();
    launch_from(&mut race, 30.0, 20.0);
    let flight = until_landed(&mut race);
    assert!(flight > 1.5, "sanity: a long flight, {flight}");
    assert_eq!(paid(&race, 58), 1);
}

/// The player's best place is paid once per first reach of 1st to 3rd, and only after the
/// first crossing of the line.
#[test]
fn the_places_the_player_takes_pay_once_each() {
    let mut race = armed(race_with_a_grid());
    let me = 0;
    race.core.sim.world.ship_count = 2;
    past_the_countdown(&mut race, 2);
    let body = race.core.sim.world.ships[me].physics.body;
    race.core.sim.world.ships[1].physics.body.position = body.position - body.forward() * 30.0;
    race.core.sim.world.ships[me].standing.lap_start_tick = Some(0);
    race.core.sim.world.ships[1].standing.lap_start_tick = Some(0);
    race.tick(&PlayerInputs::none());
    assert_eq!(
        race.core.sim.places()[me],
        1,
        "sanity: the player leads the pair"
    );
    assert_eq!(paid(&race, 21), 1, "Taken 1st!");
    race.tick(&PlayerInputs::none());
    assert_eq!(paid(&race, 21), 1, "held, not paid again");
}

fn two_craft_race() -> Race {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::SingleRace;
    setup.weapons = Some(one_rocket_table());
    let mut race = armed(Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ships[1].handling = hulled_handling();
    race.core.sim.world.ships[1].handling.dimensions.shield = 100.0;
    race.core.sim.world.ships[1].physics.shield = 100.0;
    past_the_countdown(&mut race, 2);
    race
}

/// A rocket the player fires into a rival pays `Hit with Rocket`; the same rocket fired by the
/// rival into the player does not.
#[test]
fn a_rocket_the_player_lands_pays_hit_with_rocket_and_one_that_lands_on_the_player_does_not() {
    let mut race = two_craft_race();
    let body = race.core.sim.world.ships[0].physics.body;
    race.core.sim.world.ships[1].physics.body.position = body.position + body.forward() * 5.0;
    race.core.sim.world.ships[1].physics.body.linear_velocity = Vec3::ZERO;
    let before = race.core.sim.world.ships[1].physics.shield;
    race.core.sim.world.projectiles.spawn(
        Weapon::Rocket,
        body.position + body.forward() * 2.0,
        body.forward() * 600.0,
        0,
    );
    for _ in 0..4 {
        race.tick(&PlayerInputs::none());
    }
    assert!(
        race.core.sim.world.ships[1].physics.shield < before,
        "sanity: the rocket struck the rival"
    );
    assert_eq!(paid(&race, 12), 1);

    let body = race.core.sim.world.ships[0].physics.body;
    race.core.sim.world.projectiles.spawn(
        Weapon::Rocket,
        body.position - body.forward() * 3.0,
        body.forward() * 600.0,
        1,
    );
    for _ in 0..4 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(
        paid(&race, 12),
        1,
        "a hit on the player is not the player's hit"
    );
}

/// A missile the player's shield swallows pays `Shielded against Missile`.
#[test]
fn a_hit_the_players_shield_swallows_pays_shielded_against() {
    let mut race = two_craft_race();
    race.core.sim.world.ships[0].physics.shield_pickup_timer = 5.0;
    let body = race.core.sim.world.ships[0].physics.body;
    race.core.sim.world.projectiles.spawn(
        Weapon::Rocket,
        body.position - body.forward() * 3.0,
        body.forward() * 600.0,
        1,
    );
    for _ in 0..4 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(paid(&race, 32), 1, "Shielded against Rocket");
}

/// The Quake wave the player fires pays `Hit with Quake` on a rival it lifts.
#[test]
fn a_quake_the_player_fires_pays_hit_with_quake() {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::SingleRace;
    setup.weapons = Some(one_quake_table());
    let mut race = armed(Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    ));
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ships[1].handling = hulled_handling();
    race.core.sim.world.ships[0].pickup.weapon = Some(Weapon::Quake);
    let mut buttons = Buttons::new();
    for tick in 0..oag_race::COUNTDOWN_TICKS + 30 {
        let press = tick == oag_race::COUNTDOWN_TICKS + 1;
        race.tick(&PlayerInputs::single(buttons.tick(if press {
            SQUARE
        } else {
            0
        })));
    }
    assert_eq!(paid(&race, 17), 1);
}
