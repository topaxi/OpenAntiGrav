//! What of a race's textures lies in video memory. The chip reads the others over the bus the
//! processor needs.

use alloc::string::String;

use crate::gu;

/// Kept free at the top, below the gantry's card, for the moving adverts.
const ADVERTS: usize = 256 * 1024;

/// The room between the picture's buffers and the gantry's card, filled anew by each race.
pub struct Room {
    at: usize,
    end: usize,
}

impl Room {
    /// All of it. The GE has to be idle, and what lay in it is no longer drawn before it is
    /// placed again.
    pub fn new() -> Self {
        Self {
            at: gu::TEXTURES_AT,
            end: gu::video_bytes().saturating_sub(gu::CARD_BYTES + ADVERTS),
        }
    }

    /// Takes nothing more, if `now`.
    pub fn close(&mut self, now: bool) {
        if now {
            self.end = self.at;
        }
    }

    /// Bytes still free.
    pub fn left(&self) -> usize {
        self.end.saturating_sub(self.at)
    }

    /// A copy of `bytes`, on sixteen bytes, where the chip reads it, or `None` where it does not
    /// fit.
    pub fn put(&mut self, bytes: &[u8]) -> Option<*const u8> {
        let room = bytes.len().next_multiple_of(16);
        if room > self.left() {
            return None;
        }
        let to = gu::video_address(self.at);
        self.at += room;
        // SAFETY: inside video memory, past the buffers and what was put before, and below the
        // card; the second address bypasses the data cache.
        unsafe {
            core::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                (to | 0x4000_0000) as *mut u8,
                bytes.len(),
            );
        }
        Some(to as *const u8)
    }
}

/// Bytes put and bytes asked for, for the report.
#[derive(Default, Clone, Copy)]
pub struct Put {
    pub placed: usize,
    pub of: usize,
}

impl Put {
    pub fn add(&mut self, bytes: usize, placed: bool) {
        self.of += bytes;
        self.placed += if placed { bytes } else { 0 };
    }

    pub fn say(self, what: &str) -> String {
        alloc::format!("{what} {} of {} B", self.placed, self.of)
    }
}
