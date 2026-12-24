//! The committed physics rows, run once through `probe::run` for the verdict and once tick by
//! tick for the times.
//!
//! **One craft's physics** on the probe's fixture world: not a race, no AI, no rockets.

use alloc::{format, string::String, vec::Vec};

use oag_core::hash::StateHasher;
use oag_physics::probe::{self, Script};
use oag_physics::step;

include!(concat!(env!("OUT_DIR"), "/reference.rs"));

/// Nanoseconds since some start.
pub type Clock = fn() -> u64;

pub struct Row {
    pub ticks: u32,
    pub script: Script,
    pub got: (u64, u64),
    pub expected: (u64, u64),
}

impl Row {
    pub fn matches(&self) -> bool {
        self.got == self.expected
    }
}

pub fn rows() -> impl Iterator<Item = Row> {
    REFERENCE.iter().map(|&(ticks, script, f, t)| {
        let got = probe::run(script, ticks);
        Row {
            ticks,
            script,
            got: (got.final_hash, got.trajectory_hash),
            expected: (f, t),
        }
    })
}

/// Microseconds with two decimals, from nanoseconds.
fn us(nanos: u64) -> String {
    format!("{}.{:02}", nanos / 1000, nanos % 1000 / 10)
}

/// Times one row, tick by tick, the steps of `probe::run`. The last words are whether this
/// loop reached the row's own final hash.
pub fn times(row: &Row, clock: Clock) -> String {
    let handling = probe::handling();
    let world = probe::corridor();
    let mut state = probe::start(&handling);
    let mut took = Vec::with_capacity(row.ticks as usize);
    let mut hashing = 0;
    let mut trajectory = StateHasher::new();
    for tick in 0..row.ticks {
        let controls = probe::controls(row.script, tick);
        let environment = probe::environment(tick);
        let before = clock();
        step(
            &mut state,
            &controls,
            &handling,
            &environment,
            &world,
            probe::TICK,
        );
        let between = clock();
        probe::hash_state(&mut trajectory, &state);
        hashing += clock() - between;
        took.push(between - before);
    }
    let first = took[0];
    let rest = &mut took[1..];
    rest.sort_unstable();
    let mean = rest.iter().sum::<u64>() / rest.len() as u64;
    let same = trajectory.finish() == row.got.1;
    format!(
        "mean {} med {} worst {} first {} hash {}{}",
        us(mean),
        us(rest[rest.len() / 2]),
        us(rest[rest.len() - 1]),
        us(first),
        us(hashing / u64::from(row.ticks)),
        if same { "" } else { " LOOP DIFFERS" }
    )
}

#[cfg(target_os = "psp")]
/// `sqrt.s` against the correctly rounded root, over every 2039th bit pattern of `range`: the
/// count tried and of those that differ.
pub fn square_roots(range: core::ops::Range<u32>) -> (u32, u32) {
    let (mut tried, mut differ) = (0, 0);
    for bits in range.step_by(2039) {
        let x = f32::from_bits(bits);
        let hardware: f32;
        // SAFETY: one FPU instruction on a register.
        unsafe { core::arch::asm!("sqrt.s {0}, {1}", out(freg) hardware, in(freg) x) };
        // Rounding the 64-bit root once more gives the correctly rounded 32-bit one.
        let exact = libm::sqrt(f64::from(x)) as f32;
        tried += 1;
        differ += u32::from(hardware.to_bits() != exact.to_bits());
    }
    (tried, differ)
}
