//! Eliminator's per-lap refill: a fifth of the maximum, clamped, with the
//! absorb feedback - `Ship_RefillLapShield` (`0x0883de30`), see
//! `docs/ghidra/functions/psp-pulse-usa/shield.md`.

use super::*;
use crate::eliminator::LAP_REFILL_FRACTION;
use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;

fn eliminator() -> Race {
    race_with_weapon_table(Mode::Eliminator, enveloping_pad(), 1.0, one_mine_table())
}

#[test]
fn a_completed_lap_gives_back_a_fifth_of_the_maximum_and_plays_absorb() {
    let mut race = eliminator();
    let maximum = race.core.sim.world.ships[0].handling.dimensions.shield;
    race.core.sim.world.ships[0].physics.shield = maximum * 0.3;
    race.core.sim.drain_cues();

    race.eliminator_lap_health_refill(0);

    assert_eq!(
        race.core.sim.world.ships[0].physics.shield,
        maximum * 0.3 + maximum * LAP_REFILL_FRACTION
    );
    assert!(
        race.core
            .sim
            .pending_cues()
            .iter()
            .any(|cue| cue.cue == Cue::Absorb),
        "the refill must play the absorb feedback"
    );
}

#[test]
fn the_refill_is_clamped_at_the_maximum() {
    let mut race = eliminator();
    let maximum = race.core.sim.world.ships[0].handling.dimensions.shield;
    race.core.sim.world.ships[0].physics.shield = maximum * 0.9;
    race.eliminator_lap_health_refill(0);
    assert_eq!(race.core.sim.world.ships[0].physics.shield, maximum);
}

#[test]
fn a_craft_that_is_not_racing_and_a_mode_that_is_not_eliminator_get_nothing() {
    let mut race = eliminator();
    let maximum = race.core.sim.world.ships[0].handling.dimensions.shield;
    race.core.sim.world.ships[0].physics.shield = maximum * 0.3;
    race.core.sim.world.ships[0].physics.craft_state = oag_physics::damage::CraftState::Destroyed;
    race.eliminator_lap_health_refill(0);
    assert_eq!(race.core.sim.world.ships[0].physics.shield, maximum * 0.3);

    let mut race =
        race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, one_mine_table());
    race.core.sim.world.ships[0].physics.shield = maximum * 0.3;
    race.eliminator_lap_health_refill(0);
    assert_eq!(race.core.sim.world.ships[0].physics.shield, maximum * 0.3);
}

/// A wrecked opponent in a single race stays down: state 5's dwell, then
/// state 6, a bare timer nothing revives (measured live on PPSSPP, 2026-10-02,
/// 13 s past the timer's expiry - the module doc of `race::eliminator`). The
/// opponent keeps its wreck, its empty pool and its place off the circuit for
/// as long as the race runs, and the player's race goes on.
#[test]
fn a_destroyed_opponent_in_a_single_race_never_comes_back() {
    use crate::eliminator::DESTROYED_DWELL;
    use oag_physics::CraftState;

    let mut race = race_with_a_grid();
    assert!(
        race.core.sim.world.ships[1].active,
        "the grid fixture fields opponents"
    );
    // Straight to the out-of-the-race state, the explosion already run.
    race.core.sim.world.ships[1].physics.craft_state = CraftState::Eliminated;
    race.core.sim.world.ships[1].physics.shield = 0.0;

    // Past state 5's 1.5 s, state 6's 0.8 s, the Eliminator's longest return
    // (2.5 s) and then the 13 s the live capture watched.
    let ticks = ((DESTROYED_DWELL + 0.8 + 2.5 + 13.0) / race.core.sim.dt()).round() as usize;
    for tick in 0..ticks {
        race.tick(&PlayerInputs::none());
        assert_eq!(
            race.core.sim.world.ships[1].physics.craft_state,
            CraftState::Eliminated,
            "the opponent came back at tick {tick}"
        );
    }
    assert_eq!(race.core.sim.world.ships[1].physics.shield, 0.0);
    assert_eq!(race.core.sim.world.ships[1].standing.deaths, 0);
    assert!(
        !race.core.sim.finished(),
        "an opponent's death must not end the player's race"
    );
}

/// And the player's own destruction is still the race's end, not a respawn.
#[test]
fn the_players_destruction_in_a_single_race_still_ends_it() {
    use oag_physics::CraftState;

    let mut race = race_with_a_grid();
    race.core.sim.world.ships[0].physics.craft_state = CraftState::Eliminated;
    for _ in 0..300 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(
        race.core.sim.world.ships[0].physics.craft_state,
        CraftState::Eliminated
    );
    assert!(race.core.sim.finished());
}

/// Two craft in play, `victim` recorded as last struck by `killer`, its last
/// weapon hit `age` ticks ago.
fn struck(age: u64) -> Race {
    let mut race = eliminator();
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.tick = 5000;
    race.core.sim.last_damager[1] = Some(0);
    race.core.sim.last_weapon_hit[1] = 5000 + 1 - age;
    race
}

/// `Ship_Damage` credits the kill on a weapon's fatal blow.
#[test]
fn a_kill_is_credited_when_a_weapon_hit_finished_the_craft() {
    let mut race = struck(29);
    race.core.sim.credit_kill(1);
    assert_eq!(race.core.sim.world.ships[0].standing.kills, 1);
}

/// A wall that finishes a craft off, long after the last weapon hit, credits
/// nobody - and, unlike the rule this replaced, the earlier hit is still what
/// decides it rather than a scrape having wiped the attacker.
#[test]
fn a_death_long_after_the_last_weapon_hit_credits_nobody() {
    let mut race = struck(1800);
    race.core.sim.credit_kill(1);
    assert_eq!(race.core.sim.world.ships[0].standing.kills, 0);
}

/// Nobody is credited with their own death.
#[test]
fn a_craft_is_never_credited_with_its_own_death() {
    let mut race = struck(10);
    race.core.sim.last_damager[1] = Some(1);
    race.core.sim.credit_kill(1);
    assert_eq!(race.core.sim.world.ships[1].standing.kills, 0);
}

/// Two craft in play, the victim's shield at `shield`, a beam or wave hit from
/// slot 0 recorded this tick.
fn pending_hit(shield: f32) -> Race {
    let mut race = eliminator();
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.tick = 5000;
    race.core.sim.world.ships[1].physics.shield = shield;
    race.core.sim.record_pending_hit(1, 0);
    race
}

/// A LeachBeam or Quake blow that empties the shield is a weapon kill: the
/// shooter goes into the victim's `+0x13c` and `Ship_Damage` credits it.
#[test]
fn a_beam_or_quake_blow_that_empties_the_shield_is_credited() {
    let mut race = pending_hit(0.0);
    race.core.sim.credit_kill(1);
    assert_eq!(race.core.sim.world.ships[0].standing.kills, 1);
}

/// A drain that leaves the shield standing is not the fatal blow: a wall that
/// finishes the craft a moment later credits nobody, as in the original.
#[test]
fn a_beam_hit_that_left_the_shield_standing_does_not_credit_a_wall_death() {
    let mut race = pending_hit(40.0);
    race.core.sim.credit_kill(1);
    assert_eq!(race.core.sim.world.ships[0].standing.kills, 0);
}

/// The original writes the attacker in every mode but reads it only in mode 8,
/// so no other mode's state may move.
#[test]
fn a_pending_hit_writes_nothing_outside_eliminator() {
    let mut race = race_with_a_grid();
    race.core.sim.world.ships[1].physics.shield = 0.0;
    let before = race.core.sim.state_hash();
    race.core.sim.record_pending_hit(1, 0);
    assert_eq!(race.core.sim.state_hash(), before);
}

/// The Eliminator's own table shape: a Mine on the pads, and a Shield authored
/// with a `time` but zero odds everywhere, as `WeaponStats_Elimination.xml`
/// ships it. Invented numbers, distinct from the absorb value.
pub(super) fn mine_and_unpicked_shield_table() -> oag_tables::weapons::WeaponStats {
    oag_tables::weapons::parse(
        r#"<WeaponStats>
             <Weapon type="Global"><Stats slowdown_limit="0"/></Weapon>
             <Weapon type="Shield"><Stats absorb="10" time="1.25"/></Weapon>
             <Weapon type="Mine"><Stats absorb="17" blastforce="18" blastradius="19"
               damage="20" slowdown_time="0.5" timetodie="3"
               trigger_radius="2"/></Weapon>
             <Pickupodds class="Venom">
               <Weapon type="Mine"><Stats ai="1" back="1" front="1" human="1"/></Weapon>
               <Weapon type="Shield"><Stats ai="0" back="0" front="0" human="0"/></Weapon>
             </Pickupodds>
           </WeaponStats>"#,
    )
    .expect("the fixture table must parse")
}

/// An absorb press in the Eliminator spends the held weapon on the Shield
/// pickup for the Shield's own `time`, and pays no energy:
/// `Ship_AbsorbHeldPickup`'s mode-8 path, see [`Race::eliminator_absorb`].
/// It used to be refused, and the weapon kept.
#[test]
fn an_eliminator_absorb_spends_the_weapon_on_the_shield_and_pays_no_energy() {
    let mut race = race_with_weapon_table(
        Mode::Eliminator,
        enveloping_pad(),
        1.0,
        mine_and_unpicked_shield_table(),
    );
    let mut buttons = Buttons::new();
    race.tick(&PlayerInputs::single(buttons.tick(0)));
    assert_eq!(
        race.core.ship_pickup(),
        Some(oag_tables::weapons::Weapon::Mine)
    );
    race.core.sim.world.ships[0].physics.shield = 10.0;

    race.tick(&PlayerInputs::single(buttons.tick(CIRCLE)));

    assert_ne!(
        race.core.ship_pickup(),
        Some(oag_tables::weapons::Weapon::Mine),
        "the absorb must spend the held weapon"
    );
    assert!(
        race.core.ship().physics.shield <= 10.0,
        "an Eliminator absorb pays nothing into the pool: {}",
        race.core.ship().physics.shield
    );
    let timer = race.core.ship().physics.shield_pickup_timer;
    assert!(
        timer > 1.25 - 2.0 * race.core.sim.dt() && timer <= 1.25,
        "the Shield must run for its own authored time, timer {timer}"
    );
}

/// Every other mode still pays the absorb and raises no Shield.
#[test]
fn a_single_race_absorb_still_pays_energy_and_raises_no_shield() {
    let mut race = race_with_weapon_table(
        Mode::SingleRace,
        enveloping_pad(),
        1.0,
        mine_and_unpicked_shield_table(),
    );
    let mut buttons = Buttons::new();
    race.tick(&PlayerInputs::single(buttons.tick(0)));
    race.core.sim.world.ships[0].physics.shield = 10.0;
    race.tick(&PlayerInputs::single(buttons.tick(CIRCLE)));
    assert!((race.core.ship().physics.shield - 27.0).abs() < 1e-4);
    assert_eq!(race.core.ship().physics.shield_pickup_timer, 0.0);
}

/// A Mine laid by one craft and tripped by another that its blast then finishes
/// is a kill for the layer: the direct hit (`Impact::struck`) records the owner
/// as the victim's last damager, the fatal-blow window finds it, and
/// `credit_kill` pays the Eliminator tally. A layer that is itself in the
/// radius is never its own victim.
#[test]
fn a_tripped_mine_that_finishes_the_craft_credits_the_layer() {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::Eliminator;
    setup.weapons = Some(one_mine_table());
    setup.start_position = Some(oag_vex::track::StartPosition {
        position: [0.0, 0.0, 0.0],
        left: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
        forward: [1.0, 0.0, 0.0],
    });
    let mut race = Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.core.sim.world.ships[0].pickup.weapon = Some(oag_tables::weapons::Weapon::Mine);
    race.core.sim.world.ships[0].pickup.begin_drop(1);
    race.tick(&PlayerInputs::none());
    let mine = race
        .core
        .sim
        .world
        .projectiles
        .slots
        .iter()
        .find(|p| p.kind == Some(oag_tables::weapons::Weapon::Mine))
        .expect("the drop laid a mine")
        .position;
    race.core.sim.world.ships[1].physics.body.position = mine;
    race.core.sim.world.ships[1].physics.shield = 1.0;
    let mut left_racing = false;
    for _ in 0..240 {
        race.tick(&PlayerInputs::none());
        left_racing |=
            race.core.sim.world.ships[1].physics.craft_state != oag_physics::CraftState::Racing;
    }
    assert!(
        left_racing,
        "the blast must finish a craft on one shield point"
    );
    assert_eq!(race.core.sim.world.ships[0].standing.kills, 1);
    assert_eq!(race.core.sim.world.ships[1].standing.kills, 0);
}

/// The wrong-way kill (`craft+0x1c0 & 0x2000`): an Eliminator craft turned to face back down
/// the track is flagged, the same craft facing forward is not, and outside the Eliminator or on
/// a title without the law nothing is ever flagged. Fails if the mode gate, the title gate or
/// the direction test is dropped.
#[test]
fn only_an_eliminator_craft_facing_back_down_the_track_loses_its_engine() {
    use oag_core::math::Quat;
    let turn_round = |race: &mut Race| {
        let body = &mut race.core.sim.world.ships[0].physics.body;
        body.orientation = Quat::from_rotation_y(std::f32::consts::PI) * body.orientation;
    };

    let mut race = eliminator();
    race.core.sim.set_wrong_way_kill();
    assert!(
        !race.core.sim.world.ships[0].physics.wrong_way_kill,
        "facing forward"
    );
    turn_round(&mut race);
    race.core.sim.set_wrong_way_kill();
    assert!(
        race.core.sim.world.ships[0].physics.wrong_way_kill,
        "facing back down the track"
    );

    race.core.sim.eliminator_wrong_way_kill = false;
    race.core.sim.set_wrong_way_kill();
    assert!(
        !race.core.sim.world.ships[0].physics.wrong_way_kill,
        "a title without the law"
    );

    let mut race =
        race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, one_mine_table());
    turn_round(&mut race);
    race.core.sim.set_wrong_way_kill();
    assert!(
        !race.core.sim.world.ships[0].physics.wrong_way_kill,
        "not an Eliminator race"
    );
}

/// HD's awards (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-score.md`).
const SCORE_LAW: oag_race::ScoreLaw = oag_race::ScoreLaw {
    damage: 0.1,
    kill: 20.0,
    lap: 5.0,
    death: 5.0,
    opponent_scale: 1.15,
};

/// A person flies the mine's layer, so nothing is scaled.
#[test]
fn a_tripped_mine_pays_its_layer_through_the_tick() {
    let mut setup = setup(hulled_handling());
    setup.mode = Mode::Eliminator;
    setup.weapons = Some(one_mine_table());
    setup.score_law = Some(SCORE_LAW);
    setup.start_position = Some(oag_vex::track::StartPosition {
        position: [0.0, 0.0, 0.0],
        left: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
        forward: [1.0, 0.0, 0.0],
    });
    let mut race = Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    race.core.sim.eliminator_kill_target = 1000;
    race.core.sim.world.ships[0].pickup.weapon = Some(oag_tables::weapons::Weapon::Mine);
    race.core.sim.world.ships[0].pickup.begin_drop(1);
    race.tick(&PlayerInputs::none());
    let mine = race
        .core
        .sim
        .world
        .projectiles
        .slots
        .iter()
        .find(|p| p.kind == Some(oag_tables::weapons::Weapon::Mine))
        .expect("the drop laid a mine")
        .position;
    race.core.sim.world.ships[1].physics.body.position = mine;
    race.core.sim.world.ships[1].physics.shield = 1.0;
    for _ in 0..240 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(race.core.sim.world.ships[0].standing.kills, 1);
    // The table's Mine deals 20 and the blow pays in full, not capped by the one shield point
    // left: 20 for the kill and 2 for the blow.
    near(score_of(&race, 0), 22.0);
}

fn scored(target: u32) -> Race {
    let mut race = eliminator();
    race.core.sim.score_law = Some(SCORE_LAW);
    race.core.sim.eliminator_kill_target = target;
    race.core.sim.world.ships[1].active = true;
    race
}

fn score_of(race: &Race, slot: usize) -> f32 {
    race.core.sim.world.ships[slot].standing.score
}

fn near(value: f32, expected: f32) {
    assert!(
        (value - expected).abs() < 1e-4,
        "{value} against {expected}"
    );
}

#[test]
fn a_hit_pays_the_attacker_and_the_scale_is_an_opponents_alone() {
    let mut race = scored(200);
    race.core.sim.credit_hit_points(1, 0, 30.0);
    near(score_of(&race, 0), 3.0);
    race.core.sim.credit_hit_points(0, 1, 80.0);
    near(score_of(&race, 1), 9.2);
}

#[test]
fn a_craft_earns_nothing_for_hitting_itself() {
    let mut race = scored(200);
    race.core.sim.credit_hit_points(1, 1, 80.0);
    near(score_of(&race, 1), 0.0);
}

#[test]
fn a_kill_pays_twenty_on_top_of_its_count() {
    let mut race = scored(200);
    race.core.sim.last_damager[1] = Some(0);
    race.core.sim.last_weapon_hit[1] = race.core.sim.world.tick + 1;
    race.core.sim.credit_kill(1);
    assert_eq!(race.core.sim.world.ships[0].standing.kills, 1);
    near(score_of(&race, 0), 20.0);
}

#[test]
fn a_lap_pays_every_craft_and_nothing_outside_the_eliminator() {
    let mut race = scored(200);
    race.core.sim.credit_lap_points(0);
    race.core.sim.credit_lap_points(1);
    near(score_of(&race, 0), 5.0);
    near(score_of(&race, 1), 5.75);

    let mut race =
        race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, one_mine_table());
    race.core.sim.score_law = Some(SCORE_LAW);
    race.core.sim.credit_lap_points(0);
    near(score_of(&race, 0), 0.0);
}

#[test]
fn a_destroyed_craft_loses_five_once_and_stops_at_zero() {
    let mut race = scored(200);
    race.core.sim.world.ships[0].standing.score = 7.0;
    race.core.sim.world.ships[0].physics.craft_state = oag_physics::CraftState::Eliminated;
    race.tick_destroyed_craft();
    race.tick_destroyed_craft();
    near(score_of(&race, 0), 2.0);
}

#[test]
fn the_race_ends_on_the_score_target_and_not_on_kills() {
    let mut race = scored(200);
    race.core.sim.world.ships[0].standing.kills = 200;
    race.core.sim.world.ships[0].standing.score = 199.99;
    race.tick_destroyed_craft();
    assert!(
        !race.core.sim.world.race[0].finished,
        "199.99 truncates to 199"
    );
    race.core.sim.world.ships[0].standing.score = 200.0;
    race.tick_destroyed_craft();
    assert!(race.core.sim.world.race[0].finished);
}

#[test]
fn a_kill_race_scores_nothing_and_still_ends_on_kills() {
    let mut race = eliminator();
    race.core.sim.eliminator_kill_target = 1;
    race.core.sim.credit_hit_points(1, 0, 80.0);
    race.core.sim.credit_lap_points(0);
    near(score_of(&race, 0), 0.0);
    race.core.sim.world.ships[0].standing.kills = 1;
    race.tick_destroyed_craft();
    assert!(race.core.sim.world.race[0].finished);
}

mod flip {
    use super::*;
    use oag_gameplay::input::{Button, Input, InputSnapshot};
    use oag_physics::flip::FlipLaw;

    /// Past the countdown, on the flip law `seconds` long.
    fn racing(law: Option<FlipLaw>) -> Race {
        let mut race = eliminator();
        race.core.sim.flip_law = law;
        while RaceState::thrust_gated(race.core.sim.world.tick) {
            race.tick(&PlayerInputs::default());
        }
        race
    }

    fn press(button: Button) -> PlayerInputs {
        let mut buttons = Input::EMPTY;
        buttons.begin_frame(button.bit());
        PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::EMPTY
        })
    }

    fn held(button: Button) -> PlayerInputs {
        let mut buttons = Input::EMPTY;
        buttons.begin_frame(button.bit());
        buttons.begin_frame(button.bit());
        PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::EMPTY
        })
    }

    const LAW: Option<FlipLaw> = Some(FlipLaw { seconds: 0.2 });

    #[test]
    fn the_press_turns_the_craft_half_about_in_twelve_ticks_through_the_tick() {
        let mut race = racing(LAW);
        race.core.sim.world.ships[0].physics.body.linear_velocity = Vec3::ZERO;
        let before = race.core.sim.world.ships[0].physics.body.forward();
        race.tick(&press(Button::Flip));
        assert!(race.core.sim.world.ships[0].physics.flip.active);
        for _ in 0..11 {
            race.tick(&held(Button::Flip));
        }
        let physics = &race.core.sim.world.ships[0].physics;
        assert!(!physics.flip.active, "twelve ticks at 60 Hz is 0.2 s");
        assert!(
            physics.body.forward().dot(before) < -0.95,
            "{}",
            physics.body.forward()
        );
    }

    #[test]
    fn a_crafts_own_flip_time_replaces_the_laws() {
        let mut race = racing(LAW);
        race.core.sim.world.ships[0].handling.eliminator_flip_time = Some(0.4);
        race.tick(&press(Button::Flip));
        for _ in 0..22 {
            race.tick(&held(Button::Flip));
        }
        assert!(
            race.core.sim.world.ships[0].physics.flip.active,
            "twenty-four ticks at 60 Hz is 0.4 s"
        );
        // The summed per-tick angle can land a hair under `pi`, so one tick of slack.
        race.tick(&held(Button::Flip));
        race.tick(&held(Button::Flip));
        assert!(!race.core.sim.world.ships[0].physics.flip.active);
    }

    #[test]
    fn holding_the_button_flips_once_and_a_new_press_flips_back() {
        let mut race = racing(LAW);
        race.core.sim.world.ships[0].physics.body.linear_velocity = Vec3::ZERO;
        let before = race.core.sim.world.ships[0].physics.body.forward();
        race.tick(&press(Button::Flip));
        for _ in 0..30 {
            race.tick(&held(Button::Flip));
        }
        let turned = race.core.sim.world.ships[0].physics.body.forward();
        assert!(turned.dot(before) < -0.9, "{turned} against {before}");
        race.tick(&PlayerInputs::default());
        race.tick(&press(Button::Flip));
        for _ in 0..30 {
            race.tick(&PlayerInputs::default());
        }
        let forward = race.core.sim.world.ships[0].physics.body.forward();
        assert!(forward.dot(before) > 0.9, "{forward} against {before}");
    }

    #[test]
    fn no_law_no_flip() {
        let mut race = racing(None);
        race.tick(&press(Button::Flip));
        assert!(!race.core.sim.world.ships[0].physics.flip.active);
    }

    #[test]
    fn the_grid_and_a_destroyed_craft_refuse_it() {
        let mut race = eliminator();
        race.core.sim.flip_law = LAW;
        race.tick(&press(Button::Flip));
        assert!(
            !race.core.sim.world.ships[0].physics.flip.active,
            "on the grid"
        );

        let mut race = racing(LAW);
        race.core.sim.world.ships[0].physics.craft_state =
            oag_physics::damage::CraftState::Destroyed;
        race.tick(&press(Button::Flip));
        assert!(
            !race.core.sim.world.ships[0].physics.flip.active,
            "destroyed"
        );
    }

    #[test]
    fn l1_is_the_flip_and_l2_stays_the_left_airbrake_where_the_flip_is_armed() {
        let snapshot = |airbrake_left: f32| {
            let mut buttons = Input::EMPTY;
            buttons.begin_frame(Button::L.bit() | Button::Flip.bit());
            PlayerInputs::single(InputSnapshot {
                buttons,
                airbrake_left,
                ..InputSnapshot::EMPTY
            })
        };
        let mut armed = racing(LAW);
        assert!(armed.core.sim.l1_is_flip());
        let controls = armed.core.sim.player_controls(0, snapshot(0.6).get(0));
        assert_eq!(controls.airbrake_left, 0.6);
        let mut plain = racing(None);
        assert!(!plain.core.sim.l1_is_flip());
        let controls = plain.core.sim.player_controls(0, snapshot(0.6).get(0));
        assert_eq!(controls.airbrake_left, 0.6);
    }
}

/// The medal's place is the original's end-of-race sort, not the HUD's: a player who tied an
/// opponent on points with more kills is 2nd; with equal kills too the person is 1st.
#[test]
fn the_player_place_ties_on_points_break_on_fewer_kills_then_the_person() {
    let mut race = scored(200);
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[0].standing.score = 177.9;
    race.core.sim.world.ships[1].standing.score = 177.2;
    race.core.sim.world.ships[0].standing.kills = 4;
    race.core.sim.world.ships[1].standing.kills = 1;
    assert_eq!(race.core.eliminator_place(), 2);
    race.core.sim.world.ships[1].standing.kills = 4;
    assert_eq!(race.core.eliminator_place(), 1);
    race.core.sim.world.ships[1].standing.score = 178.0;
    assert_eq!(race.core.eliminator_place(), 2);
}

/// A kill race (no score law: Omega's) ranks on kills.
#[test]
fn the_player_place_on_a_kill_race_ranks_on_kills() {
    let mut race = eliminator();
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ship_count = 2;
    assert!(race.core.sim.score_law.is_none());
    race.core.sim.world.ships[0].standing.kills = 2;
    race.core.sim.world.ships[1].standing.kills = 3;
    assert_eq!(race.core.eliminator_place(), 2);
    race.core.sim.world.ships[0].standing.kills = 3;
    assert_eq!(race.core.eliminator_place(), 1);
}

/// An opponent reaching the target ends the player's race too (the finished flag is set on
/// every person, as the original sets it on every craft), so a player beaten to it still has a
/// place to read: second, not an unfinished race that records nothing.
#[test]
fn a_player_beaten_to_the_score_target_finishes_second() {
    let mut race = scored(200);
    race.core.sim.world.ship_count = 2;
    race.core.sim.world.ships[0].standing.score = 120.0;
    race.core.sim.world.ships[1].standing.score = 201.0;
    assert!(!race.core.sim.finished());
    race.tick(&PlayerInputs::none());
    assert!(
        race.core.sim.finished(),
        "the leader's target ends the player's race"
    );
    assert_eq!(race.core.eliminator_place(), 2);
}

/// The same on a kill race, Omega's path.
#[test]
fn a_player_beaten_to_the_kill_target_finishes_second() {
    let mut race = eliminator();
    race.core.sim.world.ships[1].active = true;
    race.core.sim.world.ship_count = 2;
    race.core.sim.eliminator_kill_target = 5;
    race.core.sim.world.ships[0].standing.kills = 2;
    race.core.sim.world.ships[1].standing.kills = 5;
    race.tick(&PlayerInputs::none());
    assert!(race.core.sim.finished());
    assert_eq!(race.core.eliminator_place(), 2);
}

/// A score Eliminator opponent holding a Mine for its title's stale time and a tick spends it on
/// the Shield, not before, and a title with no stale time keeps it (`crate::score_pace`).
#[test]
fn a_score_eliminator_opponent_spends_a_stale_mine_on_the_shield() {
    let held_after = |stale_seconds: Option<u32>, held_ticks: u32| {
        let mut race = scored(200);
        race.core.sim.score_pace = Some(crate::score_pace::ScorePace::at(
            oag_title::eliminator::ScorePaceTerms {
                trigger_share: 0.2,
                stale_seconds,
                binds_original_law: false,
            },
            oag_ai::Difficulty::Novice,
        ));
        let slot = 1;
        race.core.sim.world.ships[slot].physics.craft_state = oag_physics::CraftState::Racing;
        race.core.sim.world.ships[slot].pickup.weapon = Some(oag_tables::weapons::Weapon::Mine);
        // The decision's own clock adds this tick's.
        race.core.sim.world.ships[slot].weapon_ai.held_ticks = held_ticks - 1;
        race.spend_opponent_pickup(
            slot,
            &oag_physics::ShipControls::default(),
            &oag_ai::Field::EMPTY,
        );
        race.core.sim.world.ships[slot].pickup.weapon
    };
    assert_eq!(held_after(Some(10), 600), None, "held ten seconds: spent");
    assert_eq!(
        held_after(Some(10), 599),
        Some(oag_tables::weapons::Weapon::Mine),
        "a tick short: kept"
    );
    assert_eq!(
        held_after(None, 6000),
        Some(oag_tables::weapons::Weapon::Mine),
        "no stale time: kept"
    );
}

/// Ticks of a 3 s clock from the standing start: the countdown, then 180 ticks from GO.
const THREE_SECOND_END: u64 = oag_race::COUNTDOWN_TICKS + 180;

fn timed() -> Race {
    let mut race = scored(100);
    race.core.sim.eliminator_time_limit = Some(3);
    race
}

#[test]
fn a_timed_eliminator_ends_on_the_tick_its_clock_runs_out_whatever_the_score() {
    let mut race = timed();
    race.core.sim.world.ships[0].standing.score = 150.0;
    for tick in 1..=THREE_SECOND_END + 5 {
        race.tick(&PlayerInputs::none());
        assert_eq!(
            race.core.sim.finished(),
            tick >= THREE_SECOND_END,
            "tick {tick}"
        );
    }
    assert_eq!(race.core.sim.eliminator_time_left(), Some(0));
}

#[test]
fn an_eliminator_without_a_clock_still_ends_on_its_score() {
    let mut race = scored(100);
    assert_eq!(race.core.sim.eliminator_time_left(), None);
    race.core.sim.world.ships[0].standing.score = 150.0;
    race.tick(&PlayerInputs::none());
    assert!(race.core.sim.finished());
}

#[test]
fn nothing_the_grade_reads_moves_after_the_clock_ran_out() {
    let mut race = timed();
    for _ in 0..THREE_SECOND_END - 1 {
        race.tick(&PlayerInputs::none());
    }
    race.core.sim.credit_hit_points(1, 0, 100.0);
    assert!(score_of(&race, 0) > 0.0, "scoring is open until the end");
    race.tick(&PlayerInputs::none());
    assert!(race.core.sim.finished());
    let held = (
        score_of(&race, 0),
        race.core.sim.world.ships[0].standing.kills,
    );
    race.core.sim.credit_hit_points(1, 0, 100.0);
    race.core.sim.credit_lap_points(0);
    race.core.sim.last_damager[1] = Some(0);
    race.core.sim.last_weapon_hit[1] = race.core.sim.world.tick + 1;
    race.core.sim.credit_kill(1);
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    assert_eq!(
        (
            score_of(&race, 0),
            race.core.sim.world.ships[0].standing.kills
        ),
        held
    );
}

#[test]
fn a_clock_moves_the_rules_hash_and_no_clock_leaves_it_alone() {
    let plain = scored(100).core.sim.rules_hash();
    assert_eq!(scored(100).core.sim.rules_hash(), plain);
    assert_ne!(timed().core.sim.rules_hash(), plain);
}

/// Opponents on the original's law take no score term: a Mine held past every stale time stays,
/// and no pickup is kept back for the Hard rung's hold. A rule set no original plays binds them
/// all the same (`crate::score_pace`, `docs/gameplay/race-modes.md`, "The original driver takes
/// no pace term").
#[test]
fn the_original_law_takes_no_score_term_except_where_the_rules_bind_it() {
    let run = |binds_original_law: bool, law: crate::FireLaw| {
        let mut race = scored(200);
        race.core.sim.weapon_ai = Some(std::sync::Arc::new(
            oag_tables::weapons::ai::WeaponAiStats::default(),
        ));
        race.core.sim.set_fire_law(law);
        race.core.sim.score_pace = Some(crate::score_pace::ScorePace::at(
            oag_title::eliminator::ScorePaceTerms {
                trigger_share: 1.0,
                stale_seconds: Some(10),
                binds_original_law,
            },
            oag_ai::Difficulty::Elite,
        ));
        let slot = 1;
        race.core.sim.world.ships[slot].physics.craft_state = oag_physics::CraftState::Racing;
        race.core.sim.world.ships[slot].pickup.weapon = Some(oag_tables::weapons::Weapon::Mine);
        race.core.sim.world.ships[slot].weapon_ai.held_ticks = 6000;
        let paced = race.core.sim.spending_pace().is_some();
        let spends_all = race.core.sim.original_law_spends_all();
        race.spend_opponent_pickup(
            slot,
            &oag_physics::ShipControls::default(),
            &oag_ai::Field::EMPTY,
        );
        (
            paced,
            spends_all,
            race.core.sim.world.ships[slot].pickup.weapon.is_some(),
        )
    };
    assert_eq!(
        run(false, crate::FireLaw::Original),
        (false, true, true),
        "the original's law decides alone"
    );
    assert_eq!(
        run(false, crate::FireLaw::Ours),
        (true, false, false),
        "our driver keeps the terms"
    );
    assert_eq!(
        run(true, crate::FireLaw::Original),
        (true, false, false),
        "a rule set with no original binds both drivers"
    );
}
