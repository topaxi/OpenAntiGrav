//! Values of a [`Readout`](crate::Readout) that change on nearly every tick, which note that
//! they were read.
//!
//! [`crate::kept`] keeps a widget's draws from one picture to the next. What a widget looked at
//! is not written down anywhere: a [`Live`] value can only be had through [`Live::get`], which
//! leaves a mark, so a widget that starts to read one is laid out anew without anybody saying so.
//! A copy or a comparison of the value itself counts as a read too.

use std::cell::Cell;

use super::Readout;

/// A value that notes when it is read.
#[derive(Default)]
pub struct Live<T> {
    value: T,
    read: Cell<bool>,
}

impl<T> Live<T> {
    /// `value`, unread.
    pub const fn new(value: T) -> Self {
        Self {
            value,
            read: Cell::new(false),
        }
    }

    fn noted(&self) -> &T {
        self.read.set(true);
        &self.value
    }

    /// Whether it was read since the last call.
    fn take_read(&self) -> bool {
        self.read.replace(false)
    }
}

impl<T: Copy> Live<T> {
    /// The value, noted as read.
    pub fn get(&self) -> T {
        *self.noted()
    }
}

impl<T: Copy + PartialEq> Live<T> {
    /// Takes `other`'s value, and whether it was another one. No read of either.
    fn follow(&mut self, other: &Self) -> bool {
        let changed = self.value != other.value;
        self.value = other.value;
        changed
    }
}

impl<T> From<T> for Live<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T: Clone> Clone for Live<T> {
    fn clone(&self) -> Self {
        Self::new(self.noted().clone())
    }
}

impl<T: PartialEq> PartialEq for Live<T> {
    fn eq(&self, other: &Self) -> bool {
        self.noted() == other.noted()
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for Live<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.noted().fmt(f)
    }
}

/// Which of a [`Readout`]'s live values are meant, a bit for each.
pub(crate) type Fields = u8;

/// The live values of [`Readout`]. One that is missing here is never followed, so a readout in
/// which it changed is another readout, and all of it is laid out anew.
macro_rules! live_fields {
    ($($field:ident = $bit:literal),* $(,)?) => {
        impl Readout {
            /// The live values read since the last call.
            pub(crate) fn take_reads(&self) -> Fields {
                0 $(| Fields::from(self.$field.take_read()) << $bit)*
            }

            /// Takes the live values of `now`, and says which of them are others.
            pub(crate) fn follow(&mut self, now: &Self) -> Fields {
                0 $(| Fields::from(self.$field.follow(&now.$field)) << $bit)*
            }
        }
    };
}

live_fields! {
    speed_kmh = 0,
    race_ticks = 1,
    lap_ticks = 2,
    steer_lean_follower = 3,
    radar_blips = 4,
    proximity_craft = 5,
    shield_blink_phase = 6,
    shield_blink_phase_whole = 7,
}
