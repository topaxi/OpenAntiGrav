//! The disc's ATRAC3+ song, streamed from the ISO through the firmware's decoder by a thread of
//! its own (`docs/formats/psp-audio.md`, "Music").
//!
//! Two threads: one reads and decodes into a ring of blocks, one hands the ring to `sceAudio`.
//! They allocate and free nothing, because the port's allocator serves one thread: their
//! buffers are fixed, and the song is a byte range of the image that the main thread looked up.
//! Reads are asynchronous, so a slow card does not stall decoding while the buffer holds data.
//! The flight's voice-over is one more song, played once ahead of a race's.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};

use oag_audio::mixer::MUSIC_MASTER_TRIM;
use oag_sound::MusicOrder;
use oag_sound::playlist::Playlist;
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
/// The thread that reads and decodes: ahead of the main thread (32), always. A decode and an
/// effects mix take the same lock of the firmware's around the Media Engine, so a decoder the race
/// kept from running would keep the effects waiting too (`docs/formats/psp-audio.md`, "Music on
/// the PSP").
const DECODE_PRIORITY: i32 = 20;
const MOST_TRACKS: usize = 32;
/// The wait after a read or a decode that failed, and the tries before the thread gives up: five
/// seconds, for a card that is still waking after a sleep. A thread that gave up stays until a
/// load of the race's ([`hold`]) or an entry of the menu ([`enter_menu`]) ends it, so nothing
/// starts another in a loop.
const RETRY_US: u32 = 100_000;
const RETRIES: u32 = 50;
/// [`PLAYING`] while the menu's song plays.
const MENU_SONG: usize = usize::MAX;
/// [`PLAYING`] while the flight's voice-over is the stream's.
const VOICE_SONG: usize = usize::MAX - 1;
/// The highest `PI_Track` id a voice-over is looked for under.
const CIRCUITS: u32 = 64;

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
/// The image's path, ending in a nul.
static mut PATH: [u8; 256] = [0; 256];
/// The ranges in the image of the menu's song and of the soundtrack's, in its order.
static mut MENU: (u64, u32) = (0, 0);
static mut TRACKS: [(u64, u32); MOST_TRACKS] = [(0, 0); MOST_TRACKS];
static mut COUNT: usize = 0;
/// Each voice-over the disc holds, by its entry, and its range. The main thread's alone.
static mut VOICES: Vec<(String, (u64, u32))> = Vec::new();
static mut NAMES: Vec<Option<oag_sound::SongName>> = Vec::new();
/// The range the decoder thread plays, its own once it runs.
static mut SONG: (u64, u32) = (0, 0);
/// The sample the song starts at.
static FROM: AtomicU32 = AtomicU32::new(0);
/// The soundtrack's track playing, or [`MENU_SONG`].
static PLAYING: AtomicUsize = AtomicUsize::new(MENU_SONG);
/// The sample of the song that the output has got to, about.
static POSITION: AtomicU32 = AtomicU32::new(0);
static PAUSED: AtomicBool = AtomicBool::new(false);
/// Whether the decoder thread tried [`RETRIES`] times and left.
static GAVE_UP: AtomicBool = AtomicBool::new(false);
/// `closefd` in `quick.txt`: the file is closed under the thread once, as a sleep does.
static CLOSE: AtomicBool = AtomicBool::new(false);

static DECODER: AtomicI32 = AtomicI32::new(-1);
/// The race song last stopped, and where.
static LAST: AtomicUsize = AtomicUsize::new(MENU_SONG);
static LAST_AT: AtomicU32 = AtomicU32::new(0);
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
    fewest_at: AtomicU32,
    /// Songs started, and writes of these figures to the card.
    starts: AtomicU32,
    writes: AtomicU32,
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
    fewest_at: AtomicU32::new(0),
    starts: AtomicU32::new(0),
    writes: AtomicU32::new(0),
};

fn failed(code: i32) {
    FIGURES.errors.fetch_add(1, Ordering::Relaxed);
    FIGURES.last_error.store(code as u32, Ordering::Relaxed);
}

/// The soundtrack's song a race hears now, and the songs' names by it. `None` before the
/// release, through a pause, under the voice-over and behind the menu.
pub(crate) fn heard() -> Option<(usize, &'static [Option<oag_sound::SongName>])> {
    // SAFETY: the main thread writes them in `open`, and alone reads them.
    let (count, names) = unsafe { (COUNT, &*&raw const NAMES) };
    let track = PLAYING.load(Ordering::Relaxed);
    (track < count && !PAUSED.load(Ordering::Relaxed)).then_some((track, names.as_slice()))
}

/// Looks the songs up in the game at `source` and loads the decoder, once a program. The
/// reason there is no music where there is none: none is played over USB.
#[inline(never)]
pub(crate) fn open(source: &str) -> Result<String, String> {
    // Loading the decoder waits for the Media Engine, which never answers under PSPLINK.
    if crate::remote::over_usb() {
        return Err("started over USB".into());
    }
    let mut disc =
        oag_source::title::open_source(source, alloc::vec::Vec::new(), alloc::vec::Vec::new())
            .map_err(|e| format!("{e:#}"))?;
    let music = disc
        .title
        .music
        .ok_or_else(|| format!("{} has no music", disc.title.name))?;
    let name = music
        .front_end
        .ok_or_else(|| format!("{} names no menu music", disc.title.name))?;
    let menu = range(&disc.archives, name)?;
    let mut tracks = [(0, 0); MOST_TRACKS];
    let mut count = 0;
    let soundtrack =
        oag_music::riff_listing(disc.title, &mut disc.archives).map_err(|e| format!("{e:#}"))?;
    let listing: Vec<_> = soundtrack.into_iter().take(MOST_TRACKS).collect();
    for track in &listing {
        let (offset, len) = oag_music::stored_in_image(disc.title, &mut disc.archives, track.at)
            .ok_or_else(|| format!("track {:08x} is not stored as it is", track.at))?;
        tracks[count] = (offset, u32::try_from(len).map_err(|e| format!("{e}"))?);
        count += 1;
    }
    let mut voices = Vec::new();
    if let Some(rule) = disc.title.pre_race {
        for id in 1..=CIRCUITS {
            let Some(entry) = rule.voice_over_entry(&id.to_string()) else {
                break;
            };
            if let Ok(range) = range(&disc.archives, &entry) {
                voices.push((entry, range));
            }
        }
    }
    let names = oag_music::song_names::names(disc.title, &mut disc.archives, &listing)
        .map_err(|e| format!("{e:#}"))?;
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
    // SAFETY: no thread reads these until `start_song` starts one.
    unsafe {
        let path = &mut *(&raw mut PATH);
        path.fill(0);
        path[..source.len()].copy_from_slice(source.as_bytes());
        MENU = menu;
        TRACKS = tracks;
        COUNT = count;
        VOICES = voices;
        NAMES = names;
    }
    CLOSE.store(crate::has_word("closefd"), Ordering::Relaxed);
    // `badfile`: the music's file cannot be opened, the game's still can.
    if crate::has_word("badfile") {
        // SAFETY: as above, no thread reads `PATH` yet.
        unsafe { PATH[0] = b'?' };
    }
    Ok(format!(
        "music: {name} and {count} songs, {} B at {} of the image",
        menu.1, menu.0
    ))
}

fn range(archives: &oag_assets::Archives, name: &str) -> Result<(u64, u32), String> {
    let (offset, len) = archives
        .stored_in_image(name)
        .ok_or_else(|| format!("{name} is not stored as it is"))?;
    Ok((offset, u32::try_from(len).map_err(|e| format!("{e}"))?))
}

/// The range in the image of the voice-over `entry`, `None` where the disc lacks it or no
/// music is open.
pub(crate) fn voice(entry: &str) -> Option<(u64, u32)> {
    // SAFETY: the main thread writes it in `open`, and alone reads it.
    let voices = unsafe { &*&raw const VOICES };
    voices
        .iter()
        .find(|(each, _)| each == entry)
        .map(|&(_, range)| range)
}

fn set_volume(percent: u32) {
    let gain = percent.min(100) as f32 / 100.0 * MUSIC_MASTER_TRIM;
    VOLUME.store((gain * 0x8000 as f32) as i32, Ordering::Relaxed);
}

/// [`play_menu`] as the menu is entered: a song given up is tried again.
pub(crate) fn enter_menu(percent: u32) {
    revive();
    play_menu(percent);
}

/// Ends a thread that gave up, so that the next call for music starts another. Writes nothing.
fn revive() {
    if GAVE_UP.load(Ordering::Acquire) {
        halt();
    }
}

/// Starts the menu's song from its beginning at `percent` of the master volume, unless it
/// plays; a race's song is stopped and its place kept.
pub(crate) fn play_menu(percent: u32) {
    set_volume(percent);
    if PLAYING.load(Ordering::Relaxed) != MENU_SONG {
        stop();
    }
    // SAFETY: no thread writes `MENU`.
    let menu = unsafe { MENU };
    start_song(MENU_SONG, menu, 0);
}

/// What a race's tick asks of the music: the soundtrack's song from the release (GO), where the
/// title's original waits for it, held with its place while the race is paused.
pub(crate) struct Race {
    pub tick: u64,
    pub paused: bool,
    pub waits_for_go: bool,
    pub percent: u32,
    pub order: MusicOrder,
    /// The voice-over, while the flight that speaks it is still to be flown.
    pub voice: Option<Voice>,
}

/// The flight's voice-over: its range in the image ([`voice`]) and whether it is to be heard
/// now.
#[derive(Clone, Copy)]
pub(crate) struct Voice {
    pub range: (u64, u32),
    pub wanted: bool,
}

/// Keeps the race's music as `race` says. Called once a picture. The song is started ahead of
/// its release, so that the ring is full when it is first heard; a restarted race's countdown
/// holds it again. The voice-over is started ahead of its cue in the same way, and only a
/// pause holds it then: the release is the song's rule.
pub(crate) fn follow(race: Race) {
    set_volume(race.percent);
    RANDOM.store(race.order == MusicOrder::Random, Ordering::Relaxed);
    if let Some(voice) = race.voice {
        let held = race.paused || !voice.wanted;
        if PLAYING.load(Ordering::Relaxed) != VOICE_SONG {
            halt();
            PAUSED.store(held, Ordering::Relaxed);
            start_song(VOICE_SONG, voice.range, 0);
        }
        PAUSED.store(held, Ordering::Relaxed);
        return;
    }
    if PLAYING.load(Ordering::Relaxed) == VOICE_SONG {
        halt();
    }
    let released = !race.waits_for_go || race.tick >= oag_raceplay::countdown::GO_TICK;
    let held = race.paused || !released;
    // SAFETY: no thread writes `COUNT` or `TRACKS`.
    let count = unsafe { COUNT };
    // A race's song is asked for once: a thread that gave up is not replaced from here.
    if count == 0 || PLAYING.load(Ordering::Relaxed) != MENU_SONG {
        PAUSED.store(held, Ordering::Relaxed);
        return;
    }
    halt();
    let (track, from) = place(count);
    // SAFETY: as above.
    let song = unsafe { TRACKS[track] };
    PAUSED.store(held, Ordering::Relaxed);
    start_song(track, song, from);
}

/// Silences a race's song with its place kept, ahead of a load.
pub(crate) fn hold() {
    revive();
    match PLAYING.load(Ordering::Relaxed) {
        MENU_SONG => {}
        // The next race speaks its own from the beginning.
        VOICE_SONG => halt(),
        _ => PAUSED.store(true, Ordering::Relaxed),
    }
}

/// The MUSIC ORDER row: whether the soundtrack is shuffled.
static RANDOM: AtomicBool = AtomicBool::new(false);
/// The soundtrack's order. The decoder thread's while it runs, else the main thread's.
static mut PLAYLIST: Option<Playlist> = None;

/// # Safety
///
/// Only the thread that owns [`PLAYLIST`] may call this.
unsafe fn playlist() -> &'static mut Playlist {
    let order = if RANDOM.load(Ordering::Relaxed) {
        MusicOrder::Random
    } else {
        MusicOrder::Sequential
    };
    // SAFETY: the caller's.
    let playlist = unsafe {
        (*&raw mut PLAYLIST)
            .get_or_insert_with(|| Playlist::new(order, sys::sceKernelGetSystemTimeWide() as u64))
    };
    playlist.set_order(order);
    playlist
}

/// The soundtrack's song a race continues with: the one a race was on, else the first.
fn place(count: usize) -> (usize, u32) {
    match LAST.load(Ordering::Relaxed) {
        MENU_SONG => {
            // SAFETY: no decoder runs: `follow` has halted it.
            let playlist = unsafe { playlist() };
            let track = playlist.first().resolve(count, false);
            playlist.landed(track);
            (track, 0)
        }
        track => (track, LAST_AT.load(Ordering::Relaxed)),
    }
}

fn running() -> bool {
    DECODER.load(Ordering::Relaxed) >= 0
}

fn start_song(song: usize, range: (u64, u32), from: u32) {
    if range.1 == 0 || running() {
        return;
    }
    // SAFETY: no decoder thread runs.
    unsafe { SONG = range };
    FROM.store(from, Ordering::Relaxed);
    POSITION.store(from, Ordering::Relaxed);
    PLAYING.store(song, Ordering::Relaxed);
    STOP.store(false, Ordering::Relaxed);
    GAVE_UP.store(false, Ordering::Relaxed);
    FILLED.store(0, Ordering::Relaxed);
    TAKEN.store(0, Ordering::Relaxed);
    FIGURES.starts.fetch_add(1, Ordering::Relaxed);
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
    halt();
    note(figures());
}

/// [`stop`] without the write to the card, for the race's own thread.
fn halt() {
    if DECODER.load(Ordering::Relaxed) < 0 {
        return;
    }
    STOP.store(true, Ordering::Release);
    for holds in [&OUTPUT, &DECODER] {
        let thread = holds.swap(-1, Ordering::Relaxed);
        if thread >= 0 {
            // The thread sees `STOP` within a block and ends.
            crate::platform::join(sys::SceUid(thread));
        }
    }
    let song = PLAYING.swap(MENU_SONG, Ordering::Relaxed);
    if song != MENU_SONG && song != VOICE_SONG {
        LAST.store(song, Ordering::Relaxed);
        LAST_AT.store(POSITION.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    PAUSED.store(false, Ordering::Relaxed);
}

/// A line in the file of the music's figures, which a later start of the program adds to.
pub(crate) fn note(line: String) {
    FIGURES.writes.fetch_add(1, Ordering::Relaxed);
    let mut report = Report::appending(c"result-music.txt");
    report.say(line);
    report.save();
}

/// What the run's report says of the music.
pub(crate) fn figures() -> String {
    let get = |of: &AtomicU32| of.load(Ordering::Relaxed);
    format!(
        "music: {} blocks, underruns {}, fewest held {} of {RING} at block {}, loops {}, card waits {}, decode worst {} us, errors {} (last {:#x}), starts {}, writes {}, level {}/32768, {} order, race song {}",
        get(&FIGURES.blocks),
        get(&FIGURES.underruns),
        get(&FIGURES.fewest),
        get(&FIGURES.fewest_at),
        get(&FIGURES.loops),
        get(&FIGURES.card_waits),
        get(&FIGURES.decode_worst_us),
        get(&FIGURES.errors),
        get(&FIGURES.last_error),
        get(&FIGURES.starts),
        get(&FIGURES.writes),
        VOLUME.load(Ordering::Relaxed),
        if RANDOM.load(Ordering::Relaxed) {
            "random"
        } else {
            "sequential"
        },
        match LAST.load(Ordering::Relaxed) {
            MENU_SONG => 0,
            track => track + 1,
        },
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
    /// Whether a race's song has run out.
    ended: bool,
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
            self.reopen();
            // SAFETY: a wait of this thread's own.
            unsafe { sys::sceKernelDelayThread(RETRY_US) };
        } else {
            self.asked = ask;
        }
    }

    /// The song from `sample`.
    fn rewind(&mut self, sample: u32) {
        self.finish(true);
        let mut info = core::mem::MaybeUninit::<sys::Atrac3BufferInfo>::zeroed();
        // SAFETY: the id is open and `info` is written by the call.
        let info = unsafe {
            let code = sys::sceAtracGetBufferInfoForReseting(self.id, sample, info.as_mut_ptr());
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
        let code = unsafe { sys::sceAtracResetPlayPosition(self.id, sample, got as u32, 0) };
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
            // The menu's song goes round; a race's gives way to the next.
            if PLAYING.load(Ordering::Relaxed) != MENU_SONG {
                self.ended = true;
            } else {
                self.rewind(0);
            }
        }
        true
    }

    /// Keeps [`POSITION`] at what the output has got to: the decoder's place less what is
    /// decoded and not yet handed out.
    fn mark(&self, held: usize) {
        let mut at = 0_u32;
        // SAFETY: the id is open.
        if unsafe { sys::sceAtracGetNextDecodePosition(self.id, &mut at) } >= 0 {
            let ahead = FILLED
                .load(Ordering::Relaxed)
                .wrapping_sub(TAKEN.load(Ordering::Relaxed));
            POSITION.store(
                at.saturating_sub((ahead * BLOCK + held) as u32),
                Ordering::Relaxed,
            );
        }
    }
}

unsafe extern "C" fn decode_thread(_: usize, _: *mut c_void) -> i32 {
    mask_float_traps();
    let mut tries = 0;
    while !STOP.load(Ordering::Acquire) {
        let Some(mut stream) = start() else {
            tries += 1;
            if tries >= RETRIES {
                GAVE_UP.store(true, Ordering::Release);
                break;
            }
            // SAFETY: a wait of this thread's own, ahead of the next try.
            unsafe { sys::sceKernelDelayThread(RETRY_US) };
            continue;
        };
        tries = 0;
        let from = FROM.load(Ordering::Relaxed);
        if from > 0 {
            stream.rewind(from);
        }
        let next = fill(&mut stream);
        stream.finish(true);
        // SAFETY: nothing decodes after this, and the file is closed once.
        unsafe {
            sys::sceAtracReleaseAtracID(stream.id);
            sys::sceIoClose(stream.fd);
        }
        if !next {
            break;
        }
    }
    0
}

/// Makes the soundtrack's next song the decoder's, after the one that ended.
fn advance() {
    // SAFETY: no thread writes `COUNT` or `TRACKS` while one decodes.
    let (count, track) = unsafe { (COUNT, PLAYING.load(Ordering::Relaxed)) };
    // SAFETY: the decoder thread owns the playlist while it runs.
    let playlist = unsafe { playlist() };
    let next = playlist.take_next(track, count).resolve(count, false);
    playlist.landed(next);
    PLAYING.store(next, Ordering::Relaxed);
    FROM.store(0, Ordering::Relaxed);
    POSITION.store(0, Ordering::Relaxed);
    // SAFETY: `SONG` is this thread's while it runs.
    unsafe { SONG = TRACKS[next] };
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
        ended: false,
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

/// Decodes into the ring until told to stop, or until the decoder gives nothing more; `true`
/// where a race's song ran out and the next is due.
fn fill(stream: &mut Stream) -> bool {
    let (mut have, mut dry) = (0, 0);
    let voice = PLAYING.load(Ordering::Relaxed) == VOICE_SONG;
    while !STOP.load(Ordering::Acquire) {
        if stream.ended {
            // The voice-over is said once; its thread is done.
            if voice {
                return false;
            }
            advance();
            return true;
        }
        stream.feed();
        if CLOSE.load(Ordering::Relaxed)
            && FILLED.load(Ordering::Relaxed) > 400
            && stream.asked == 0
        {
            CLOSE.store(false, Ordering::Relaxed);
            // SAFETY: no read is in flight; what follows finds a descriptor that is gone.
            unsafe { sys::sceIoClose(stream.fd) };
        }
        let filled = FILLED.load(Ordering::Relaxed);
        // The block the output last took is still being played.
        if filled.wrapping_sub(TAKEN.load(Ordering::Acquire)) >= RING - 1 {
            // SAFETY: a wait of this thread's own.
            unsafe { sys::sceKernelDelayThread(5_000) };
            continue;
        }
        while have < BLOCK && dry < RETRIES && !stream.ended && !STOP.load(Ordering::Acquire) {
            let before = have;
            if !stream.decode(&mut have) {
                dry += 1;
                // SAFETY: a wait of this thread's own.
                unsafe { sys::sceKernelDelayThread(RETRY_US) };
                stream.feed();
            } else if have == before {
                dry += 1;
            } else {
                dry = 0;
            }
        }
        if have < BLOCK {
            if !stream.ended {
                return false;
            }
            if !voice {
                advance();
                return true;
            }
            // The voice-over's last samples, filled out with silence.
            if have == 0 {
                return false;
            }
            // SAFETY: `HELD` is this thread's and longer than a block.
            unsafe {
                core::ptr::write_bytes(
                    (&raw mut HELD).cast::<i16>().add(have * 2),
                    0,
                    (BLOCK - have) * 2,
                );
            }
            have = BLOCK;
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
        stream.mark(have);
    }
    false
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
        if PAUSED.load(Ordering::Relaxed) {
            // Silent, with its place kept; the gap after it is no underrun.
            first = true;
            // SAFETY: a wait of this thread's own.
            unsafe { sys::sceKernelDelayThread(10_000) };
            continue;
        }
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
        // A voice-over runs the ring empty at its end, which is no starving.
        if FIGURES.blocks.fetch_add(1, Ordering::Relaxed) as usize >= RING
            && PLAYING.load(Ordering::Relaxed) != VOICE_SONG
        {
            let low = FIGURES.fewest.fetch_min(held as u32, Ordering::Relaxed);
            if (held as u32) < low {
                FIGURES
                    .fewest_at
                    .store(FIGURES.blocks.load(Ordering::Relaxed), Ordering::Relaxed);
            }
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
