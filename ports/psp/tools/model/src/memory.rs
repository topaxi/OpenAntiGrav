//! The memory a program sees: main memory, video memory and the scratchpad.

pub const MAIN: u32 = 0x0800_0000;
pub const VIDEO: u32 = 0x0400_0000;
pub const VIDEO_SIZE: u32 = 2 << 20;
/// Where a program is loaded.
pub const BASE: u32 = 0x0880_4000;
/// Where the PSP-3000's memory for a program ends here.
pub const TOP: u32 = 0x0bff_0000;
const MAIN_SIZE: u32 = 64 << 20;
const PAD: u32 = 0x0001_0000;
const PAD_SIZE: u32 = 0x4000;

pub struct Memory {
    main: Vec<u8>,
    video: Vec<u8>,
    pad: Vec<u8>,
}

/// Whether an access to `address` goes through the data cache.
pub fn cached(address: u32) -> bool {
    address & 0x4000_0000 == 0 && address & 0x1fff_ffff >= MAIN
}

pub fn scratchpad(address: u32) -> bool {
    address & 0x1fff_ffff < PAD + PAD_SIZE
}

impl Memory {
    pub fn new() -> Self {
        Self {
            main: vec![0; MAIN_SIZE as usize],
            video: vec![0; VIDEO_SIZE as usize],
            pad: vec![0; PAD_SIZE as usize],
        }
    }

    #[inline(always)]
    pub fn at(&mut self, address: u32, size: usize) -> &mut [u8] {
        let address = address & 0x1fff_ffff;
        let (part, from) = if address >= MAIN {
            (&mut self.main, MAIN)
        } else if address >= VIDEO {
            (&mut self.video, VIDEO)
        } else {
            (&mut self.pad, PAD)
        };
        let at = address.wrapping_sub(from) as usize;
        match part.get_mut(at..at + size) {
            Some(bytes) => bytes,
            None => outside(address),
        }
    }

    pub fn word(&mut self, address: u32) -> u32 {
        u32::from_le_bytes(self.at(address, 4).try_into().unwrap())
    }

    pub fn set_word(&mut self, address: u32, value: u32) {
        self.at(address, 4).copy_from_slice(&value.to_le_bytes());
    }

    pub fn string(&mut self, address: u32) -> String {
        let bytes: Vec<u8> = (address..)
            .map(|a| self.at(a, 1)[0])
            .take_while(|b| *b != 0)
            .collect();
        String::from_utf8_lossy(&bytes).into()
    }
}

#[cold]
#[inline(never)]
fn outside(address: u32) -> ! {
    panic!("the program used address {address:08x}, where it has no memory")
}
