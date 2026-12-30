//! Figures that leave the console by themselves: each line goes to the PC that sent the
//! program (`3dslink -s`, over `stderr`; the address is the launcher's, none is built in)
//! and into `sdmc:/oag-n3ds/log.txt`. With nobody listening the program runs as before.

use std::io::Write;
use std::thread::JoinHandle;

use ctru::services::soc::Soc;
use n3ds_drive::report;

unsafe extern "C" {
    /// The address `libctru` connects to, as the launcher passed it (`3ds/3dslink.h`).
    static mut __3dslink_host: u32;
}

const FOLDER: &str = "sdmc:/oag-n3ds";
const LOG: &str = "sdmc:/oag-n3ds/log.txt";
/// The first and last lines that wait for the card. A race writes nothing, so these bound what it
/// holds: a line is under 250 bytes, a race of three laps two a second.
const FIRST_WAITING: usize = 100;
const LAST_WAITING: usize = 500;

pub struct Link {
    /// What `stderr` wrote to before the socket took its place.
    stderr: libc::c_int,
    /// Held so the sockets stay open.
    _soc: Option<Soc>,
    connected: bool,
    /// Lines not yet on the card.
    unwritten: Vec<String>,
    /// How many of those were dropped from the middle.
    left_out: usize,
    /// The write under way. A card write takes longer than a frame may, so it has a thread.
    writing: Option<JoinHandle<()>>,
}

impl Link {
    pub fn open() -> Self {
        let mut soc = Soc::new().ok();
        // SAFETY: duplicates a descriptor the C library opened.
        let stderr = unsafe { libc::dup(libc::STDERR_FILENO) };
        // A test file names a listener where no `3dslink` sent the program.
        if let Some(address) = n3ds_drive::words::ROMFS.read("host")
            && let Ok(address) = address.trim().parse::<std::net::Ipv4Addr>()
        {
            // SAFETY: written before `libctru` reads it, on the only thread.
            unsafe { __3dslink_host = u32::from_ne_bytes(address.octets()) };
        }
        let connected = soc
            .as_mut()
            .is_some_and(|soc| soc.redirect_to_3dslink(false, true).is_ok());
        Self {
            stderr,
            _soc: soc,
            connected,
            unwritten: Vec::new(),
            left_out: 0,
            writing: None,
        }
    }

    pub fn connected(&self) -> bool {
        self.connected
    }

    pub fn line(&mut self, line: &str) {
        self.send(line);
        self.unwritten.push(line.to_owned());
        report::keep(
            &mut self.unwritten,
            &mut self.left_out,
            FIRST_WAITING,
            LAST_WAITING,
        );
    }

    /// To the PC only.
    fn send(&self, line: &str) {
        if self.connected {
            let _ = writeln!(std::io::stderr(), "{line}");
        }
    }

    /// Appends what is not yet on the card, without waiting for it. A write still under way
    /// keeps the lines for the next call.
    pub fn save(&mut self) {
        let busy = self.writing.as_ref().is_some_and(|w| !w.is_finished());
        if busy || self.unwritten.is_empty() {
            return;
        }
        let lines = self.take();
        self.writing = std::thread::Builder::new()
            .spawn(move || append(&lines))
            .ok();
    }

    /// [`Self::save`], and waits until it is on the card. For the end of the program.
    pub fn close(&mut self) {
        if let Some(writing) = self.writing.take() {
            let _ = writing.join();
        }
        if !self.unwritten.is_empty() {
            append(&self.take());
        }
    }

    /// The waiting lines as one text.
    fn take(&mut self) -> String {
        self.left_out = 0;
        let mut text = std::mem::take(&mut self.unwritten).join("\n");
        text.push('\n');
        text
    }

    /// Saves both screens as `shot-N.bmp` in our folder, and sends the same file as base64
    /// between `SHOT N` lines.
    pub fn shot(&mut self) {
        self.shot_of(ctru_sys::GFX_LEFT);
    }

    /// A picture asked for with a button: the right eye's top screen where `right` asks for
    /// it and both eyes are shown.
    pub fn shot_for(&mut self, right: bool, both: bool) {
        self.shot_of(if right && both {
            ctru_sys::GFX_RIGHT
        } else {
            ctru_sys::GFX_LEFT
        });
    }

    /// [`Self::shot`] with one eye's top screen.
    pub fn shot_of(&mut self, side: ctru_sys::gfx3dSide_t) {
        let picture = bmp(side);
        let number = (0..1000)
            .find(|n| std::fs::metadata(format!("{FOLDER}/shot-{n}.bmp")).is_err())
            .unwrap_or(999);
        let saved = std::fs::write(format!("{FOLDER}/shot-{number}.bmp"), &picture).is_ok();
        if self.connected {
            self.send(&format!("SHOT {number} BEGIN"));
            for chunk in picture.chunks(3 * 1024) {
                self.send(&base64(chunk));
            }
            self.send(&format!("SHOT {number} END"));
        }
        self.line(&format!("shot {number} saved {saved}"));
    }
}

/// `stderr` is given back before [`Soc`] goes: the C library closes it at exit, and with
/// the socket service gone by then, closing a socket is a data abort.
impl Drop for Link {
    fn drop(&mut self) {
        self.close();
        let _ = std::io::stderr().flush();
        // SAFETY: `self.stderr` is the duplicate made in `open`.
        unsafe {
            if self.stderr < 0 {
                libc::close(libc::STDERR_FILENO);
            } else {
                libc::dup2(self.stderr, libc::STDERR_FILENO);
                libc::close(self.stderr);
            }
        }
    }
}

fn append(lines: &str) {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(LOG);
    if let Ok(mut file) = file {
        let _ = file.write_all(lines.as_bytes());
    }
}

/// Both screens, the top one above the bottom one, as a 24 bit BMP of 400 by 480.
fn bmp(side: ctru_sys::gfx3dSide_t) -> Vec<u8> {
    const WIDE: usize = 400;
    const HIGH: usize = 480;
    let size = 54 + WIDE * HIGH * 3;
    let mut out = vec![0; size];
    out[..2].copy_from_slice(b"BM");
    for (at, value) in [
        (2, size),
        (10, 54),
        (14, 40),
        (18, WIDE),
        (22, HIGH),
        (34, size - 54),
    ] {
        out[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
    }
    out[26] = 1;
    out[28] = 24;
    let mut set = |x: usize, y: usize, bgr: [u8; 3]| {
        // A BMP's rows run from the bottom.
        let at = 54 + ((HIGH - 1 - y) * WIDE + x) * 3;
        out[at..at + 3].copy_from_slice(&bgr);
    };
    // Each framebuffer is turned: columns of 240 from the bottom up. The top screen's is
    // BGR8, the text console's RGB565.
    // SAFETY: the screens are open and each framebuffer is its screen's size in its format.
    unsafe {
        let (mut height, mut width) = (0, 0);
        let top = ctru_sys::gfxGetFramebuffer(
            ctru_sys::GFX_TOP,
            side,
            &mut height,
            &mut width,
        );
        let top = std::slice::from_raw_parts(top, 400 * 240 * 3);
        let bottom = ctru_sys::gfxGetFramebuffer(
            ctru_sys::GFX_BOTTOM,
            ctru_sys::GFX_LEFT,
            &mut height,
            &mut width,
        );
        let bottom = std::slice::from_raw_parts(bottom.cast::<u16>(), 320 * 240);
        for x in 0..400 {
            for y in 0..240 {
                let at = (x * 240 + (239 - y)) * 3;
                set(x, y, [top[at], top[at + 1], top[at + 2]]);
            }
        }
        for x in 0..320 {
            for y in 0..240 {
                let pixel = bottom[x * 240 + (239 - y)];
                let part = |shift: u16, bits: u16| {
                    ((u32::from(pixel >> shift) & ((1 << bits) - 1)) * 255 / ((1 << bits) - 1))
                        as u8
                };
                set(x + 40, y + 240, [part(0, 5), part(5, 6), part(11, 5)]);
            }
        }
    }
    out
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut word = [0; 3];
        word[..chunk.len()].copy_from_slice(chunk);
        let word = u32::from_be_bytes([0, word[0], word[1], word[2]]);
        for digit in 0..4 {
            out.push(if digit <= chunk.len() {
                char::from(DIGITS[(word >> (18 - 6 * digit)) as usize & 63])
            } else {
                '='
            });
        }
    }
    out
}
