//! The bytes of a server state: 32-bit words, each in as few bytes as it needs.
//!
//! Most of a craft is at rest (timers at zero, latches down, no lap yet), so each word is
//! written behind a two-bit tag naming which of its bytes follow, four tags to a byte.

/// Why a state was refused. A state comes from another machine, so every value is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateError {
    /// The bytes ended before the state did, or went on after it.
    Length,
    /// A number outside what a race can hold, by the field's kind.
    Range(&'static str),
    /// The state is of another tick or another field of craft than this race's.
    OtherRace,
}

impl std::fmt::Display for StateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Length => f.write_str("a server state of the wrong length"),
            Self::Range(what) => write!(f, "a server state with an impossible {what}"),
            Self::OtherRace => f.write_str("a server state of another race or tick"),
        }
    }
}

impl std::error::Error for StateError {}

/// The largest magnitude any number of a race may have: past every circuit's extent, speed and
/// timer, and small enough that arithmetic on it stays finite.
const LARGEST: f32 = 1.0e6;

/// The word is zero, and no byte follows.
const ZERO: u8 = 0;
/// The word's low byte follows: a count, a flag, a slot.
const LOW: u8 = 1;
/// The word's high half follows: a float with a short fraction.
const HIGH: u8 = 2;
/// All four bytes follow.
const WHOLE: u8 = 3;

/// Writes words.
#[derive(Debug, Default)]
pub struct Out {
    bytes: Vec<u8>,
    /// Where the open tag byte is, and how many of its tags are used.
    tags: (usize, u8),
}

impl Out {
    pub fn word(&mut self, word: u32) {
        if self.bytes.is_empty() || self.tags.1 == 4 {
            self.tags = (self.bytes.len(), 0);
            self.bytes.push(0);
        }
        let [a, b, c, d] = word.to_le_bytes();
        let tag = match word {
            0 => ZERO,
            1..=0xff => LOW,
            _ if a == 0 && b == 0 => HIGH,
            _ => WHOLE,
        };
        self.bytes[self.tags.0] |= tag << (2 * self.tags.1);
        self.tags.1 += 1;
        match tag {
            ZERO => {}
            LOW => self.bytes.push(a),
            HIGH => self.bytes.extend([c, d]),
            _ => self.bytes.extend([a, b, c, d]),
        }
    }

    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }
}

/// Reads what [`Out`] wrote, refusing whatever a race cannot hold.
#[derive(Debug)]
pub struct In<'a> {
    bytes: &'a [u8],
    tags: (u8, u8),
}

impl<'a> In<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            tags: (0, 4),
        }
    }

    fn byte(&mut self) -> Result<u8, StateError> {
        let (first, rest) = self.bytes.split_first().ok_or(StateError::Length)?;
        self.bytes = rest;
        Ok(*first)
    }

    pub fn word(&mut self) -> Result<u32, StateError> {
        if self.tags.1 == 4 {
            self.tags = (self.byte()?, 0);
        }
        let tag = self.tags.0 >> (2 * self.tags.1) & 3;
        self.tags.1 += 1;
        let mut word = [0; 4];
        match tag {
            ZERO => {}
            LOW => word[0] = self.byte()?,
            HIGH => {
                word[2] = self.byte()?;
                word[3] = self.byte()?;
            }
            _ => {
                for byte in &mut word {
                    *byte = self.byte()?;
                }
            }
        }
        Ok(u32::from_le_bytes(word))
    }

    /// A number a race can hold.
    pub fn float(&mut self) -> Result<f32, StateError> {
        let value = f32::from_bits(self.word()?);
        if value.is_finite() && value.abs() <= LARGEST {
            Ok(value)
        } else {
            Err(StateError::Range("number"))
        }
    }

    /// The seconds left on a shot or a charge: a number a race can hold, or infinity for a
    /// charge with no fuse.
    pub fn fuse(&mut self) -> Result<f32, StateError> {
        let value = f32::from_bits(self.word()?);
        if value == f32::INFINITY || (value.is_finite() && value.abs() <= LARGEST) {
            Ok(value)
        } else {
            Err(StateError::Range("fuse"))
        }
    }

    /// A whole number below `end`.
    pub fn below(&mut self, end: usize, what: &'static str) -> Result<usize, StateError> {
        usize::try_from(self.word()?)
            .ok()
            .filter(|&at| at < end)
            .ok_or(StateError::Range(what))
    }

    /// Nothing may follow a state.
    pub fn finish(self) -> Result<(), StateError> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(StateError::Length)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_word_comes_back_and_a_resting_one_costs_a_quarter_byte() {
        let words = [
            0,
            1,
            0xff,
            0x100,
            1.0f32.to_bits(),
            0.1f32.to_bits(),
            u32::MAX,
            0,
            0,
        ];
        let mut out = Out::default();
        for word in words {
            out.word(word);
        }
        let bytes = out.finish();
        let mut read = In::new(&bytes);
        for word in words {
            assert_eq!(read.word(), Ok(word));
        }
        assert_eq!(read.finish(), Ok(()));
        let mut resting = Out::default();
        (0..40).for_each(|_| resting.word(0));
        assert_eq!(resting.finish().len(), 10);
    }

    #[test]
    fn what_no_race_can_hold_is_refused() {
        for value in [f32::NAN, f32::INFINITY, 2.0e6, -2.0e6] {
            let mut out = Out::default();
            out.word(value.to_bits());
            let bytes = out.finish();
            assert!(In::new(&bytes).float().is_err(), "{value}");
        }
        assert_eq!(In::new(&[]).word(), Err(StateError::Length));
        assert_eq!(In::new(&[WHOLE, 1, 2]).word(), Err(StateError::Length));
    }
}
