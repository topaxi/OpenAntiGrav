//! One of the processor's two caches: 16 KB, 128 sets of two lines of 64 bytes, the line used
//! longer ago goes first.

pub const LINE: u32 = 64;
pub const SETS: usize = 128;

pub struct Access {
    pub hit: bool,
    /// A changed line had to go to memory to make room.
    pub wrote_back: bool,
}

pub struct Cache {
    lines: [[Option<u32>; 2]; SETS],
    oldest: [u8; SETS],
    changed: [[bool; 2]; SETS],
}

impl Cache {
    pub fn new() -> Self {
        Self {
            lines: [[None; 2]; SETS],
            oldest: [0; SETS],
            changed: [[false; 2]; SETS],
        }
    }

    #[inline(always)]
    pub fn access(&mut self, address: u32, write: bool) -> Access {
        let line = address / LINE;
        let set = line as usize % SETS;
        for way in 0..2 {
            if self.lines[set][way] == Some(line) {
                self.oldest[set] = 1 - way as u8;
                self.changed[set][way] |= write;
                return Access {
                    hit: true,
                    wrote_back: false,
                };
            }
        }
        let way = usize::from(self.oldest[set]);
        let wrote_back = self.lines[set][way].is_some() && self.changed[set][way];
        self.lines[set][way] = Some(line);
        self.changed[set][way] = write;
        self.oldest[set] = 1 - way as u8;
        Access {
            hit: false,
            wrote_back,
        }
    }

    /// Writes every changed line back; how many there were.
    pub fn write_back_all(&mut self) -> usize {
        let count = self.changed.iter().flatten().filter(|c| **c).count();
        self.changed = [[false; 2]; SETS];
        count
    }

    pub fn write_back(&mut self, address: u32) {
        let line = address / LINE;
        let set = line as usize % SETS;
        for way in 0..2 {
            if self.lines[set][way] == Some(line) {
                self.changed[set][way] = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAY: u32 = LINE * SETS as u32;

    #[test]
    fn two_lines_share_a_set_and_the_third_pushes_out_the_older() {
        let mut cache = Cache::new();
        assert!(!cache.access(0, false).hit);
        assert!(!cache.access(WAY, false).hit);
        assert!(cache.access(LINE - 1, false).hit);
        assert!(!cache.access(2 * WAY, false).hit);
        assert!(cache.access(0, false).hit);
        assert!(!cache.access(WAY, false).hit);
    }

    #[test]
    fn only_a_changed_line_is_written_back() {
        let mut cache = Cache::new();
        cache.access(0, true);
        cache.access(WAY, false);
        assert!(cache.access(2 * WAY, false).wrote_back);
        assert!(!cache.access(3 * WAY, false).wrote_back);
        cache.access(0, true);
        cache.write_back(0);
        assert_eq!(cache.write_back_all(), 0);
    }
}
