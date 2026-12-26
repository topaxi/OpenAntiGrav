//! The disc's ATRAC3+ song, streamed from the ISO through the firmware's decoder by a thread of
//! its own (`docs/formats/psp-audio.md`, "Music").
//!
//! Two threads: one reads and decodes into a ring of blocks, one hands the ring to `sceAudio`.
//! They allocate and free nothing, because the port's allocator serves one thread: their
//! buffers are fixed, and the song is a byte range of the image that the main thread looked up.
//! Reads are asynchronous, so a slow card does not stall decoding while the buffer holds data.

use alloc::format;
use alloc::string::String;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};

use oag_audio::mixer::MUSIC_MASTER_TRIM;
use psp::sys;

use crate::report::Report;
use crate::{mask_float_traps, now};

/// The compressed bytes held ahead of the decoder: 5.4 s of the 96 kbit/s songs.
const BUFFER: usize = 64 * 1024;
/// The bytes asked of the card at a time.
const CHUNK: u32 = 16 * 1024;
/// Samples handed to the output at a time; `sceAudio` wants a multiple of 64.
const BLOCK: usize = 1024;
/// The most samples one decode call gives.
const FRAME: usize = 2048;
/// Frames held under which any room is filled: half the buffer's of the songs' 560 bytes each.
const LOW_FRAMES: i32 = (BUFFER / 560 / 2) as i32;
/// Blocks decoded ahead of the output, 370 ms of them.
const RING: usize = 16;
/// The thread that only hands blocks out, just below the effects thread's 16.
const OUTPUT_PRIORITY: i32 = 18;
/// The thread that reads and decodes: ahead of the main thread, which loads a race while the
/// menu's song plays.
const DECODE_PRIORITY: i32 = 20;

#[repr(C, align(64))]
struct Aligned<T>(T);

static mut STREAM: Aligned<[u8; BUFFER]> = Aligned([0; BUFFER]);
static mut DECODE: Aligned<[i16; FRAME * 2]> = Aligned([0; FRAME * 2]);
/// Decoded samples not yet handed out.
static mut HELD: Aligned<[i16; (BLOCK + FRAME) * 2]> = Aligned([0; (BLOCK + FRAME) * 2]);
static mut BLOCKS: [Aligned<[i16; BLOCK * 2]>; RING] = [const { Aligned([0; BLOCK * 2]) }; RING];
/// Blocks ever written to and taken from [`BLOCKS`].
static FILLED: AtomicUsize = AtomicUsize::new(0);
static TAKEN: AtomicUsize = AtomicUsize::new(0);
/// The image's path, ending in a nul, and the song's range in it.
static mut PATH: [u8; 256] = [0; 256];
static mut SONG: (u64, u32) = (0, 0);

static DECODER: AtomicI32 = AtomicI32::new(-1);
static OUTPUT: AtomicI32 = AtomicI32::new(-1);
static STOP: AtomicBool = AtomicBool::new(false);
static VOLUME: AtomicI32 = AtomicI32::new(0);

/// What the thread measured since the program's start.
struct Figures {
    blocks: AtomicU32,
    underruns: AtomicU32,
    loops: AtomicU32,
    errors: AtomicU32,
    last_error: AtomicU32,
    decode_worst_us: AtomicU32,
    card_waits: AtomicU32,
    /// The fewest blocks the output found held, after the first fill.
    fewest: AtomicU32,
}

static FIGURES: Figures = Figures {
    blocks: AtomicU32::new(0),
    underruns: AtomicU32::new(0),
    loops: AtomicU32::new(0),
    errors: AtomicU32::new(0),
    last_error: AtomicU32::new(0),
    decode_worst_us: AtomicU32::new(0),
    card_waits: AtomicU32::new(0),
    fewest: AtomicU32::new(RING as u32),
};

fn failed(code: i32) {
    FIGURES.errors.fetch_add(1, Ordering::Relaxed);
    FIGURES.last_error.store(code as u32, Ordering::Relaxed);
}

/// Looks the menu's song up in the game at `source` and loads the decoder, once a program. The
/// reason there is no music where there is none.
#[inline(never)]
pub(crate) fn open(source: &str) -> Result<String, String> {
    let disc =
        oag_source::title::open_source(source, alloc::vec::Vec::new(), alloc::vec::Vec::new())
            .map_err(|e| format!("{e:#}"))?;
    let name = disc
        .title
        .music
        .and_then(|music| music.front_end)
        .ok_or_else(|| format!("{} names no menu music", disc.title.name))?;
    let (offset, len) = disc
        .archives
        .stored_in_image(name)
        .ok_or_else(|| format!("{name} is not stored as it is"))?;
    drop(disc);
    for module in [sys::Module::AvCodec, sys::Module::AvAtrac3Plus] {
        // SAFETY: loads a module of the firmware; one already loaded refuses, which is fine.
        let code = unsafe { sys::sceUtilityLoadModule(module) };
        // 0x80111102: loaded before.
        if code < 0 && code as u32 != 0x8011_1102 {
            return Err(format!("decoder module {code:#x}"));
        }
    }
    if source.len() >= 256 || DECODER.load(Ordering::Relaxed) >= 0 {
        return Err("no room for the path".into());
    }
    // SAFETY: no thread reads these until `play` starts one.
    unsafe {
        let path = &mut *(&raw mut PATH);
        path.fill(0);
        path[..source.len()].copy_from_slice(source.as_bytes());
        SONG = (offset, u32::try_from(len).map_err(|e| format!("{e}"))?);
    }
    Ok(format!("music: {name}, {len} B at {offset} of the image"))
}

/// Starts the song from its beginning at `percent` of the master volume, unless it plays.
pub(crate) fn play(percent: u32) {
    // SAFETY: no thread writes `SONG`.
    let song = unsafe { SONG };
    let gain = percent.min(100) as f32 / 100.0 * MUSIC_MASTER_TRIM;
    VOLUME.store((gain * 0x8000 as f32) as i32, Ordering::Relaxed);
    if song.1 == 0 || DECODER.load(Ordering::Relaxed) >= 0 {
        return;
    }
    STOP.store(false, Ordering::Relaxed);
    FILLED.store(0, Ordering::Relaxed);
    TAKEN.store(0, Ordering::Relaxed);
    spawn(&DECODER, c"oag_music", decode_thread, DECODE_PRIORITY);
    spawn(&OUTPUT, c"oag_music_out", output_thread, OUTPUT_PRIORITY);
}

fn spawn(
    holds: &AtomicI32,
    name: &core::ffi::CStr,
    entry: unsafe extern "C" fn(usize, *mut c_void) -> i32,
    priority: i32,
) {
    // SAFETY: the entry point is a thread of this program.
    unsafe {
        let thread = sys::sceKernelCreateThread(
            name.as_ptr().cast(),
            entry,
            priority,
            0x4000,
            sys::ThreadAttributes::empty(),
            core::ptr::null_mut(),
        );
        if thread.0 < 0 {
            failed(thread.0);
            return;
        }
        holds.store(thread.0, Ordering::Relaxed);
        sys::sceKernelStartThread(thread, 0, core::ptr::null_mut());
    }
}

/// Stops the song and lets its threads, decoder, file and channel go; the figures of it are
/// added to `result-music.txt`.
pub(crate) fn stop() {
    if DECODER.load(Ordering::Relaxed) < 0 {
        return;
    }
    STOP.store(true, Ordering::Release);
    for holds in [&OUTPUT, &DECODER] {
        let thread = holds.swap(-1, Ordering::Relaxed);
        if thread >= 0 {
            // SAFETY: the thread sees `STOP` within a block and ends.
            unsafe {
                sys::sceKernelWaitThreadEnd(sys::SceUid(thread), core::ptr::null_mut());
                sys::sceKernelDeleteThread(sys::SceUid(thread));
            }
        }
    }
    note(figures());
}

/// A line in the file of the music's figures, which a later start of the program adds to.
pub(crate) fn note(line: String) {
    let mut report = Report::appending(c"result-music.txt");
    report.say(line);
    report.save();
}

/// What the run's report says of the music.
pub(crate) fn figures() -> String {
    let get = |of: &AtomicU32| of.load(Ordering::Relaxed);
    format!(
        "music: {} blocks, underruns {}, fewest held {} of {RING}, loops {}, card waits {}, decode worst {} us, errors {} (last {:#x})",
        get(&FIGURES.blocks),
        get(&FIGURES.underruns),
        get(&FIGURES.fewest),
        get(&FIGURES.loops),
        get(&FIGURES.card_waits),
        get(&FIGURES.decode_worst_us),
        get(&FIGURES.errors),
        get(&FIGURES.last_error),
    )
}

/// `musiclog` in `quick.txt`: the figures in `result-music.txt` every ten seconds of menu.
#[inline(never)]
pub(crate) fn log(frame: u32) {
    if frame % 600 == 599 && crate::has_word("musiclog") {
        note(figures());
    }
}

/// The song as the thread holds it: the file, the decoder and the read in flight.
struct Stream {
    fd: sys::SceUid,
    id: i32,
    /// The bytes asked of the card and not yet answered, 0 where none.
    asked: u32,
}

impl Stream {
    fn seek(&self, at: u64) {
        // SAFETY: no read is in flight on the file.
        unsafe { sys::sceIoLseek(self.fd, (SONG.0 + at) as i64, sys::IoWhence::Set) };
    }

    /// The file, opened again: a card read fails for good after the console has slept.
    fn reopen(&mut self) {
        // SAFETY: the old descriptor is closed once, and `PATH` ends in a nul.
        unsafe {
            sys::sceIoClose(self.fd);
            self.fd = sys::sceIoOpen((&raw const PATH).cast(), sys::IoOpenFlags::RD_ONLY, 0);
        }
    }

    /// Takes the read in flight where it is over, or waits for it.
    fn finish(&mut self, wait: bool) {
        if self.asked == 0 {
            return;
        }
        let mut result = 0_i64;
        // SAFETY: a read is in flight on the file.
        let state = unsafe {
            if wait {
                sys::sceIoWaitAsync(self.fd, &mut result)
            } else {
                sys::sceIoPollAsync(self.fd, &mut result)
            }
        };
        if state == 1 {
            return;
        }
        self.asked = 0;
        if state < 0 || result <= 0 {
            failed(if state < 0 { state } else { result as i32 });
            self.reopen();
            return;
        }
        // SAFETY: the bytes are where the decoder asked for them.
        let code = unsafe { sys::sceAtracAddStreamData(self.id, result as u32) };
        if code < 0 {
            failed(code);
        }
    }

    /// Asks the card for the next bytes where the buffer has room for a chunk.
    fn feed(&mut self) {
        self.finish(false);
        if self.asked != 0 {
            return;
        }
        let (mut at, mut room, mut offset) = (core::ptr::null_mut::<u8>(), 0_u32, 0_u32);
        // SAFETY: the id is open.
        let code =
            unsafe { sys::sceAtracGetStreamDataInfo(self.id, &mut at, &mut room, &mut offset) };
        // The rest of the song is in the buffer once the decoder asks for nothing.
        if code < 0 || room == 0 {
            return;
        }
        // A chunk at a time; a shorter piece, which the end of the buffer leaves, only where
        // the frames held run low.
        let mut frames = 0_i32;
        // SAFETY: as above.
        unsafe { sys::sceAtracGetRemainFrame(self.id, &mut frames) };
        if room < CHUNK && frames > LOW_FRAMES {
            return;
        }
        self.seek(u64::from(offset));
        let ask = room.min(CHUNK);
        // SAFETY: the decoder gave `at` with room for `room` bytes, and reads nothing there
        // until they are added.
        let code = unsafe { sys::sceIoReadAsync(self.fd, at.cast::<c_void>(), ask) };
        if code < 0 {
            failed(code);
        } else {
            self.asked = ask;
        }
    }

    /// The song from its first sample again.
    fn rewind(&mut self) {
        self.finish(true);
        let mut info = core::mem::MaybeUninit::<sys::Atrac3BufferInfo>::zeroed();
        // SAFETY: the id is open and `info` is written by the call.
        let info = unsafe {
            let code = sys::sceAtracGetBufferInfoForReseting(self.id, 0, info.as_mut_ptr());
            if code < 0 {
                failed(code);
                return;
            }
            info.assume_init()
        };
        let want = info.ui_writable_byte_first_buf.min(BUFFER as u32);
        self.seek(u64::from(info.ui_read_position_first_buf));
        // SAFETY: the decoder gave the pointer with room for `want`.
        let got = unsafe {
            sys::sceIoRead(
                self.fd,
                info.puc_write_position_first_buf.cast::<c_void>(),
                want,
            )
        };
        if got < info.ui_min_write_byte_first_buf as i32 {
            failed(got);
            self.reopen();
            return;
        }
        // SAFETY: the bytes were read where the call above asked.
        let code = unsafe { sys::sceAtracResetPlayPosition(self.id, 0, got as u32, 0) };
        if code < 0 {
            failed(code);
        }
    }

    /// Appends one decode call's samples to `HELD` at `have`. `false` where the decoder
    /// cannot go on.
    fn decode(&mut self, have: &mut usize) -> bool {
        let (mut got, mut end, mut remain) = (0_i32, 0_i32, 0_i32);
        let began = now();
        // SAFETY: the buffer holds the most samples a call gives, the thread's own.
        let mut code = unsafe {
            sys::sceAtracDecodeData(
                self.id,
                (&raw mut DECODE).cast(),
                &mut got,
                &mut end,
                &mut remain,
            )
        };
        if code < 0 && self.asked != 0 {
            // The buffer ran dry ahead of the card.
            FIGURES.card_waits.fetch_add(1, Ordering::Relaxed);
            self.finish(true);
            // SAFETY: as above.
            code = unsafe {
                sys::sceAtracDecodeData(
                    self.id,
                    (&raw mut DECODE).cast(),
                    &mut got,
                    &mut end,
                    &mut remain,
                )
            };
        }
        FIGURES
            .decode_worst_us
            .fetch_max(now().wrapping_sub(began), Ordering::Relaxed);
        if code < 0 {
            failed(code);
            return false;
        }
        let got = (got.max(0) as usize).min(FRAME);
        // SAFETY: `have` is under `BLOCK`, so a whole frame fits behind it.
        unsafe {
            core::ptr::copy_nonoverlapping(
                (&raw const DECODE).cast::<i16>(),
                (&raw mut HELD).cast::<i16>().add(*have * 2),
                got * 2,
            );
        }
        *have += got;
        if end != 0 {
            FIGURES.loops.fetch_add(1, Ordering::Relaxed);
            self.rewind();
        }
        true
    }
}

unsafe extern "C" fn decode_thread(_: usize, _: *mut c_void) -> i32 {
    mask_float_traps();
    if let Some(mut stream) = start() {
        fill(&mut stream);
        stream.finish(true);
        // SAFETY: nothing decodes after this, and the file is closed once.
        unsafe {
            sys::sceAtracReleaseAtracID(stream.id);
            sys::sceIoClose(stream.fd);
        }
    }
    0
}

/// The file opened and the decoder set on the song's first bytes.
fn start() -> Option<Stream> {
    // SAFETY: `PATH` ends in a nul and `SONG` was written before the thread.
    let (fd, len) = unsafe {
        (
            sys::sceIoOpen((&raw const PATH).cast(), sys::IoOpenFlags::RD_ONLY, 0),
            SONG.1,
        )
    };
    if fd.0 < 0 {
        failed(fd.0);
        return None;
    }
    let first = (len as usize).min(BUFFER);
    let mut stream = Stream {
        fd,
        id: -1,
        asked: 0,
    };
    stream.seek(0);
    // SAFETY: the buffer is the thread's until the id is released.
    let id = unsafe {
        let got = sys::sceIoRead(fd, (&raw mut STREAM).cast(), first as u32);
        if got != first as i32 {
            failed(got);
            sys::sceIoClose(fd);
            return None;
        }
        sys::sceAtracSetDataAndGetID((&raw mut STREAM).cast(), first)
    };
    let mut most = 0_i32;
    // SAFETY: an id that may be refused, which the call then is too.
    if id < 0 || unsafe { sys::sceAtracGetMaxSample(id, &mut most) } < 0 || most as usize > FRAME {
        failed(id);
        // SAFETY: released where it was given, and closed once.
        unsafe {
            if id >= 0 {
                sys::sceAtracReleaseAtracID(id);
            }
            sys::sceIoClose(fd);
        }
        return None;
    }
    stream.id = id;
    Some(stream)
}

/// Decodes into the ring until told to stop, or until the decoder gives nothing more.
fn fill(stream: &mut Stream) {
    let (mut have, mut dry) = (0, 0);
    while !STOP.load(Ordering::Acquire) {
        stream.feed();
        let filled = FILLED.load(Ordering::Relaxed);
        // The block the output last took is still being played.
        if filled.wrapping_sub(TAKEN.load(Ordering::Acquire)) >= RING - 1 {
            // SAFETY: a wait of this thread's own.
            unsafe { sys::sceKernelDelayThread(5_000) };
            continue;
        }
        while have < BLOCK && dry < 8 {
            let before = have;
            if !stream.decode(&mut have) || have == before {
                dry += 1;
            } else {
                dry = 0;
            }
        }
        if have < BLOCK {
            return;
        }
        // SAFETY: the block is the writer's until `FILLED` moves past it, and `HELD` is this
        // thread's own.
        unsafe {
            let block = (&raw mut BLOCKS)
                .cast::<Aligned<[i16; BLOCK * 2]>>()
                .add(filled % RING);
            let held = (&raw mut HELD).cast::<i16>();
            core::ptr::copy_nonoverlapping(held, block.cast::<i16>(), BLOCK * 2);
            core::ptr::copy(held.add(BLOCK * 2), held, (have - BLOCK) * 2);
        }
        have -= BLOCK;
        FILLED.store(filled.wrapping_add(1), Ordering::Release);
    }
}

/// Hands the ring's blocks to `sceAudio` until told to stop.
unsafe extern "C" fn output_thread(_: usize, _: *mut c_void) -> i32 {
    // SAFETY: takes any free channel.
    let channel = unsafe {
        sys::sceAudioChReserve(
            sys::AUDIO_NEXT_CHANNEL,
            BLOCK as i32,
            sys::AudioFormat::Stereo,
        )
    };
    if channel < 0 {
        failed(channel);
        return 0;
    }
    let mut first = true;
    while !STOP.load(Ordering::Acquire) {
        let taken = TAKEN.load(Ordering::Relaxed);
        let held = FILLED.load(Ordering::Acquire).wrapping_sub(taken);
        if held == 0 {
            // SAFETY: a wait of this thread's own.
            unsafe { sys::sceKernelDelayThread(2_000) };
            continue;
        }
        // SAFETY: the channel is reserved.
        if !first && unsafe { sys::sceAudioGetChannelRestLen(channel) } == 0 {
            FIGURES.underruns.fetch_add(1, Ordering::Relaxed);
        }
        // Until the ring has filled once it holds what has been decoded so far.
        if FIGURES.blocks.fetch_add(1, Ordering::Relaxed) as usize >= RING {
            FIGURES.fewest.fetch_min(held as u32, Ordering::Relaxed);
        }
        first = false;
        let volume = VOLUME.load(Ordering::Relaxed);
        // SAFETY: the block is the reader's: the writer leaves the last one taken alone.
        unsafe {
            let block = (&raw mut BLOCKS)
                .cast::<Aligned<[i16; BLOCK * 2]>>()
                .add(taken % RING);
            sys::sceAudioOutputPannedBlocking(channel, volume, volume, block.cast());
        }
        TAKEN.store(taken.wrapping_add(1), Ordering::Release);
    }
    // SAFETY: the channel reserved above, with its last block still to drain.
    unsafe {
        while sys::sceAudioGetChannelRestLen(channel) > 0 {
            sys::sceKernelDelayThread(5_000);
        }
        sys::sceAudioChRelease(channel);
    }
    0
}
