use std::ops::Range;

use super::*;

/// The numbers HD's three skill rows share.
const SKILL: Skill = Skill {
    use_bar_min: 0.3,
    attack: 1.0,
    absorb: 0.4,
    bar_multiplier: 1.0,
    use_bar_wait: 2.0,
    clamp_off_after: 7,
    clamp_off_chance: 0.5,
    clamp_off_for: 15.0,
    input: [oag_tables::duel_stats::Input {
        zone: 0.0,
        look_ahead_secs: 0.3,
        turn_mul: 1.0,
    }; oag_tables::duel_stats::INPUT_ROWS],
};

/// A generator whose next draws fall in `ranges`.
fn drawing(ranges: &[Range<f32>]) -> Rng {
    (1..1_000_000)
        .map(Rng::new)
        .find(|rng| {
            let mut rng = rng.clone();
            ranges.iter().all(|range| range.contains(&rng.next_f32()))
        })
        .expect("a seed draws in the ranges")
}

/// How many numbers `after` has drawn since `before`.
fn draws(before: &Rng, after: &Rng) -> usize {
    let mut rng = before.clone();
    (0..8)
        .find(|_| {
            let same = rng == *after;
            rng.next_u32();
            same
        })
        .expect("few draws")
}

fn waited(threshold: f32, last_bar: f32) -> AiBar {
    AiBar {
        timer: 10.0,
        threshold,
        last_bar,
    }
}

/// A step of no length, so a test's timer is the one the law compares.
fn step(ai: &mut AiBar, bar: f32, energy: f32, barrier: bool, rng: &mut Rng) -> Option<Spend> {
    let sight = Sight {
        bar,
        energy,
        skill: &SKILL,
        zone_trigger: 0.1,
        dt: 0.0,
    };
    ai.decide(&sight, || barrier, rng)
}

#[test]
fn a_new_craft_has_drawn_no_threshold() {
    assert_eq!(AiBar::default().threshold, UNDRAWN);
}

#[test]
fn both_gates_are_strict() {
    let start = Rng::new(7);
    let mut rng = start.clone();
    // At the trigger exactly, and at the wait exactly, nothing is drawn, whatever else holds.
    let mut at_trigger = waited(UNDRAWN, 0.0);
    assert_eq!(step(&mut at_trigger, 0.1, 5.0, true, &mut rng), None);
    let mut at_wait = AiBar {
        timer: SKILL.use_bar_wait,
        ..waited(UNDRAWN, 0.0)
    };
    assert_eq!(step(&mut at_wait, 1.0, 5.0, true, &mut rng), None);
    assert_eq!((at_trigger.threshold, at_wait.threshold), (-1.0, -1.0));
    assert_eq!(rng, start);
    // The timer runs with the bar empty.
    let sight = Sight {
        bar: 0.0,
        energy: 100.0,
        skill: &SKILL,
        zone_trigger: 0.1,
        dt: 0.5,
    };
    let mut idle = AiBar::default();
    idle.decide(&sight, || false, &mut rng);
    assert_eq!(idle.timer, 0.5);
}

#[test]
fn a_threshold_is_the_minimum_plus_a_draw_capped_at_a_full_bar() {
    let mut ai = waited(UNDRAWN, 0.0);
    let mut rng = drawing(&[0.2..0.21]);
    assert_eq!(step(&mut ai, 0.2, 100.0, false, &mut rng), None);
    assert!((0.5..0.51).contains(&ai.threshold), "{}", ai.threshold);
    assert_eq!(ai.last_bar, 0.2);

    let mut ai = waited(UNDRAWN, 0.0);
    let mut rng = drawing(&[0.9..0.91]);
    assert_eq!(step(&mut ai, 0.99, 100.0, false, &mut rng), None);
    assert_eq!(ai.threshold, 1.0);
    // No roll was made, so the wait is still over and the full bar spends at once.
    assert_eq!(ai.timer, 10.0);
    assert_eq!(
        step(&mut ai, 1.0, 100.0, false, &mut rng),
        Some(Spend::Boost)
    );
}

#[test]
fn a_boost_goes_on_half_a_bar_and_restarts_the_wait() {
    let mut ai = waited(0.4, 0.3);
    assert_eq!(
        step(&mut ai, 0.5, 100.0, false, &mut Rng::new(1)),
        Some(Spend::Boost)
    );
    assert_eq!((ai.timer, ai.threshold), (0.0, UNDRAWN));
}

#[test]
fn a_knock_lowers_the_threshold_to_no_less_than_the_minimum() {
    let mut rng = Rng::new(1);
    let mut ai = waited(0.9, 0.5);
    step(&mut ai, 0.4, 100.0, false, &mut rng);
    assert_eq!((ai.threshold, ai.last_bar), (0.9 * 0.6, 0.4));
    let mut ai = waited(0.4, 0.29);
    step(&mut ai, 0.2, 100.0, false, &mut rng);
    assert_eq!(ai.threshold, 0.3);
}

#[test]
fn a_bar_that_rose_since_the_draw_is_not_knocked_until_it_falls_below_it() {
    let mut rng = Rng::new(1);
    let mut ai = waited(0.9, 0.3);
    for bar in [0.8, 0.5, 0.3] {
        assert_eq!(step(&mut ai, bar, 100.0, false, &mut rng), None);
        assert_eq!((ai.threshold, ai.last_bar), (0.9, 0.3), "at {bar}");
    }
}

#[test]
fn low_energy_or_a_barrier_rolls_an_absorb() {
    let pass = drawing(&[0.0..0.39]);
    for (energy, barrier, spend) in [
        (20.0, false, Some(Spend::Absorb)),
        (20.1, false, None),
        (100.0, true, Some(Spend::Absorb)),
    ] {
        let mut ai = waited(0.9, 0.2);
        let mut rng = pass.clone();
        assert_eq!(step(&mut ai, 0.2, energy, barrier, &mut rng), spend);
        // The absorb needs no threshold, and drops the one it had.
        assert_eq!(ai.threshold < 0.0, spend.is_some());
        assert_eq!(draws(&pass, &rng), usize::from(spend.is_some()));
    }
}

#[test]
fn a_failed_absorb_restarts_the_wait_and_may_still_boost_in_the_same_step() {
    let start = drawing(&[0.5..0.9]);
    let mut rng = start.clone();
    let mut ai = waited(0.9, 0.2);
    assert_eq!(step(&mut ai, 0.2, 5.0, false, &mut rng), None);
    assert_eq!((ai.timer, ai.threshold), (0.0, 0.9));
    assert_eq!(draws(&start, &rng), 1);

    let mut rng = start.clone();
    let mut ai = waited(0.4, 0.2);
    assert_eq!(step(&mut ai, 0.5, 5.0, false, &mut rng), Some(Spend::Boost));
    assert_eq!(draws(&start, &rng), 2);
}

#[test]
fn a_failed_boost_roll_restarts_the_wait_and_keeps_the_threshold() {
    let mut ai = waited(0.4, 0.2);
    let sight = Sight {
        bar: 0.5,
        energy: 100.0,
        skill: &Skill {
            attack: 0.5,
            ..SKILL
        },
        zone_trigger: 0.1,
        dt: 0.0,
    };
    let mut rng = drawing(&[0.6..0.9]);
    assert_eq!(ai.decide(&sight, || false, &mut rng), None);
    assert_eq!((ai.timer, ai.threshold), (0.0, 0.4));
}
