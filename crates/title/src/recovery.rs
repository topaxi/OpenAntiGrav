//! Which of the ways a craft is put back a title has.
//!
//! [`ResetEnables`] says which triggers exist, [`ResetClocks`] how long the airborne and the
//! distance ones wait on a circuit; the rest of the numbers are the race's
//! (`oag_race::recovery::ResetTriggers`). A title that has not read its own runs Pulse's law
//! (`docs/gameplay/leaving-the-track.md`).

use crate::pre_race::Sourced;

/// One enable per trigger, each with where it came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResetEnables {
    /// Touching an authored `Reset` volume.
    pub reset_zone: Sourced<bool>,
    /// No hover probe touching anything for too long.
    pub airborne: Sourced<bool>,
    /// Too far from the located spline sample for too long.
    pub distance: Sourced<bool>,
    /// The collision cage's reset.
    pub cage: Sourced<bool>,
    /// An opponent well under its line, on another road.
    pub beneath: Sourced<bool>,
    /// An opponent stopped while asking to move.
    pub stalled: Sourced<bool>,
}

impl ResetEnables {
    /// Pulse: the original's reset zone, airborne clock, distance dwell and cage are read
    /// off the executable; the beneath and stall rescues are this project's.
    pub const PULSE: Self = Self {
        reset_zone: Sourced::measured(true),
        airborne: Sourced::measured(true),
        distance: Sourced::measured(true),
        cage: Sourced::measured(true),
        beneath: Sourced::chosen(true),
        stalled: Sourced::chosen(true),
    };

    /// The same table, run on another title that has not read its own.
    pub const fn inherited(from: &'static str) -> Self {
        Self {
            reset_zone: Sourced::inherited(true, from),
            airborne: Sourced::inherited(true, from),
            distance: Sourced::inherited(true, from),
            cage: Sourced::inherited(true, from),
            beneath: Sourced::chosen(true),
            stalled: Sourced::chosen(true),
        }
    }
}

/// How long a craft may stay in the air, and far from its line, before it is put back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResetClocks {
    /// Seconds without a hover contact.
    pub airborne_seconds: f32,
    /// How far from its located spline sample a craft may be, in units.
    pub distance_units: f32,
    /// How many ticks beyond [`Self::distance_units`] put it back.
    pub distance_ticks: u32,
    /// The seconds in the air before the distance can put a craft back at all, or `None` where
    /// it does so on the ground too.
    pub distance_waits_for: Option<f32>,
    /// The seconds in the air after which a craft upside down over its road is put back, or
    /// `None` where being upside down is no reason.
    pub upside_down_after: Option<f32>,
}

impl ResetClocks {
    /// Pulse's, and HD/Fury's (`0x000ec1e0`, `0x000eb244`).
    pub const PULSE: Self = Self {
        airborne_seconds: 4.0,
        distance_units: 200.0,
        distance_ticks: 30,
        distance_waits_for: None,
        upside_down_after: None,
    };

    /// The HD and Fury events of 2048 (`0x811c10e8`) and of Omega (`0x01305c48`, `0x01305cb6`).
    pub const HD_EVENTS: Self = Self {
        distance_units: 300.0,
        distance_ticks: 42,
        ..Self::PULSE
    };

    /// 2048's own events (`0x812cb6b0`), and Omega's 2048 ones (`0x017b2468`).
    pub const OWN_2048: Self = Self {
        airborne_seconds: 8.0,
        distance_units: 200.0,
        distance_ticks: 120,
        distance_waits_for: Some(2.0),
        upside_down_after: Some(2.0),
    };
}

/// A title's [`ResetClocks`], by circuit.
///
/// The original ties them to the class of craft the race's mode builds. That every craft on a
/// circuit runs the circuit's is this project's, for the races the original never mixes
/// (`docs/gameplay/leaving-the-track.md`, "The circuit decides").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircuitClocks {
    /// On every circuit [`Self::by_circuit`] does not name.
    pub clocks: Sourced<ResetClocks>,
    /// The leading part of a circuit's track path (either slash, any case), and the clocks there.
    pub by_circuit: &'static [(&'static str, Sourced<ResetClocks>)],
}

impl CircuitClocks {
    /// One set of clocks on every circuit.
    pub const fn everywhere(clocks: Sourced<ResetClocks>) -> Self {
        Self {
            clocks,
            by_circuit: &[],
        }
    }

    /// The clocks every craft on `circuit` runs.
    #[must_use]
    pub fn on(&self, circuit: &str) -> ResetClocks {
        let norm = |s: &str| s.replace('/', "\\").to_ascii_lowercase();
        let circuit = norm(circuit);
        self.by_circuit
            .iter()
            .find(|(prefix, _)| circuit.starts_with(&norm(prefix)))
            .map_or(self.clocks, |(_, clocks)| *clocks)
            .value
    }
}
