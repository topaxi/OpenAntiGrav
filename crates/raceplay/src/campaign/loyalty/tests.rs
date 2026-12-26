use super::*;

#[test]
fn the_bonus_reasons_are_one_per_unit_at_the_modes_own_rate() {
    let inputs = LoyaltyInputs {
        mode: oag_race::Mode::Eliminator,
        laps: 2,
        perfect_laps: 1,
        kills: 1,
        zones: 0,
        perfect_zones: 0,
        difficulty: None,
        suggested_ship: false,
    };
    assert_eq!(
        loyalty_reasons(inputs),
        [
            "MSC_LOY_LAP10",
            "MSC_LOY_LAP10",
            "MSC_LOY_PLAP20",
            "MSC_LOY_ELIM30"
        ]
    );
    let trial = LoyaltyInputs {
        mode: oag_race::Mode::TimeTrial,
        laps: 1,
        perfect_laps: 0,
        kills: 0,
        ..inputs
    };
    assert_eq!(loyalty_reasons(trial), ["MSC_LOY_LAP30"]);
}

/// The two live races
/// (`docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`'s
/// "Runtime-confirmed 2026-09-14"): a 3-lap Time Trial, zero of
/// everything else, is `90` both times, independent of pace.
#[test]
fn a_three_lap_time_trial_with_nothing_else_reproduces_ninety() {
    let award = loyalty_award(LoyaltyInputs {
        mode: oag_race::Mode::TimeTrial,
        laps: 3,
        perfect_laps: 0,
        kills: 0,
        zones: 0,
        perfect_zones: 0,
        difficulty: None,
        suggested_ship: false,
    });
    assert_eq!(award, 90);
}

/// `SingleRace`'s own difficulty multiplier - decompiled, not
/// independently live-verified (see the module's own doc on
/// `loyalty_award`) - doubles/triples/quadruples the lap term, and a
/// suggested-ship race doubles whatever that already is.
#[test]
fn single_race_carries_a_difficulty_multiplier_the_other_modes_do_not() {
    let base = |difficulty| {
        loyalty_award(LoyaltyInputs {
            mode: oag_race::Mode::SingleRace,
            laps: 3,
            perfect_laps: 0,
            kills: 0,
            zones: 0,
            perfect_zones: 0,
            difficulty,
            suggested_ship: false,
        })
    };
    // 3 laps * 15 = 45, times the multiplier.
    assert_eq!(base(None), 45, "no honest mapping - defaults to x1");
    assert_eq!(base(Some(0)), 90, "easy - x2");
    assert_eq!(base(Some(1)), 135, "medium - x3");
    assert_eq!(base(Some(2)), 180, "hard - x4");

    let suggested = loyalty_award(LoyaltyInputs {
        mode: oag_race::Mode::SingleRace,
        laps: 3,
        perfect_laps: 0,
        kills: 0,
        zones: 0,
        perfect_zones: 0,
        difficulty: Some(0),
        suggested_ship: true,
    });
    assert_eq!(
        suggested, 180,
        "easy x2, doubled again for a suggested ship"
    );
}

/// `Zone`/`Eliminator` take the fixed `10`/`20` lap rate and their own
/// kill/zone terms, and carry no difficulty multiplier at all.
#[test]
fn zone_and_eliminator_use_the_low_rate_and_their_own_terms() {
    let zone = loyalty_award(LoyaltyInputs {
        mode: oag_race::Mode::Zone,
        laps: 0,
        perfect_laps: 0,
        kills: 0,
        zones: 5,
        perfect_zones: 1,
        difficulty: Some(2), // ignored outside SingleRace
        suggested_ship: false,
    });
    assert_eq!(zone, 5 * 10 + 20);

    let eliminator = loyalty_award(LoyaltyInputs {
        mode: oag_race::Mode::Eliminator,
        laps: 2,
        perfect_laps: 0,
        kills: 3,
        zones: 0,
        perfect_zones: 0,
        difficulty: None,
        suggested_ship: false,
    });
    assert_eq!(eliminator, 2 * 10 + 3 * 30);
}

/// A Zone run pays loyalty on its own tallies (`Race_ComputeLoyaltyAward`'s `+0x1140`,
/// `+0x1144`, `+0x1138`); another mode on the laps it flew and no perfect-lap term.
#[test]
fn zone_loyalty_pays_its_cleared_and_perfect_laps() {
    let zone = oag_race::RaceState {
        mode: oag_race::Mode::Zone,
        laps_cleared: 4,
        perfect_laps: 3,
        ..oag_race::RaceState::default()
    };
    assert_eq!(loyalty_lap_terms(&zone, 9, 7), (4, 3, 7));
    let trial = oag_race::RaceState {
        mode: oag_race::Mode::TimeTrial,
        ..oag_race::RaceState::default()
    };
    assert_eq!(loyalty_lap_terms(&trial, 3, 7), (3, 0, 0));
}

/// What the desktop's end screen banks on Pulse, and nothing where a title does not bank there.
#[test]
fn a_finished_race_banks_its_award_for_the_team_flown() {
    let mut race = crate::tests::race_with_a_grid();
    let laps = race.core.sim.world.laps_target().expect("a lap race");
    let standing = &mut race.core.sim.world.ships[0].standing;
    standing.lap = laps + 1;
    standing.finish_tick = Some(oag_race::COUNTDOWN_TICKS + 5_000);
    race.core.sim.world.primary_race_mut().finished = true;

    let mut store = oag_records::Store::default();
    let banked = bank_endrace(&mut store, oag_pulse::TITLE, "Assegai", &race.core);
    assert_eq!(banked, Some((laps * 15, laps * 15)));
    assert_eq!(store.loyalty_total(oag_pulse::TITLE, "Assegai"), laps * 15);

    race.core.sim.world.ships[0].standing.finish_tick = None;
    race.core.sim.world.ships[0].physics.craft_state = oag_physics::CraftState::Destroyed;
    let banked = bank_endrace(&mut store, oag_pulse::TITLE, "Assegai", &race.core);
    assert_eq!(banked, Some((0, laps * 15)), "a wreck banks nothing");

    assert_eq!(
        bank_endrace(&mut store, oag_pure::TITLE, "Assegai", &race.core),
        None
    );
}
