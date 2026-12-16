use super::*;

/// 2048's numbers.
const LAW: StartDelay = StartDelay {
    updates_per_second: 30.0,
    one_in: 60,
    span_seconds: 3.8,
    go_seconds: 5.1,
    roster_dir: "",
};

/// The original's start times read live, two boots of a Mall grid, eight craft each
/// (`engine-flare.md`, "The start delay").
const MEASURED: [f32; 16] = [
    5.36, 4.90, 4.71, 2.10, 2.28, 2.25, 4.39, 4.29, 4.35, 3.37, 1.93, 0.87, 3.68, 3.79, 3.31, 3.59,
];

#[test]
fn starts_follow_the_measured_grids() {
    let starts: Vec<f32> = (0..2000u64)
        .flat_map(|seed| (1..8).map(move |slot| start(&LAW, seed, slot)))
        .collect();
    let lit: Vec<f32> = starts.iter().copied().filter(|s| s.is_finite()).collect();
    // `(59/60)^153` of the craft choose nothing before GO.
    let dark = 1.0 - lit.len() as f32 / starts.len() as f32;
    assert!((dark - 0.0764).abs() < 0.006, "{dark}");
    // The choice falls in 5.1 s of updates and the start up to 3.8 s past it.
    assert!(
        lit.iter().all(|&s| s > 0.0 && s < 5.1 + 3.8),
        "out of range"
    );
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    // 3.48 s at 30 updates a second (2.87 s at 60): sixteen measured crafts mean 3.45 s.
    assert!((mean(&lit) - 3.48).abs() < 0.05, "{}", mean(&lit));
    assert!((mean(&lit) - mean(&MEASURED)).abs() < 0.15);
}

#[test]
fn one_seed_gives_one_start_and_slots_differ() {
    let a: Vec<f32> = (1..8).map(|slot| start(&LAW, 7, slot)).collect();
    let b: Vec<f32> = (1..8).map(|slot| start(&LAW, 7, slot)).collect();
    assert_eq!(a, b);
    assert!(a.windows(2).any(|w| w[0] != w[1]), "{a:?}");
}

#[test]
fn go_falls_on_the_measured_second_of_the_flares_clock() {
    assert_eq!(clock(&LAW, COUNTDOWN_TICKS), 5.1);
    assert!((clock(&LAW, 0) - 0.567).abs() < 0.001, "{}", clock(&LAW, 0));
}
