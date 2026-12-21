use super::*;

/// The numbers HD's `DuelStats.xml` authors, as the ground truth in `oag-tables` pins them; a
/// fixture here so the laws are tested without a disc.
fn stats() -> GamePlay {
    GamePlay {
        max_bar: 3500,
        score_speed_pad: 325,
        score_barrel_roll: 450,
        score_perfect_lap: 700,
        score_perfect_zone: 550,
        zone_trigger: 0.1,
        light_barrier_trigger: 0.1,
        max_zone_increase: 8.0,
        seconds_per_zone: 20.0,
        seconds_per_zone_count_down: 8.0,
        increase_attack_bar_scale: 1.0,
        decrease_damage_scale: 1.0,
        energy_damage_wall: 0.15,
        energy_damage_ship: 0.1,
        energy_damage_barrier: 40.0,
        barrier_bar_decrease: 1020.0,
        shield_time: 5.0,
        barriers_per_ship: [2, 8, 5, 4, 3, 2, 2, 2],
        death_penalty: [5.0; 8],
        light_barrier_penalty: [0.0; 8],
        respawn_initial_shield: [1.0; 8],
        ..GamePlay::default()
    }
}

const DT: f32 = 1.0 / 60.0;

fn bar_at(state: &mut ZoneBattle, slot: usize, frac: f32) {
    state.racers[slot].bar = (frac * 3500.0).round() as u32;
}

#[test]
fn passive_gain_is_a_tenth_every_two_seconds_so_twenty_seconds_a_zone() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    // At 60 Hz the 2 s timer first passes 2.0 on its 121st tick (120 sixtieths sum to just
    // under 2.0 in `f32`), so a step is 2.0167 s and adds 0.1008: ten steps, 1,210 ticks.
    let mut ticks = 0;
    while zb.racers[0].zone < 1.0 {
        zb.passive(0, 100.0, DT, 1.0, &s);
        ticks += 1;
    }
    assert_eq!(
        ticks, 1210,
        "20.2 s of thrust is one zone (captured 20.3 and 19.8)"
    );
    // Ten steps of a tenth each, not a continuous ramp.
    let mut zb = ZoneBattle::new(8, 30, &s);
    for _ in 0..119 {
        zb.passive(0, 100.0, DT, 1.0, &s);
    }
    assert_eq!(zb.racers[0].zone, 0.0, "nothing before the first 2 s step");
}

#[test]
fn no_passive_gain_at_or_below_the_thrust_gate() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    for _ in 0..1200 {
        zb.passive(0, THRUST_GATE, DT, 1.0, &s);
    }
    assert_eq!(zb.racers[0].zone, 0.0);
}

#[test]
fn boost_adds_the_fill_squared_times_max_increase_matching_the_hud_labels() {
    let s = stats();
    // The ABSORB labels 18.6, 52.9, 89.4 and the BOOST labels +0.3, +2.2, +6.4 the capture read.
    for (frac, label) in [(0.186_f32, 0.3_f32), (0.529, 2.2), (0.894, 6.4), (1.0, 8.0)] {
        let mut zb = ZoneBattle::new(8, 30, &s);
        bar_at(&mut zb, 0, frac);
        let shown = (zb.boost_label(0, &s) * 10.0).round() / 10.0;
        assert_eq!(shown, label, "fill {frac}");
        let boost = zb.boost(0, true, 0, &s).expect("above the trigger");
        assert_eq!(boost.increase, zb.racers[0].zone);
        assert_eq!(zb.racers[0].bar, 0, "a boost empties the bar");
        assert!(boost.drops_barrier);
    }
}

#[test]
fn a_fill_under_the_trigger_neither_boosts_nor_absorbs() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    bar_at(&mut zb, 0, 0.09);
    assert_eq!(zb.boost_label(0, &s), 0.0);
    assert!(zb.boost(0, true, 0, &s).is_none());
    assert!(zb.absorb(0, &s).is_none());
    assert_eq!(zb.racers[0].bar, 315);
}

#[test]
fn absorb_spends_the_bar_and_returns_the_fill() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    bar_at(&mut zb, 0, 0.894);
    let frac = zb.absorb(0, &s).expect("above the trigger");
    assert!((frac - 0.894).abs() < 1e-3);
    assert_eq!(zb.racers[0].bar, 0);
    assert_eq!(zb.racers[0].zone, 0.0, "absorb adds no zone");
}

#[test]
fn death_takes_five_zones_floored_at_zero_and_empties_the_bar() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    zb.racers[0].zone = 7.6;
    bar_at(&mut zb, 0, 0.5);
    zb.death(0, &s);
    assert!(
        (zb.racers[0].zone - 2.6).abs() < 1e-5,
        "7.6 -> 2.6 as captured"
    );
    assert_eq!(zb.racers[0].bar, 0);
    zb.death(0, &s);
    assert_eq!(zb.racers[0].zone, 0.0, "floored at zero");
}

#[test]
fn a_barrier_hit_takes_1020_bar_points_and_voids_the_zone() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    zb.racers[0].bar = 3000;
    zb.racers[0].zone = 4.0;
    zb.barrier_hit(0, &s);
    assert_eq!(zb.racers[0].bar, 1980);
    assert_eq!(
        zb.racers[0].zone, 4.0,
        "LightBarrierPenalty is 0.0 on the disc"
    );
    assert!(zb.racers[0].voided);
    zb.racers[0].bar = 500;
    zb.barrier_hit(0, &s);
    assert_eq!(zb.racers[0].bar, 0, "never below empty");
}

#[test]
fn a_perfect_zone_scores_550_and_a_boost_or_damage_voids_it() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    for _ in 0..1210 {
        zb.passive(0, 100.0, DT, 1.0, &s);
    }
    assert_eq!(zb.racers[0].perfect_zones, 1);
    assert_eq!(zb.racers[0].bar, 550);
    // A hit in the next zone: the crossing scores nothing, and clears the void.
    zb.damaged(0);
    for _ in 0..1210 {
        zb.passive(0, 100.0, DT, 1.0, &s);
    }
    assert_eq!(zb.racers[0].perfect_zones, 1);
    assert_eq!(zb.racers[0].bar, 550);
    assert!(!zb.racers[0].voided);
    for _ in 0..1210 {
        zb.passive(0, 100.0, DT, 1.0, &s);
    }
    assert_eq!(zb.racers[0].perfect_zones, 2);
    // A boost voids too.
    bar_at(&mut zb, 0, 0.5);
    zb.boost(0, false, 0, &s).unwrap();
    let perfect = zb.racers[0].perfect_zones;
    for _ in 0..2400 {
        zb.passive(0, 100.0, DT, 1.0, &s);
    }
    assert_eq!(
        zb.racers[0].perfect_zones,
        perfect + 1,
        "the boosted zone scored nothing"
    );
}

#[test]
fn the_target_falls_by_one_every_five_seconds_after_target_times_eight() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    assert_eq!(zb.count_down_at, 240.0);
    let mut fell_at = Vec::new();
    for tick in 1..=(260 * 60) {
        if zb.tick_target(DT) {
            fell_at.push(tick);
        }
    }
    // 245 s, 250 s, 255 s, 260 s: four steps, the first at 240 + 5 (race 2's 29 at 245 s).
    assert_eq!(fell_at.len(), 4, "{fell_at:?}");
    assert!(
        (fell_at[0] as f32 / 60.0 - 245.0).abs() < 0.1,
        "{fell_at:?}"
    );
    assert_eq!(zb.target, 26);
}

#[test]
fn the_target_never_falls_below_one() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 2, &s);
    for _ in 0..(200 * 60) {
        zb.tick_target(DT);
    }
    assert_eq!(zb.target, 1);
}

#[test]
fn the_first_racer_in_grid_order_at_the_live_target_wins() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    zb.racers[5].zone = 29.5;
    assert_eq!(zb.winner(), None);
    zb.racers[5].zone = 30.0;
    zb.racers[3].zone = 31.0;
    assert_eq!(zb.winner(), Some(3));
    let mut zb = ZoneBattle::new(8, 30, &s);
    zb.racers[2].zone = 29.0;
    zb.target = 29;
    assert_eq!(zb.winner(), Some(2), "the live target, not the start one");
}

#[test]
fn standings_sort_by_zone_then_perfect_zones() {
    let s = stats();
    let mut zb = ZoneBattle::new(4, 30, &s);
    zb.racers[0].zone = 1.0;
    zb.racers[1].zone = 5.0;
    zb.racers[2].zone = 5.0;
    zb.racers[2].perfect_zones = 3;
    zb.racers[3].zone = 2.0;
    zb.sort();
    assert_eq!(&zb.order[..4], &[2, 1, 3, 0]);
    assert_eq!(zb.place_of(0), 3);
}

#[test]
fn the_stage_counter_wraps_past_fourteen_to_the_titles_value() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    zb.stage = STAGE_MAX;
    bar_at(&mut zb, 0, 1.0);
    zb.boost(0, true, 0, &s);
    assert_eq!(zb.stage, 0, "HD wraps to 0");
    zb.stage = STAGE_MAX;
    bar_at(&mut zb, 0, 1.0);
    zb.boost(0, true, 1, &s);
    assert_eq!(zb.stage, 1, "2048 wraps to 1");
    bar_at(&mut zb, 1, 1.0);
    zb.boost(1, false, 0, &s);
    assert_eq!(zb.stage, 1, "only the player's boost steps it");
}

#[test]
fn the_bar_is_capped_at_full() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    for _ in 0..20 {
        zb.award(0, s.score_speed_pad, 1.0, &s);
    }
    assert_eq!(zb.racers[0].bar, 3500);
}

#[test]
fn in_range_counts_the_boost_the_bar_would_give() {
    let s = stats();
    let mut zb = ZoneBattle::new(8, 30, &s);
    zb.racers[0].zone = 22.0;
    assert!(!zb.in_range(0, &s));
    bar_at(&mut zb, 0, 1.0);
    assert!(zb.in_range(0, &s));
}
