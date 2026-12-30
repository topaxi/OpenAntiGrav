//! Words straight onto the screen, for before and after the race and for a panic, in the
//! engine's built-in glyphs. It takes the display over; a frame of the GE's takes it back.
//!
//! The `psp` crate's own debug print draws in a font whose origin nothing states, so nothing
//! here calls it (`docs/tools/licences.md`, "The programs' own pictures").

use std::cell::UnsafeCell;
use std::fmt::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use psp::sys::{self, DisplayMode, DisplayPixelFormat, DisplaySetBufSync};

const WIDTH: usize = 480;
const HEIGHT: usize = 272;
/// Pixels from one row of the framebuffer to the next.
const STRIDE: usize = 512;
/// A glyph's cell, both ways.
const CELL: usize = 8;
const COLUMNS: usize = WIDTH / CELL;
const ROWS: usize = HEIGHT / CELL;
const WHITE: u32 = 0xffff_ffff;

/// The last [`ROWS`] lines said, held without the heap so a failed allocation can still be told.
struct Lines {
    text: [[u8; COLUMNS]; ROWS],
    row: usize,
    column: usize,
    /// A newline not yet taken, so a full screen keeps its last line.
    broken: bool,
}

/// [`Lines`] behind a flag and not a `Mutex`: saying a line allocates nothing, the first one
/// included.
struct Screen {
    busy: AtomicBool,
    lines: UnsafeCell<Lines>,
}

// SAFETY: `lines` is touched only by the thread that set `busy`.
unsafe impl Sync for Screen {}

static SCREEN: Screen = Screen {
    busy: AtomicBool::new(false),
    lines: UnsafeCell::new(Lines {
        text: [[b' '; COLUMNS]; ROWS],
        row: 0,
        column: 0,
        broken: false,
    }),
};

impl Lines {
    fn next_line(&mut self) {
        self.column = 0;
        if self.row + 1 < ROWS {
            self.row += 1;
        } else {
            self.text.copy_within(1.., 0);
            self.text[ROWS - 1] = [b' '; COLUMNS];
        }
    }

    #[inline(never)]
    fn draw(&self) {
        // SAFETY: the GE's own memory, through the address that bypasses the cache; every
        // write stays inside the `STRIDE` by `HEIGHT` picture.
        unsafe {
            let picture = (0x4000_0000 | sys::sceGeEdramGetAddr() as u32) as *mut u32;
            sys::sceDisplaySetMode(DisplayMode::Lcd, WIDTH, HEIGHT);
            sys::sceDisplaySetFrameBuf(
                picture as *const u8,
                STRIDE,
                DisplayPixelFormat::Psm8888,
                DisplaySetBufSync::NextFrame,
            );
            for at in 0..STRIDE * HEIGHT {
                picture.add(at).write_volatile(0);
            }
            for (line, text) in self.text.iter().enumerate() {
                for (column, &ch) in text.iter().enumerate() {
                    for (y, dots) in oag_ui::font::built_in_rows(char::from(ch))
                        .into_iter()
                        .enumerate()
                    {
                        for x in 0..5 {
                            if dots & (0x10 >> x) != 0 {
                                let at = (line * CELL + y) * STRIDE + column * CELL + 1 + x;
                                picture.add(at).write_volatile(WHITE);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Write for Lines {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for ch in text.chars() {
            if std::mem::take(&mut self.broken) {
                self.next_line();
            }
            if ch == '\n' {
                self.broken = true;
                continue;
            }
            if self.column == COLUMNS {
                self.next_line();
            }
            // The built-in set is ASCII; anything else shows as `?`.
            self.text[self.row][self.column] = u8::try_from(ch).unwrap_or(b'?');
            self.column += 1;
        }
        Ok(())
    }
}

/// The 256 glyphs as 8x8 cells, a byte a row with the leftmost column at bit 7: the built-in
/// set one column in, its eighth row blank. Out of line, as the race's functions are near a
/// branch's reach.
#[inline(never)]
pub fn cells() -> Vec<u8> {
    let mut cells = vec![0_u8; 256 * CELL];
    for code in b' '..=b'~' {
        let rows = oag_ui::font::built_in_rows(char::from(code));
        for (row, dots) in rows.into_iter().enumerate() {
            cells[usize::from(code) * CELL + row] = dots << 2;
        }
    }
    cells
}

/// Adds `words` to the screen and shows it. Silent while another thread is writing, so a panic
/// inside a print cannot wait for itself.
#[inline(never)]
pub fn print(words: fmt::Arguments<'_>) {
    if SCREEN.busy.swap(true, Ordering::Acquire) {
        return;
    }
    // SAFETY: `busy` was clear, so no other thread is here until it is cleared below.
    let lines = unsafe { &mut *SCREEN.lines.get() };
    let _ = lines.write_fmt(words);
    lines.draw();
    SCREEN.busy.store(false, Ordering::Release);
}

macro_rules! screen_print {
    ($($words:tt)*) => {
        $crate::screen::print(format_args!($($words)*))
    };
}

macro_rules! screen_println {
    ($($words:tt)*) => {{
        screen_print!($($words)*);
        screen_print!("\n");
    }};
}
