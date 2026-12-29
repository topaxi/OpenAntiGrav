//! Which of a pad's analog channels have been read near their rest, and so can be believed.
//!
//! A channel is ignored until one of its readings is near centre (a trigger: near released), so
//! an axis that rests far off from the moment its pad is seen presses no menu direction and
//! steers, brakes and thrusts nothing. "No data" is not a reading: `gilrs` answers `0.0` for an
//! axis that has reported nothing, and trusting that would let the stuck value through when it
//! arrives. See `docs/tools/gamepads.md`, "An axis that rests off centre".

use super::{Reading, larger};
use crate::view::ViewRaw;
use oag_gameplay::triggers::TRIGGER_THRESHOLD;

/// A stick axis is believed once a reading of it is within this of centre. **Chosen, not
/// measured**: an axis inside it presses no menu direction ([`oag_core::repeat::STICK_ENTER`] is
/// past it once deadzoned).
pub const STICK_REST: f32 = 0.5;

/// A trigger is believed once a reading of it is within this of released. **Chosen, not
/// measured**: below it a trigger raises no button.
pub const TRIGGER_REST: f32 = TRIGGER_THRESHOLD;

/// How many ticks in a row a channel is held back before the log says so (three seconds), so one
/// fast push is no warning. **Chosen, not measured.**
const REPORT_AFTER: u16 = 180;

/// One analog channel of a pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Channel {
    LeftX,
    LeftY,
    RightX,
    RightY,
    L2,
    R2,
}

impl Channel {
    /// The name the log gives the channel.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::LeftX => "left stick X",
            Self::LeftY => "left stick Y",
            Self::RightX => "right stick X",
            Self::RightY => "right stick Y",
            Self::L2 => "L2",
            Self::R2 => "R2",
        }
    }

    const fn bit(self) -> u8 {
        1 << self as u8
    }

    const fn rest(self) -> f32 {
        match self {
            Self::LeftX | Self::LeftY | Self::RightX | Self::RightY => STICK_REST,
            Self::L2 | Self::R2 => TRIGGER_REST,
        }
    }
}

/// A channel that has stayed off its rest for [`REPORT_AFTER`], to be reported once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Held {
    pub channel: Channel,
    pub value: f32,
}

/// One pad's analog readings, `None` where the pad has reported nothing yet.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Sample {
    pub left: (Option<f32>, Option<f32>),
    pub right: (Option<f32>, Option<f32>),
    pub l2: Option<f32>,
    pub r2: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
struct Entry<D> {
    id: D,
    trusted: u8,
    /// Ticks in a row each channel has been held back.
    held: [u16; 6],
}

/// The believed channels of every pad.
#[derive(Debug, Clone)]
pub(crate) struct RestGuard<D = gilrs::GamepadId> {
    pads: Vec<Entry<D>>,
}

impl<D> Default for RestGuard<D> {
    fn default() -> Self {
        Self { pads: Vec::new() }
    }
}

impl<D: Copy + PartialEq> RestGuard<D> {
    /// Forgets `id`, for a pad that went away or a new one under its id.
    pub(crate) fn forget(&mut self, id: D) {
        self.pads.retain(|entry| entry.id != id);
    }

    fn entry(&mut self, id: D) -> &mut Entry<D> {
        let at = self.pads.iter().position(|entry| entry.id == id);
        let at = at.unwrap_or_else(|| {
            self.pads.push(Entry {
                id,
                trusted: 0,
                held: [0; 6],
            });
            self.pads.len() - 1
        });
        &mut self.pads[at]
    }

    /// Believes `channel` without waiting: a digital trigger, which cannot rest part way.
    pub(crate) fn trust(&mut self, id: D, channel: Channel) {
        self.entry(id).trusted |= channel.bit();
    }

    /// Takes one reading of `channel`: near its rest it is believed from now on.
    ///
    /// Every report goes through here, not only the value left at the end of a tick, so a push
    /// that passed through the middle within one tick counts on that tick.
    pub(crate) fn observe(&mut self, id: D, channel: Channel, value: f32) {
        if value.abs() <= channel.rest() {
            self.trust(id, channel);
        }
    }

    fn gate(&mut self, id: D, channel: Channel, value: Option<f32>, held: &mut Vec<Held>) -> f32 {
        let Some(value) = value else {
            return 0.0;
        };
        self.observe(id, channel, value);
        let entry = self.entry(id);
        if entry.trusted & channel.bit() != 0 {
            return value;
        }
        let ticks = &mut entry.held[channel as usize];
        *ticks = ticks.saturating_add(1);
        if *ticks == REPORT_AFTER {
            held.push(Held { channel, value });
        }
        0.0
    }

    /// Adds what `id` reads to its slot's `reading` and to the view-side `view`, the channels
    /// not yet believed as zero. Called once a tick. Answers the left stick it contributed and
    /// what the log has to name.
    pub(crate) fn add(
        &mut self,
        id: D,
        sample: Sample,
        reading: &mut Reading,
        view: &mut ViewRaw,
    ) -> ((f32, f32), Vec<Held>) {
        let mut held = Vec::new();
        let left = (
            self.gate(id, Channel::LeftX, sample.left.0, &mut held),
            self.gate(id, Channel::LeftY, sample.left.1, &mut held),
        );
        let right = (
            self.gate(id, Channel::RightX, sample.right.0, &mut held),
            self.gate(id, Channel::RightY, sample.right.1, &mut held),
        );
        let l2 = self.gate(id, Channel::L2, sample.l2, &mut held);
        let r2 = self.gate(id, Channel::R2, sample.r2, &mut held);
        reading.stick_x = larger(reading.stick_x, left.0);
        reading.stick_y = larger(reading.stick_y, left.1);
        reading.throttle = reading.throttle.max(r2);
        reading.brake = reading.brake.max(l2);
        *view = view.merge(ViewRaw {
            right,
            left: (0.0, 0.0),
            l2,
            r2,
        });
        (left, held)
    }
}

#[cfg(test)]
mod tests;
