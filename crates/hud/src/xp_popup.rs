//! 2048's in-race `+N` XP line (`AwardXP`) and the `XP` value it feeds
//! (`docs/ghidra/functions/vita-2048-eu-v104/race-hud-selection.md`, "The `+N` line").
//!
//! `Hud_UpdateXpLines` (`0x8119451c`) and the push that feeds it
//! (`Hud_QueueXpLine`, `0x81196280`): each award is queued with its group's
//! name, the line `"%s +%d"` rises from its authored place to the foot of the
//! `XP` value, and only on arriving does the value take the race's tally and
//! swell once. The queue has eight slots but a push only ever tries the one
//! being shown and the next, so a third award while two wait is dropped from
//! the screen (never from the tally).
//!
//! Display only: nothing here is read by the simulation.

use std::f32::consts::{FRAC_PI_2, PI};

use oag_ui::language::StringTable;

use crate::{Layout, Readout};

/// Slots in the original's ring.
const SLOTS: usize = 8;
/// The line's rise, layout units a second.
const RISE_PER_SECOND: f32 = 50.0;
/// The value starts to swell once the line is within this share of the rise of arriving.
const PULSE_AT_REMAINING: f32 = 0.25;
/// The swell's phase rates, radians a second, before and after its peak.
const PULSE_RISE_RATE: f32 = 6.0;
const PULSE_FALL_RATE: f32 = 10.0;

/// One queued line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The string id of the award's group (`AWARD_GROUP_AGILITY` and so on).
    pub group: String,
    /// What it paid.
    pub xp: u32,
}

/// The queue and the line's motion.
#[derive(Debug, Clone, Default)]
pub struct Popup {
    ring: [Option<Line>; SLOTS],
    read: usize,
    /// Whether `AwardXP` is shown.
    visible: bool,
    /// How far the shown line has risen.
    risen: f32,
    pulsing: bool,
    phase: f32,
    /// The tally as of the last arrival: what `RaceXP` prints.
    total: u32,
}

/// What a frame draws of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    /// The line shown, if any.
    pub line: Option<Line>,
    /// How far it has risen from its authored `y`, layout units.
    pub rise: f32,
    /// What the swell multiplies the `XP` value's scale by; `0.0` (the default) is no swell.
    pub swell: f32,
}

impl Popup {
    /// Queues `line`. The rise restarts and the line is shown even when the queue has no room
    /// for it.
    pub fn push(&mut self, line: Line) {
        self.visible = true;
        self.risen = 0.0;
        let next = (self.read + 1) % SLOTS;
        if self.ring[self.read].is_none() {
            self.ring[self.read] = Some(line);
        } else if self.ring[next].is_none() {
            self.ring[next] = Some(line);
        }
    }

    /// One frame of `dt` seconds: `earned` is the race's tally, `travel` the rise to the foot
    /// of the `XP` value ([`travel`]).
    pub fn advance(&mut self, dt: f32, earned: u32, travel: f32) {
        // A tally wound back (a rewind) takes the value with it.
        self.total = self.total.min(earned);
        if self.visible {
            self.risen = (self.risen + dt * RISE_PER_SECOND).min(travel);
            if self.risen >= travel * (1.0 - PULSE_AT_REMAINING) {
                if !self.pulsing {
                    self.phase = 0.0;
                }
                self.pulsing = true;
            }
            if self.risen >= travel {
                self.total = earned;
                self.ring[self.read] = None;
                self.read = (self.read + 1) % SLOTS;
                if self.ring[self.read].is_some() {
                    self.risen = 0.0;
                } else {
                    self.visible = false;
                }
            }
        }
        if self.pulsing {
            let rate = if self.phase > FRAC_PI_2 {
                PULSE_FALL_RATE
            } else {
                PULSE_RISE_RATE
            };
            self.phase += dt * rate;
            self.pulsing = self.phase <= PI;
        }
    }

    /// The tally as the `XP` value prints it.
    #[must_use]
    pub fn total(&self) -> u32 {
        self.total
    }

    /// This frame's line and swell.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            line: self.ring[self.read].clone().filter(|_| self.visible),
            rise: self.risen,
            swell: if self.pulsing {
                1.0 + self.phase.sin()
            } else {
                0.0
            },
        }
    }
}

/// The rise from `AwardXP`'s authored `y` to half the `XP` value's height below its own, or
/// `None` where the layout authors no such pair. `line_height` is the HUD font's.
#[must_use]
pub fn travel(layout: &Layout, line_height: f32) -> Option<f32> {
    let value = layout.label("RaceXP")?;
    let award = layout.label("AwardXP")?;
    let travel = award.y - value.y - line_height * value.scale * 0.5;
    (travel > 0.0).then_some(travel)
}

/// `AwardXP`'s text, `"%s +%d"` of the group's localised name.
pub(crate) fn text(readout: &Readout, strings: &StringTable) -> Option<String> {
    let line = readout.xp_popup.line.as_ref()?;
    let group = strings.get(&line.group).unwrap_or_default();
    Some(format!("{group} +{}", line.xp))
}

/// The swell on the `XP` value's scale.
pub(crate) fn scale(readout: &Readout, name: &str) -> Option<f32> {
    (name == "RaceXP" && readout.xp_popup.swell > 0.0).then_some(readout.xp_popup.swell)
}

/// How far up from its authored place `name` is drawn.
pub(crate) fn rise(readout: &Readout, name: &str) -> f32 {
    if name == "AwardXP" {
        readout.xp_popup.rise
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
