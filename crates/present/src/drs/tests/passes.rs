//! A machine whose timed passes outside [`Cost::scalable`] cost more than [`RESIDUAL_SHARE`] of
//! the period, simulated frame by frame against the controller.
//!
//! The numbers are a report's: a packed 3D race at 3840x2160, both eyes summed, on a GPU that
//! misses 60 Hz at full size and holds it at half (`docs/rendering/dynamic-resolution.md`, "The
//! passes outside the scene"). The machine is a model of it, not a measurement.

use super::*;

const TARGET: Target = Target::OFFERED[2];

/// One machine's GPU cost in seconds, each part `flat + per_pixel * scale^2`.
#[derive(Clone, Copy)]
struct Machine {
    scene: (f32, f32),
    passes: (f32, f32),
    /// GPU work no timer reaches.
    untimed: f32,
}

/// Both eyes: scene 10.6 ms at full size and 4.8 at half, passes 8.9 and 8.3.
const PACKED: Machine = Machine {
    scene: (0.002_87, 0.007_73),
    passes: (0.008_1, 0.000_8),
    untimed: 0.001_3,
};

/// The same race in mono, which holds the rate at full size.
const MONO: Machine = Machine {
    scene: (0.001_4, 0.006_9),
    passes: (0.006_0, 0.000_4),
    untimed: 0.000_8,
};

impl Machine {
    fn cost(self, scale: f32) -> Cost {
        let at = |(flat, per_pixel): (f32, f32)| flat + per_pixel * scale * scale;
        Cost {
            scalable: at(self.scene),
            fixed: 0.0,
            blur: 0.0,
            passes: at(self.passes),
        }
    }

    fn work(self, scale: f32) -> f32 {
        let cost = self.cost(scale);
        cost.total() + cost.passes + self.untimed
    }
}

/// What a run ended on.
struct Run {
    scale: f32,
    /// Moves of the scale over the last thousand frames, probes aside.
    changes: u32,
}

/// Runs `machine` under `limits`, shown on a display refreshing every `refresh` seconds: a frame
/// goes up at the first refresh after its work is done, so a GPU a little too slow alternates
/// between one refresh and two and only the mean says how slow it is. `None` is a loop nothing
/// paces.
fn run(machine: Machine, limits: Limits, refresh: Option<f32>) -> Run {
    let mut drs = Controller::new();
    let mut changes = 0;
    let (mut done, mut shown) = (0.0f64, 0.0f64);
    for frame in 0..6_000 {
        let scale = drs.scale();
        let interval = match refresh.map(f64::from) {
            None => machine.work(scale),
            Some(refresh) => {
                // One frame queued at most: the GPU starts no earlier than the last one went up.
                done = done.max(shown - refresh) + f64::from(machine.work(scale));
                let slot = ((done / refresh).ceil() * refresh).max(shown + refresh);
                let interval = slot - shown;
                shown = slot;
                interval as f32
            }
        };
        let probing = drs.probing();
        let moved = drs
            .record(machine.cost(scale), Some(interval), limits)
            .is_some();
        if moved && !probing && !drs.probing() && frame >= 5_000 {
            changes += 1;
        }
    }
    Run {
        scale: drs.scale(),
        changes,
    }
}

fn limits_down_to(percent: u32) -> Limits {
    let ceiling = (3840, 2160);
    Limits::new(
        ceiling,
        (ceiling.0 * percent / 100, ceiling.1 * percent / 100),
        TARGET,
    )
}

#[test]
fn passes_over_the_share_take_the_scale_down_until_the_rate_holds() {
    let period = TARGET.period().expect("on");
    assert!(PACKED.work(1.0) > period && PACKED.work(0.5) < period);
    for refresh in [Some(period), Some(period / 4.0), None] {
        let run = run(PACKED, limits_down_to(25), refresh);
        let work = PACKED.work(run.scale);
        assert!(
            work <= period,
            "settled at {} with {work} s of work in a {period} s frame ({refresh:?})",
            run.scale
        );
        assert!(run.scale >= 0.6, "fell to {} for nothing", run.scale);
        assert_eq!(run.changes, 0, "still hunting at {}", run.scale);
    }
}

#[test]
fn passes_over_the_share_stop_at_the_players_minimum() {
    let period = TARGET.period().expect("on");
    let floor = 0.85;
    assert!(PACKED.work(floor) > period, "the floor must not be enough");
    let run = run(PACKED, limits_down_to(85), Some(period));
    assert!((run.scale - floor).abs() < 1e-6, "at {}", run.scale);
}

/// Counting the passes must not cost a machine that fits its pixels: they are what the share was
/// held back for, so they replace it and are not added to it.
#[test]
fn a_machine_that_holds_the_rate_at_full_size_keeps_it() {
    let period = TARGET.period().expect("on");
    assert!(MONO.work(1.0) < period);
    let run = run(MONO, limits_down_to(25), Some(period));
    assert!((run.scale - 1.0).abs() < 1e-6, "fell to {}", run.scale);
}
