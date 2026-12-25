//! A few lines of figures written over the finished frame. A stand-in: the engine's own HUD
//! is not here yet.

use psp::sys;

/// The buffer row, in pixels.
const STRIDE: usize = 512;

/// `text` at (`x`, `y`) with a shadow, into the 16-bit buffer `buffer` bytes into video
/// memory. The GE must be idle.
pub fn text(buffer: usize, x: usize, y: usize, colour: u16, text: &str) {
    for (at, byte) in text.bytes().enumerate() {
        glyph(buffer, x + at * 8 + 1, y + 1, 0, byte);
        glyph(buffer, x + at * 8, y, colour, byte);
    }
}

fn glyph(buffer: usize, x: usize, y: usize, colour: u16, byte: u8) {
    if x + 8 > 480 || y + 8 > 272 {
        return;
    }
    for row in 0..8 {
        let bits = psp::debug::MSX_FONT[usize::from(byte) * 8 + row];
        for column in 0..8 {
            if bits & (0x80 >> column) != 0 {
                // SAFETY: inside the buffer, past the data cache.
                unsafe {
                    let pixels = sys::sceGeEdramGetAddr().add(buffer) as usize | 0x4000_0000;
                    *((pixels as *mut u16).add((y + row) * STRIDE + x + column)) = colour;
                }
            }
        }
    }
}
