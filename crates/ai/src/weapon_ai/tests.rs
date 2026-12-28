use super::*;

const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const NOSE: Vec3 = Vec3::new(0.0, 0.0, 1.0);
/// A Venom Rocket, as `WeaponStats_Elimination.xml` authors it.
const SPEED: f32 = 600.0;

fn still(x: f32, z: f32) -> Mover {
    Mover {
        position: Vec3::new(x, 0.0, z),
        velocity: NOSE * 150.0,
    }
}

fn path(others: &[Mover]) -> bool {
    target_in_path(Vec3::ZERO, UP, NOSE, SPEED, others.iter().copied())
}

#[test]
fn a_craft_on_the_nose_is_in_the_path_at_any_range_inside_the_horizon() {
    assert!(path(&[still(0.0, 50.0)]));
    // Far past this build's old 200-unit gate: the original has no range limit
    // short of the twenty-second horizon.
    assert!(path(&[still(0.0, 1500.0)]));
}

#[test]
fn the_corridor_widens_with_the_shot_flown() {
    // About eight and a half degrees of the shot's own travel plus four units.
    // A target at 150 a second ahead of a 600 shot is met a third further on
    // than it sits: 15 across at 50 is out, 15 across at 200 is in.
    assert!(!path(&[still(15.0, 50.0)]));
    assert!(path(&[still(15.0, 200.0)]));
    assert!(path(&[still(3.5, 0.5)]));
}

#[test]
fn nothing_behind_or_abeam_is_a_target() {
    assert!(!path(&[still(0.0, -50.0)]));
    assert!(!path(&[still(80.0, 0.0)]));
    assert!(!path(&[]));
}

#[test]
fn height_does_not_hide_a_target_the_plane_keeps_its_distance() {
    // Laid into the shooter's plane with its length kept: a craft 30 above on
    // the nose is 30 further along it, not out of the path.
    let above = Mover {
        position: Vec3::new(0.0, 30.0, 40.0),
        velocity: NOSE * 150.0,
    };
    assert!(path(&[above]));
}

fn situation() -> Situation {
    Situation {
        setup: Setup::Forward,
        aimed: true,
        eliminator: true,
        gap_ahead: None,
        gap_behind: None,
        player_gap: None,
        target_in_path: true,
        heap_words: false,
        odds: Odds {
            use_against_player: 1.1,
            use_against_ai: 1.2,
            absorb: 1.0,
        },
        shield: 100.0,
        law: Law::PULSE,
    }
}

#[test]
fn the_fire_index_follows_the_neighbours_and_an_eliminator_lifts_zero() {
    let mut s = situation();
    assert_eq!(s.fire_index(), 1);
    s.eliminator = false;
    assert_eq!(s.fire_index(), 0);
    s.gap_ahead = Some(60.0);
    assert_eq!(s.fire_index(), 3);
    s.gap_behind = Some(40.0);
    assert_eq!(s.fire_index(), 2);
    s.gap_ahead = Some(160.0);
    assert_eq!(s.fire_index(), 0);
}

#[test]
fn the_heap_words_add_two_to_a_forward_weapon_with_nobody_close_ahead() {
    let mut s = situation();
    s.eliminator = false;
    assert_eq!(s.fire_index(), 0);
    s.heap_words = true;
    assert_eq!(s.fire_index(), 2);
    assert_eq!(s.fire_chance(), long_way(RATE[2], 1.2));
    // A craft inside 100 behind still takes one off.
    s.gap_behind = Some(40.0);
    assert_eq!(s.fire_index(), 1);
    // A craft inside 100 ahead gives three, the two not added on top.
    s.gap_behind = None;
    s.gap_ahead = Some(60.0);
    assert_eq!(s.fire_index(), 3);
    s.heap_words = false;
    assert_eq!(s.fire_index(), 3);
    // Past 100 ahead counts as nobody close.
    s.heap_words = true;
    s.gap_ahead = Some(160.0);
    assert_eq!(s.fire_index(), 2);
    // In an Eliminator the two lifts the index past the floor of one.
    s.eliminator = true;
    assert_eq!(s.fire_index(), 2);
    s.heap_words = false;
    assert_eq!(s.fire_index(), 1);
}

#[test]
fn a_shield_without_the_heap_words_is_never_raised_outside_an_eliminator() {
    let mut s = shield();
    s.heap_words = false;
    assert_eq!(s.fire_index(), 0);
    assert_eq!(s.fire_chance(), 0.0);
    s.player_gap = Some(100.0);
    assert_eq!(s.fire_chance(), 0.0);
    // The Eliminator's floor of one applies to the Shield's zero too.
    s.eliminator = true;
    assert_eq!(s.fire_index(), 1);
    s.heap_words = true;
    assert_eq!(s.fire_index(), SHIELD_FIRE_INDEX);
}

#[test]
fn pulses_heap_words_read_non_zero_from_slot_three_on() {
    let law = Law::PULSE;
    // Slot 0 is the player racer, which has no weapon-AI object; slots 1 and
    // 2 are racers 0 and 1, on the zero-filled block.
    for slot in 0..3 {
        assert!(!law.heap_words(slot), "slot {slot}");
    }
    for slot in 3..8 {
        assert!(law.heap_words(slot), "slot {slot}");
    }
}

#[test]
fn the_chance_is_the_rate_times_the_authored_use() {
    let mut s = situation();
    // 0.002 * 1.2 * 5, the long way round.
    let expected = 1.0 / ((1.0 / 0.002_f32) * (1.0 / (1.2_f32 * 5.0)));
    assert_eq!(s.fire_chance(), expected);
    s.player_gap = Some(100.0);
    let expected = 1.0 / ((1.0 / 0.002_f32) * (1.0 / (1.1_f32 * 5.0)));
    assert_eq!(s.fire_chance(), expected);
    // Outside an Eliminator, nobody close ahead: never.
    s.eliminator = false;
    assert_eq!(s.fire_chance(), 0.0);
}

#[test]
fn nothing_fires_inside_the_hold() {
    let mut ai = WeaponAi::default();
    let s = situation();
    for _ in 0..HOLD_TICKS {
        ai.tick(true);
        assert_ne!(ai.decide(&s, 1.0, 0.0, 1.0), Decision::Fire);
    }
    ai.tick(true);
    assert_eq!(ai.decide(&s, 1.0, 0.0, 1.0), Decision::Fire);
}

#[test]
fn an_aimed_weapon_with_nothing_in_the_path_opens_the_window_and_keeps_it() {
    let mut ai = WeaponAi {
        held_ticks: 100,
        wait_ticks: 0,
        ..WeaponAi::default()
    };
    let mut s = situation();
    s.target_in_path = false;
    assert_ne!(ai.decide(&s, 0.0, 0.0, 1.0), Decision::Fire);
    assert_eq!(ai.wait_ticks, WAIT_TICKS);
    // The Quake is not aimed and fires on the roll alone.
    s.aimed = false;
    assert_eq!(ai.decide(&s, 1.0, 0.0, 1.0), Decision::Fire);
}

#[test]
fn a_target_inside_the_window_gets_the_top_rate_whatever_the_roll() {
    let mut ai = WeaponAi {
        held_ticks: 0,
        wait_ticks: 30,
        ..WeaponAi::default()
    };
    let s = situation();
    // The fire roll fails and the hold is not met; the window alone fires.
    assert_eq!(ai.decide(&s, 0.09, 1.0, 1.0), Decision::Fire);
    assert_eq!(ai.wait_ticks, 0);
    let mut ai = WeaponAi {
        held_ticks: 0,
        wait_ticks: 30,
        ..WeaponAi::default()
    };
    assert_ne!(ai.decide(&s, 0.1, 1.0, 1.0), Decision::Fire);
}

#[test]
fn the_clocks_count_ticks_and_an_empty_slot_resets_the_hold() {
    let mut ai = WeaponAi {
        held_ticks: 10,
        wait_ticks: 1,
        ..WeaponAi::default()
    };
    ai.tick(true);
    assert_eq!(
        ai,
        WeaponAi {
            held_ticks: 11,
            wait_ticks: 0,
            ..WeaponAi::default()
        }
    );
    ai.tick(false);
    assert_eq!(
        ai,
        WeaponAi {
            held_ticks: 0,
            wait_ticks: 0,
            ..WeaponAi::default()
        }
    );
}

#[test]
fn the_absorb_index_follows_the_shield_the_hold_and_the_road_ahead() {
    let mut s = situation();
    s.eliminator = false;
    s.gap_ahead = Some(200.0);
    assert_eq!(s.absorb_index(0), 0);
    // Nobody inside 300 ahead.
    s.gap_ahead = Some(301.0);
    assert_eq!(s.absorb_index(0), 1);
    s.gap_ahead = None;
    assert_eq!(s.absorb_index(0), 1);
    // Held past fifteen seconds.
    assert_eq!(s.absorb_index(ITCHY_TICKS + 1), 2);
    s.gap_ahead = Some(200.0);
    // One per shield tier, clamped at four.
    for (shield, index) in [
        (81.0, 0),
        (80.0, 1),
        (60.0, 2),
        (40.0, 3),
        (20.0, 4),
        (5.0, 4),
    ] {
        s.shield = shield;
        assert_eq!(s.absorb_index(0), index, "shield {shield}");
    }
    // An Eliminator forces zero.
    s.eliminator = true;
    assert_eq!(s.absorb_index(ITCHY_TICKS + 1), 0);
}

#[test]
fn a_failed_fire_roll_absorbs_on_the_absorb_roll_after_the_short_hold() {
    let mut s = situation();
    s.eliminator = false;
    s.shield = 10.0;
    // rate[4] * absorb 1.0.
    assert_eq!(s.absorb_chance(0), 1.0 / ((1.0 / 0.05_f32) * (1.0 / 1.0)));
    let mut ai = WeaponAi {
        held_ticks: ABSORB_HOLD_TICKS,
        wait_ticks: 0,
        ..WeaponAi::default()
    };
    assert_eq!(ai.decide(&s, 1.0, 1.0, 0.0), Decision::Hold);
    ai.held_ticks += 1;
    assert_eq!(ai.decide(&s, 1.0, 1.0, 0.0), Decision::Absorb);
    assert_eq!(ai.decide(&s, 1.0, 1.0, 0.05), Decision::Hold);
    // A healthy craft with somebody close ahead never absorbs: rate[0] is zero.
    s.shield = 100.0;
    s.gap_ahead = Some(50.0);
    assert_eq!(s.absorb_chance(0), 0.0);
}

/// HD's law with the authored `AllWeapons` row (`0.9 / 0.9 / 1.0`).
fn hd_law() -> Law {
    Law {
        step_scale: 0.5,
        all_weapons: Odds {
            use_against_player: 0.9,
            use_against_ai: 0.9,
            absorb: 1.0,
        },
        eliminator: EliminatorTerms::Authored {
            use_scale: 12.5,
            absorb_scale: 2.6,
        },
        ..Law::PULSE
    }
}

fn long_way(rate: f32, odds: f32) -> f32 {
    1.0 / ((1.0 / rate) * (1.0 / odds))
}

#[test]
fn the_step_scale_halves_fire_absorb_and_the_early_out() {
    let mut s = situation();
    s.eliminator = false;
    s.gap_ahead = Some(50.0);
    s.shield = 10.0;
    let pulse_fire = s.fire_chance();
    let pulse_absorb = s.absorb_chance(0);
    s.law.step_scale = 0.5;
    assert_eq!(s.fire_chance(), long_way(0.5 * RATE[3], 1.2));
    assert!(s.fire_chance() < pulse_fire * 0.51);
    assert_eq!(s.absorb_chance(0), long_way(0.5 * RATE[4], 1.0));
    assert!(s.absorb_chance(0) < pulse_absorb * 0.51);
    // The window's flat chance is `k * rate[4]`: 0.03 passes Pulse's 0.05 and
    // fails HD's 0.025.
    let mut ai = WeaponAi {
        held_ticks: 0,
        wait_ticks: 5,
        ..WeaponAi::default()
    };
    assert_eq!(ai.decide(&s, 0.03, 1.0, 1.0), Decision::Hold);
    s.law.step_scale = 1.0;
    assert_eq!(ai.decide(&s, 0.03, 1.0, 1.0), Decision::Fire);
}

#[test]
fn the_all_weapons_row_multiplies_use_and_absorb() {
    let mut s = situation();
    s.eliminator = false;
    s.gap_ahead = Some(50.0);
    s.shield = 10.0;
    s.law.all_weapons = hd_law().all_weapons;
    assert_eq!(s.fire_chance(), long_way(RATE[3], 1.2 * 0.9));
    s.player_gap = Some(100.0);
    assert_eq!(s.fire_chance(), long_way(RATE[3], 1.1 * 0.9));
    s.law.all_weapons.absorb = 0.5;
    assert_eq!(s.absorb_chance(0), long_way(RATE[4], 0.5));
}

#[test]
fn an_authored_eliminator_scales_use_and_absorb_and_keeps_the_absorb_index() {
    let mut s = situation();
    assert!(s.eliminator);
    assert_eq!(s.fire_chance(), long_way(RATE_ELIMINATOR[1], 1.2 * 5.0));
    assert_eq!(s.absorb_index(0), 0);
    s.law = hd_law();
    s.shield = 10.0;
    assert_eq!(
        s.fire_chance(),
        long_way(0.5 * RATE_ELIMINATOR[1], 1.2 * 0.9 * 12.5)
    );
    // The index is the setup's, not forced to zero: four shield tiers and the
    // nobody-ahead step clamp to four.
    assert_eq!(s.absorb_index(0), 4);
    assert_eq!(
        s.absorb_chance(0),
        long_way(0.5 * RATE_ELIMINATOR[4], 1.0 * 1.0 * 2.6)
    );
}

#[test]
fn the_demos_doubled_use_doubles_the_fire_odds_and_leaves_the_absorb_odds() {
    let mut s = situation();
    s.eliminator = false;
    s.gap_ahead = Some(50.0);
    let fire = s.fire_chance();
    let absorb = s.absorb_chance(0);
    s.law.use_scale = 2.0;
    assert_eq!(
        s.fire_chance(),
        long_way(s.rates()[s.fire_index()], 1.2 * 2.0)
    );
    assert!(s.fire_chance() > fire);
    assert_eq!(s.absorb_chance(0), absorb);
}

fn shield() -> Situation {
    Situation {
        setup: Setup::Shield,
        aimed: false,
        eliminator: false,
        target_in_path: false,
        heap_words: true,
        ..situation()
    }
}

#[test]
fn a_held_shield_rolls_at_index_two_on_the_player_ahead_or_behind() {
    let mut s = shield();
    // Nobody near: index two all the same, on `useAgainstAI`.
    assert_eq!(s.fire_index(), SHIELD_FIRE_INDEX);
    assert_eq!(s.fire_chance(), long_way(RATE[2], 1.2));
    // The neighbours that move a forward weapon's index do not move it.
    s.gap_ahead = Some(50.0);
    s.gap_behind = Some(50.0);
    assert_eq!(s.fire_index(), 2);
    // The player inside 150 ahead or 200 behind picks `useAgainstPlayer`.
    s.player_gap = Some(100.0);
    assert_eq!(s.fire_chance(), long_way(RATE[2], 1.1));
    s.player_gap = Some(-150.0);
    assert_eq!(s.fire_chance(), long_way(RATE[2], 1.1));
    s.player_gap = Some(-250.0);
    assert_eq!(s.fire_chance(), long_way(RATE[2], 1.2));
    // A forward weapon does not look behind: without the heap words and with
    // nobody close it has index zero, the player behind or not.
    s.setup = Setup::Forward;
    s.heap_words = false;
    s.player_gap = Some(-150.0);
    s.gap_ahead = None;
    s.gap_behind = None;
    assert_eq!(s.fire_chance(), 0.0);
}

#[test]
fn a_held_shield_absorbs_on_the_shield_tiers_alone() {
    let mut s = shield();
    // Healthy, nobody ahead, held past fifteen seconds: still index zero, which
    // the ordinary table rates zero. A forward weapon would be at two.
    assert_eq!(s.absorb_index(ITCHY_TICKS + 1), 0);
    assert_eq!(s.absorb_chance(ITCHY_TICKS + 1), 0.0);
    s.setup = Setup::Forward;
    assert_eq!(s.absorb_index(ITCHY_TICKS + 1), 2);
    s.setup = Setup::Shield;
    s.shield = 50.0;
    assert_eq!(s.absorb_index(0), 2);
    s.shield = 10.0;
    assert_eq!(s.absorb_index(0), 4);
}

#[test]
fn a_held_shield_is_raised_on_a_passed_roll_after_the_hold() {
    let s = shield();
    let chance = s.fire_chance();
    let mut ai = WeaponAi::default();
    for _ in 0..HOLD_TICKS {
        ai.tick(true);
    }
    // Not aimed: no target needed, and a pass is a fire.
    assert_eq!(ai.decide(&s, 1.0, chance * 0.5, 1.0), Decision::Hold);
    ai.tick(true);
    assert_eq!(ai.decide(&s, 1.0, chance * 0.5, 1.0), Decision::Fire);
    assert_eq!(ai.decide(&s, 1.0, chance, 1.0), Decision::Hold);
}

#[test]
fn a_mine_or_bomb_rolls_on_the_craft_behind_and_the_craft_ahead() {
    let mut s = Situation {
        setup: Setup::Behind,
        aimed: false,
        ..situation()
    };
    assert_eq!(s.fire_index(), 1);
    // The heap words move a forward weapon's index, not this one.
    s.heap_words = true;
    assert_eq!(s.fire_index(), 1);
    s.gap_ahead = Some(250.0);
    assert_eq!(s.fire_index(), 2);
    s.gap_ahead = Some(350.0);
    s.gap_behind = Some(60.0);
    assert_eq!(s.fire_index(), 3);
    s.gap_ahead = Some(250.0);
    assert_eq!(s.fire_index(), 4);
    s.gap_behind = Some(150.0);
    assert_eq!(s.fire_index(), 2);
    // Only the player behind is `useAgainstPlayer`: it works on nobody ahead.
    s.eliminator = false;
    s.player_gap = Some(100.0);
    assert_eq!(s.fire_chance(), long_way(RATE[2], 1.2));
    s.player_gap = Some(-150.0);
    assert_eq!(s.fire_chance(), long_way(RATE[2], 1.1));
    // The absorb index is the shield tiers alone.
    s.gap_ahead = None;
    assert_eq!(s.absorb_index(ITCHY_TICKS + 1), 0);
    s.shield = 50.0;
    assert_eq!(s.absorb_index(0), 2);
}

#[test]
fn the_share_of_held_cannon_triggers_is_the_measured_one() {
    let held = (0..7000).filter(|&seed| cannon_trigger_held(seed)).count() as f32 / 7000.0;
    assert!((held - CANNON_HELD_SHARE).abs() < 0.02, "{held}");
}

#[test]
fn a_passed_fire_holds_the_use_button_for_seven_tenths_of_a_second_and_decides_nothing_meanwhile() {
    let mut ai = WeaponAi::default();
    assert!(!ai.trigger_held());
    assert!(
        !ai.skips_for_held_trigger(true),
        "nothing held, nothing to skip"
    );
    ai.hold_trigger();
    assert!(ai.trigger_held(), "held on the tick of the fire");
    let mut held = 1;
    let mut skipped = 0;
    while ai.skips_for_held_trigger(true) {
        skipped += 1;
        if ai.trigger_held() {
            held += 1;
        }
    }
    assert_eq!(skipped, usize::from(TRIGGER_TICKS));
    assert_eq!(
        held,
        usize::from(TRIGGER_TICKS),
        "the tick of the fire and the ones after it"
    );
    assert!(
        (f32::from(TRIGGER_TICKS) / 60.0 - 0.7).abs() < 1.0 / 60.0,
        "the original's 0.7 s"
    );
    assert!(!ai.trigger_held());
}

#[test]
fn the_use_button_is_let_go_when_the_weapon_has_gone() {
    let mut ai = WeaponAi::default();
    ai.hold_trigger();
    assert!(ai.skips_for_held_trigger(true));
    assert!(ai.trigger_held());
    // The pass that finds the slot empty lets go, and makes no decision either.
    assert!(ai.skips_for_held_trigger(false));
    assert!(!ai.trigger_held());
    assert!(!ai.skips_for_held_trigger(true));
}
