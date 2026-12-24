//! How many race steps a picture takes, and how evenly the pictures came.
//!
//! The step is fixed, and the race owes one for every blank of the screen that has passed.
//! A picture that comes late owes one more than usual. Taking that one at once would make
//! the next picture late as well, and so on for as long as a step and a picture fit between
//! two blanks but two steps and a picture do not. So one step may stay owed: it is taken
//! when it fits. The race is then a sixtieth of a second behind the clock, never more.

use alloc::string::String;
use std::format;
use std::vec::Vec;

/// Between two blanks, microseconds.
const BLANK: u32 = 16_683;
/// Left free when an owed step is taken.
const SPARE: u32 = 1_500;
/// The most steps one picture takes beyond its usual number. What is owed past that is let
/// go, and the race runs slower than the clock.
const MORE: u32 = 2;

pub struct Pace {
    /// The blanks a picture stays at least, which is also its usual number of steps.
    usual: u32,
    owed: u32,
    last: Option<u32>,
    /// What a step and the rest of a picture took lately, microseconds.
    step: u32,
    rest: u32,
    /// Steps let go.
    pub lost: u32,
}

impl Pace {
    pub fn new(usual: u32) -> Self {
        Self {
            usual,
            owed: 0,
            last: None,
            step: 0,
            rest: 0,
            lost: 0,
        }
    }

    /// The steps of the picture that starts at `blank`, the count of blanks so far.
    pub fn steps(&mut self, blank: u32) -> u32 {
        let passed = self
            .last
            .replace(blank)
            .map_or(self.usual, |last| blank.wrapping_sub(last));
        self.owed += passed;
        let steps = if self.owed <= self.usual {
            self.owed
        } else {
            let all = self.owed * self.step + self.rest + SPARE;
            if all < self.usual * BLANK {
                self.owed
            } else {
                (self.owed - 1).max(self.usual)
            }
        }
        .min(self.usual + MORE);
        self.owed -= steps;
        if self.owed > 1 {
            self.lost += self.owed - 1;
            self.owed = 1;
        }
        steps
    }

    /// What the picture just built took: its `steps` together, and all the rest.
    pub fn took(&mut self, steps: u32, stepping: u32, rest: u32) {
        if let Some(step) = stepping.checked_div(steps) {
            self.step = step;
        }
        self.rest = rest;
    }

    /// A paused race is owed nothing when it goes on.
    pub fn rest(&mut self) {
        self.owed = 0;
        self.last = None;
    }
}

/// For how many blanks each picture of the race was on the screen.
pub struct Shown {
    usual: u32,
    /// One, two, three, more.
    counts: [u32; 4],
    run: u32,
    longest: u32,
    blanks: u32,
}

impl Shown {
    pub fn new(usual: u32) -> Self {
        Self {
            usual,
            counts: [0; 4],
            run: 0,
            longest: 0,
            blanks: 0,
        }
    }

    pub fn picture(&mut self, blanks: u32) {
        if blanks == 0 {
            return;
        }
        self.counts[(blanks as usize - 1).min(3)] += 1;
        self.blanks += blanks;
        self.run = if blanks <= self.usual {
            self.run + 1
        } else {
            0
        };
        self.longest = self.longest.max(self.run);
    }

    pub fn lines(&self, lost: u32) -> Vec<String> {
        let all = self.counts.iter().sum::<u32>().max(1);
        let share = |count: u32| f64::from(count) * 100.0 / f64::from(all);
        vec![
            format!(
                "pictures a second {:.1}; shown for 1 blank {:.1}%, 2 {:.1}%, 3 {:.1}%, more {:.1}%",
                f64::from(all) * 59.94 / f64::from(self.blanks.max(1)),
                share(self.counts[0]),
                share(self.counts[1]),
                share(self.counts[2]),
                share(self.counts[3]),
            ),
            format!(
                "longest run without a late picture {} pictures; race steps let go {lost}",
                self.longest
            ),
        ]
    }
}
