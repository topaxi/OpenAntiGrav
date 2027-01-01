//! How far a conversion is. The work of each stage is counted in units before the stage
//! starts, and each unit weighs what one took when measured, so the fraction follows the
//! time and not the count.

use anyhow::{Result, anyhow};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Read,
    Disc,
    Plans,
    Circuits,
    Ships,
    Models,
    Menu,
    Music,
    Voices,
}

impl Stage {
    pub const ALL: [Self; 9] = [
        Self::Read,
        Self::Disc,
        Self::Plans,
        Self::Circuits,
        Self::Ships,
        Self::Models,
        Self::Menu,
        Self::Music,
        Self::Voices,
    ];

    /// The seconds one unit takes, as a weight against the other stages'.
    const fn weight(self) -> f32 {
        match self {
            Self::Read => 0.06,
            Self::Plans => 0.02,
            Self::Disc => 0.05,
            Self::Circuits => 0.15,
            Self::Ships => 0.002,
            Self::Models => 0.001,
            Self::Menu => 0.007,
            // A song, and one of the far shorter voice-overs.
            Self::Music => 1.3,
            Self::Voices => 0.1,
        }
    }
}

/// The unit that is about to run.
pub struct Step<'a> {
    pub stage: Stage,
    /// Units of this stage finished, of `total`.
    pub done: usize,
    pub total: usize,
    /// What the unit works on, as the disc names it; empty where it has no name.
    pub name: &'a str,
    /// Of the whole conversion, never falling, and 1 only in the last step, after the
    /// last file is written.
    pub fraction: f32,
}

pub trait Listener {
    /// Told before each unit runs; `false` stops the conversion there.
    fn step(&mut self, step: &Step<'_>) -> bool;
    /// A line of the report.
    fn line(&mut self, text: &str);
}

/// For work whose steps and lines nobody watches.
pub(crate) struct Quiet;

impl Listener for Quiet {
    fn step(&mut self, _step: &Step<'_>) -> bool {
        true
    }

    fn line(&mut self, _text: &str) {}
}

pub(crate) struct Meter<'a> {
    listener: &'a mut dyn Listener,
    total: [usize; Stage::ALL.len()],
    started: [usize; Stage::ALL.len()],
    finished: [usize; Stage::ALL.len()],
    running: Option<Stage>,
    fraction: f32,
}

impl<'a> Meter<'a> {
    pub(crate) fn new(listener: &'a mut dyn Listener) -> Self {
        Self {
            listener,
            total: [0; Stage::ALL.len()],
            started: [0; Stage::ALL.len()],
            finished: [0; Stage::ALL.len()],
            running: None,
            fraction: 0.0,
        }
    }

    /// The units `stage` holds: an estimate until the stage starts, exact from then on.
    pub(crate) fn expect(&mut self, stage: Stage, units: usize) {
        self.total[stage as usize] = units;
    }

    /// Reports the next unit of `stage`, which the last one reported has finished before.
    pub(crate) fn step(&mut self, stage: Stage, name: &str) -> Result<()> {
        if let Some(last) = self.running.replace(stage) {
            self.finished[last as usize] += 1;
        }
        let at = stage as usize;
        let done = self.started[at];
        self.started[at] += 1;
        self.total[at] = self.total[at].max(self.started[at]);
        self.report(stage, done, name)
    }

    pub(crate) fn line(&mut self, text: &str) {
        self.listener.line(text);
    }

    /// The last step, of a conversion whose last file is written.
    pub(crate) fn finish(&mut self) {
        let stage = Stage::Voices;
        let total = self.total[stage as usize];
        self.listener.step(&Step {
            stage,
            done: total,
            total,
            name: "",
            fraction: 1.0,
        });
    }

    fn report(&mut self, stage: Stage, done: usize, name: &str) -> Result<()> {
        let cost = |units: &[usize; Stage::ALL.len()]| -> f32 {
            Stage::ALL
                .iter()
                .map(|&stage| stage.weight() * units[stage as usize] as f32)
                .sum()
        };
        let now = cost(&self.finished) / cost(&self.total).max(f32::MIN_POSITIVE);
        self.fraction = self.fraction.max(now.min(0.999));
        let step = Step {
            stage,
            done,
            total: self.total[stage as usize],
            name,
            fraction: self.fraction,
        };
        if self.listener.step(&step) {
            Ok(())
        } else {
            Err(anyhow!("stopped: the data folder is not complete"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Seen {
        fractions: Vec<f32>,
        stop_after: Option<usize>,
    }

    impl Listener for Seen {
        fn step(&mut self, step: &Step<'_>) -> bool {
            self.fractions.push(step.fraction);
            self.stop_after.is_none_or(|n| self.fractions.len() <= n)
        }

        fn line(&mut self, _text: &str) {}
    }

    #[test]
    fn the_bar_only_rises_though_counts_change_and_ends_at_one() {
        let mut seen = Seen::default();
        let mut meter = Meter::new(&mut seen);
        meter.expect(Stage::Read, 2);
        meter.expect(Stage::Ships, 1);
        meter.step(Stage::Read, "a").unwrap();
        meter.step(Stage::Read, "b").unwrap();
        meter.step(Stage::Read, "more than counted").unwrap();
        meter.expect(Stage::Ships, 50);
        for _ in 0..50 {
            meter.step(Stage::Ships, "").unwrap();
        }
        meter.finish();
        assert!(
            seen.fractions.windows(2).all(|w| w[0] <= w[1]),
            "{:?}",
            seen.fractions
        );
        assert!(
            seen.fractions[..seen.fractions.len() - 1]
                .iter()
                .all(|&f| f < 1.0)
        );
        assert_eq!(seen.fractions.last(), Some(&1.0));
    }

    #[test]
    fn a_listener_saying_no_stops_the_work() {
        let mut seen = Seen {
            stop_after: Some(1),
            ..Seen::default()
        };
        let mut meter = Meter::new(&mut seen);
        meter.expect(Stage::Read, 3);
        assert!(meter.step(Stage::Read, "a").is_ok());
        assert!(meter.step(Stage::Read, "b").is_err());
    }
}
