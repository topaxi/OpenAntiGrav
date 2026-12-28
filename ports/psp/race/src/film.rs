//! Pulse's menu film behind the menu pages, decoded by the firmware's video decoder (`sceMpeg`)
//! on a thread of its own (`ports/psp/README.md`, "The menu film").
//!
//! The main thread allocates everything, takes the pictures and draws them; the film thread
//! allocates nothing and makes every call into the video firmware, from the module's load to
//! its unload, so that none of them can hold a page. A thread that stops beating is left
//! behind with what it holds, and the menu keeps the still. A picture's buffer is written only
//! while it is neither the newest one, the one the list being built samples, nor the one the
//! queued list samples.

use alloc::alloc::{Layout, alloc, dealloc};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};

use oag_ui::frontend::{Draw, Player, Video};
use oag_video::pmf;
use psp::sys::{self, GuPrimitive, GuState, TexturePixelFormat, VertexType};

use crate::gu;

/// Ring packets of 2 KiB; the film's largest picture is well under half of them.
const PACKETS: usize = 64;
const PACKET: usize = 2048;
/// Texels of a picture's row, and its rows.
const STRIDE: usize = 512;
const ROWS: usize = 272;
/// Three, so that one is free whatever the two display lists sample.
const BUFFERS: usize = 3;
const PICTURE: usize = STRIDE * ROWS * 2;
/// Below the main thread (32): a picture is never held up, the music never at all.
const PRIORITY: i32 = 33;
/// Bytes of the film read from the card at a time.
const CHUNK: usize = 32 * 1024;
/// The film's pictures a second.
const RATE: (u64, u64) = (30_000, 1001);
const MOST_KEYS: usize = 16;
/// What the thread is given to end in, microseconds.
const JOIN: u32 = 2_000_000;
/// Seconds of menu pages without a beat before the thread is given up, and without a first
/// picture before the still is kept.
const SILENT: f64 = 3.0;
const NO_PICTURE: f64 = 10.0;
/// What a ring of [`PACKETS`] and the decoder ask for; the thread checks them.
const RING_BYTES: usize = PACKETS * (PACKET + 104);
const MPEG_BYTES: usize = 0x1_0000;

static STOP: AtomicBool = AtomicBool::new(false);
/// The buffer of the newest picture, the one the list being built samples and the one the queued
/// list samples; [`NONE`] for none.
static LATEST: AtomicI32 = AtomicI32::new(NONE);
static CHOSEN: AtomicI32 = AtomicI32::new(NONE);
static FLYING: AtomicI32 = AtomicI32::new(NONE);
const NONE: i32 = -1;
/// The buffers' address, for [`paint`].
static SHOWING: AtomicUsize = AtomicUsize::new(0);
/// Pictures the thread may decode, and pictures it has decoded.
static WANTED: AtomicU32 = AtomicU32::new(1);
static DECODED: AtomicU32 = AtomicU32::new(0);
/// The picture decoding started at, and the film's pictures.
static STARTED_AT: AtomicU32 = AtomicU32::new(0);
static FRAMES: AtomicU32 = AtomicU32::new(0);
/// The step that failed and its code.
static FAILED: AtomicUsize = AtomicUsize::new(0);
static CODE: AtomicI32 = AtomicI32::new(0);
static DECODE_TOTAL: AtomicU32 = AtomicU32::new(0);
static DECODE_WORST: AtomicU32 = AtomicU32::new(0);
/// Microseconds the film's one read from the card took, and the search for its key pictures.
static READ_TOOK: AtomicU32 = AtomicU32::new(0);
static SCAN_TOOK: AtomicU32 = AtomicU32::new(0);
/// Counted up by the thread between calls, and the step it is in.
static BEAT: AtomicU32 = AtomicU32::new(0);
static STAGE: AtomicUsize = AtomicUsize::new(0);
/// A thread was left behind: its memory and state stay its own, so no other film starts.
static ABANDONED: AtomicBool = AtomicBool::new(false);
/// The fault a test word asks for.
static FAULT: AtomicUsize = AtomicUsize::new(0);
const HANG_AT_LOAD: usize = 1;
const HANG_DECODING: usize = 2;
const SLOW: usize = 3;

const STEPS: [&str; 13] = [
    "",
    "open",
    "read",
    "parse",
    "sceMpegInit",
    "ringbuffer",
    "sceMpegCreate",
    "stream",
    "es buffer",
    "no data",
    "decode",
    "module",
    "sizes",
];

struct Memory {
    at: *mut u8,
    layout: Layout,
}

impl Memory {
    fn new(bytes: usize) -> Result<Self, String> {
        let layout = Layout::from_size_align(bytes.max(1), 64).map_err(|e| format!("{e}"))?;
        // SAFETY: the layout has a size.
        let at = unsafe { alloc(layout) };
        if at.is_null() {
            return Err(format!("no memory for {bytes} B"));
        }
        Ok(Self { at, layout })
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout.
        unsafe { dealloc(self.at, self.layout) };
    }
}

/// What the ringbuffer's callback copies from.
struct Source {
    film: *const u8,
    /// The first byte of the program stream in the film, and its packets.
    base: usize,
    packets: usize,
    at: usize,
}

/// The thread's own, made by the main thread and freed by it once the thread has ended.
struct Work {
    path: [u8; 256],
    offset: u64,
    film: Vec<u8>,
    from_frame: usize,
    ring: sys::SceMpegRingbuffer,
    ring_memory: Memory,
    mpeg_memory: Memory,
    handle: *mut c_void,
    au: sys::SceMpegAu,
    source: Source,
    pictures: Memory,
}

pub(crate) struct Film {
    /// Ahead of the pictures, which a queued list may sample.
    _chip: gu::Waits,
    thread: sys::SceUid,
    work: *mut Work,
    player: Option<Player>,
    /// The player's position and the thread's count at the first picture, once there is one.
    began: Option<(u64, u32)>,
    ticked: u32,
    shown: u32,
    last: i32,
    spawned: u32,
    first_after_ms: u32,
    /// The beat last seen, the seconds since it moved, and the seconds without a picture.
    beat: u32,
    silent: f64,
    waiting: f64,
    /// Gave up: the still is kept, and a `stuck` thread is not waited for.
    gone: bool,
    stuck: bool,
}

impl Film {
    /// Starts the film thread on the film at `at` (offset and length in the image at `source`),
    /// at the key picture at or before the `kept` player's frame.
    pub(crate) fn start(
        source: &str,
        at: (u64, u32),
        kept: Option<Player>,
    ) -> Result<Self, String> {
        // Loading the modules waits for the Media Engine, which never answers under PSPLINK.
        if crate::remote::over_usb() {
            return Err("started over USB".into());
        }
        if source.len() >= 256 {
            return Err("no room for the path".into());
        }
        if ABANDONED.load(Ordering::Relaxed) {
            return Err("the last film's thread never ended".into());
        }
        let mut film = Self::spawn(source, at, kept)?;
        film.spawned = crate::now();
        film.ticked = film.spawned;
        Ok(film)
    }

    fn spawn(source: &str, at: (u64, u32), kept: Option<Player>) -> Result<Self, String> {
        let pictures = Memory::new(PICTURE * BUFFERS)?;
        // SAFETY: the pictures are never read or written by the processor afterwards, so no
        // dirty line may be left to overwrite what the decoder stores.
        unsafe {
            sys::sceKernelDcacheWritebackInvalidateRange(
                pictures.at.cast(),
                (PICTURE * BUFFERS) as u32,
            );
        }
        let mut film = Vec::new();
        film.try_reserve_exact(at.1 as usize)
            .map_err(|_| format!("no memory for {} B", at.1))?;
        film.resize(at.1 as usize, 0);
        let mut path = [0; 256];
        path[..source.len()].copy_from_slice(source.as_bytes());
        // SAFETY: a zeroed record of plain numbers and pointers.
        let (ring, au) = unsafe { (core::mem::zeroed(), core::mem::zeroed()) };
        let work = Box::new(Work {
            path,
            offset: at.0,
            film,
            from_frame: kept.as_ref().map_or(0, Player::frame),
            ring,
            ring_memory: Memory::new(RING_BYTES)?,
            mpeg_memory: Memory::new(MPEG_BYTES)?,
            handle: core::ptr::null_mut(),
            au,
            source: Source {
                film: core::ptr::null(),
                base: 0,
                packets: 0,
                at: 0,
            },
            pictures,
        });
        STOP.store(false, Ordering::Relaxed);
        for buffer in [&LATEST, &CHOSEN, &FLYING] {
            buffer.store(NONE, Ordering::Relaxed);
        }
        SHOWING.store(0, Ordering::Relaxed);
        for count in [
            &DECODED,
            &STARTED_AT,
            &FRAMES,
            &DECODE_TOTAL,
            &DECODE_WORST,
            &READ_TOOK,
            &SCAN_TOOK,
            &BEAT,
        ] {
            count.store(0, Ordering::Relaxed);
        }
        STAGE.store(0, Ordering::Relaxed);
        let fault = [
            ("filmhangload", HANG_AT_LOAD),
            ("filmhangdecode", HANG_DECODING),
            ("filmslow", SLOW),
        ];
        let asked = fault.into_iter().find(|(word, _)| crate::has_word(word));
        FAULT.store(asked.map_or(0, |(_, fault)| fault), Ordering::Relaxed);
        WANTED.store(1, Ordering::Relaxed);
        FAILED.store(0, Ordering::Relaxed);
        let work = Box::into_raw(work);
        // SAFETY: the entry point is a thread of this program; `work` is the thread's until it
        // has ended.
        let thread = unsafe {
            let thread = sys::sceKernelCreateThread(
                c"oag_film".as_ptr().cast(),
                film_thread,
                PRIORITY,
                0x8000,
                sys::ThreadAttributes::empty(),
                core::ptr::null_mut(),
            );
            if thread.0 >= 0 {
                let pointer = work as usize;
                sys::sceKernelStartThread(
                    thread,
                    core::mem::size_of::<usize>(),
                    (&raw const pointer).cast_mut().cast(),
                );
            }
            thread
        };
        if thread.0 < 0 {
            // SAFETY: no thread was made to hold it.
            drop(unsafe { Box::from_raw(work) });
            return Err(format!("thread {:#x}", thread.0));
        }
        Ok(Self {
            _chip: gu::Waits,
            thread,
            work,
            player: kept,
            began: None,
            ticked: 0,
            shown: 0,
            last: NONE,
            spawned: 0,
            first_after_ms: 0,
            beat: 0,
            silent: 0.0,
            waiting: 0.0,
            gone: false,
            stuck: false,
        })
    }

    /// Advances the film's clock and picks the picture for the list about to be built. `Ok(true)`
    /// once there is one; `Err` once, when the film is given up.
    pub(crate) fn tick(&mut self) -> Result<bool, String> {
        if self.gone {
            return Ok(false);
        }
        let now = crate::now();
        // A load between two pictures of the menu is not time the film played.
        let seconds = f64::from(now.wrapping_sub(self.ticked).min(100_000)) / 1e6;
        self.ticked = now;
        let beat = BEAT.load(Ordering::Acquire);
        self.silent = if beat == self.beat {
            self.silent + seconds
        } else {
            0.0
        };
        self.beat = beat;
        if self.began.is_none() {
            self.waiting += seconds;
        }
        self.stuck = self.silent > SILENT;
        let step = FAILED.load(Ordering::Acquire);
        if step != 0 {
            return Err(self.give_up(format!(
                "{} {:#x}",
                STEPS[step.min(STEPS.len() - 1)],
                CODE.load(Ordering::Relaxed)
            )));
        }
        if self.stuck {
            let stage = STAGE.load(Ordering::Relaxed);
            return Err(self.give_up(format!("no answer in {}", STEPS[stage])));
        }
        if self.waiting > NO_PICTURE {
            return Err(self.give_up("no picture".into()));
        }
        let latest = LATEST.load(Ordering::Acquire);
        CHOSEN.store(latest, Ordering::Release);
        if latest == NONE {
            return Ok(false);
        }
        if latest != self.last {
            self.last = latest;
            self.shown += 1;
        }
        // SAFETY: the pictures outlive this borrow.
        let base = unsafe { (*self.work).pictures.at as usize };
        SHOWING.store(base + latest as usize * PICTURE, Ordering::Relaxed);
        match self.began {
            None => {
                let frames = FRAMES.load(Ordering::Acquire) as usize;
                let mut player = Player::carried_loop(self.player.take(), frames, RATE);
                player.rewind_to(STARTED_AT.load(Ordering::Acquire) as usize);
                self.began = Some((player.position(), DECODED.load(Ordering::Acquire)));
                self.player = Some(player);
                self.first_after_ms = now.wrapping_sub(self.spawned) / 1000;
            }
            Some((from, decoded)) => {
                if let Some(player) = self.player.as_mut() {
                    player.update(seconds);
                    let passed = (player.position() - from) as u32;
                    WANTED.store(decoded + passed, Ordering::Release);
                }
            }
        }
        Ok(true)
    }

    fn give_up(&mut self, why: String) -> String {
        self.gone = true;
        SHOWING.store(0, Ordering::Relaxed);
        STOP.store(true, Ordering::Release);
        why
    }

    /// The list built since [`Self::tick`] has been handed to the GE, and the one before it is
    /// done.
    pub(crate) fn submitted(&mut self) {
        FLYING.store(CHOSEN.load(Ordering::Relaxed), Ordering::Release);
    }

    /// What the film did since it started.
    pub(crate) fn figures(&self) -> String {
        let decoded = DECODED.load(Ordering::Relaxed);
        format!(
            "film: read {} us, key pictures found in {} us, first picture after {} ms, from picture {}; decoded {decoded}, shown {}, skipped {}; decode mean {} us, worst {} us",
            READ_TOOK.load(Ordering::Relaxed),
            SCAN_TOOK.load(Ordering::Relaxed),
            self.first_after_ms,
            STARTED_AT.load(Ordering::Relaxed),
            self.shown,
            decoded.saturating_sub(self.shown),
            DECODE_TOTAL.load(Ordering::Relaxed) / decoded.max(1),
            DECODE_WORST.load(Ordering::Relaxed),
        )
    }

    /// Stops the film, frees what it took and keeps its place in `keep`.
    pub(crate) fn stop(mut self, keep: &mut Option<Player>) -> String {
        *keep = self.player.take();
        let line = self.figures();
        self.end();
        line
    }

    fn end(&mut self) {
        if self.work.is_null() {
            return;
        }
        // No queued list samples the pictures.
        gu::idle();
        SHOWING.store(0, Ordering::Relaxed);
        STOP.store(true, Ordering::Release);
        if !self.stuck && crate::platform::join_within(self.thread, JOIN) {
            // SAFETY: the thread has ended, so the pointer is the only one.
            drop(unsafe { Box::from_raw(self.work) });
        } else {
            // A thread that did not end keeps its memory and its module.
            ABANDONED.store(true, Ordering::Relaxed);
        }
        self.work = core::ptr::null_mut();
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        self.end();
    }
}

fn load_modules() -> bool {
    for module in [sys::Module::AvCodec, sys::Module::AvMpegBase] {
        stage(11);
        // SAFETY: loads a module of the firmware.
        let code = unsafe { sys::sceUtilityLoadModule(module) };
        // 0x80111102: loaded before.
        if code < 0 && code as u32 != 0x8011_1102 {
            fail(11, code);
            return false;
        }
    }
    true
}

/// The thread is alive and enters `step`.
fn stage(step: usize) {
    STAGE.store(step, Ordering::Relaxed);
    BEAT.fetch_add(1, Ordering::Release);
}

/// The injected fault: a call that never returns.
fn hang() {
    loop {
        // SAFETY: sleeps the calling thread.
        unsafe { sys::sceKernelDelayThread(100_000) };
    }
}

/// The music's decoder keeps `AvCodec`.
fn unload_modules() {
    // SAFETY: unloads what `load_modules` loaded.
    unsafe { sys::sceUtilityUnloadModule(sys::Module::AvMpegBase) };
}

/// Draws the film where `list` holds its picture, and gives the draws that lie over it. A film
/// without a picture, and a list without a film, leave `list` as it is.
pub(crate) fn paint(list: &[Draw]) -> &[Draw] {
    let film = list.iter().position(|draw| {
        matches!(
            draw,
            Draw::Video {
                source: Video::Backdrop,
                ..
            }
        )
    });
    let Some(at) = film else {
        return list;
    };
    let pictures = SHOWING.load(Ordering::Relaxed);
    let Draw::Video { rect, .. } = &list[at] else {
        return list;
    };
    if pictures != 0 {
        // SAFETY: an open list's frame; the picture is not written while this list is queued.
        unsafe { quad(pictures as *const u8, *rect) };
    }
    &list[at + 1..]
}

#[repr(C)]
struct Corner {
    u: f32,
    v: f32,
    x: f32,
    y: f32,
    z: f32,
}

/// Texels across one strip: the GE's texture cache holds little more.
const STRIP: usize = 32;
const WIDE: usize = 480;
const STRIPS: usize = WIDE.div_ceil(STRIP);

unsafe fn quad(picture: *const u8, [x, y, wide, high]: [f32; 4]) {
    // SAFETY: the caller's open list, whose memory the corners are written to.
    unsafe {
        let Some(block) = gu::memory(2 * STRIPS * core::mem::size_of::<Corner>()) else {
            return;
        };
        let corners = block.cast::<Corner>();
        let scale = [wide / WIDE as f32, high / ROWS as f32];
        for strip in 0..STRIPS {
            let (from, to) = (
                (strip * STRIP) as f32,
                ((strip + 1) * STRIP).min(WIDE) as f32,
            );
            for (corner, (u, v)) in [(from, 0.0), (to, ROWS as f32)].into_iter().enumerate() {
                corners.add(strip * 2 + corner).write(Corner {
                    u,
                    v,
                    x: x + u * scale[0],
                    y: y + v * scale[1],
                    z: 0.0,
                });
            }
        }
        sys::sceGuDisable(GuState::Blend);
        sys::sceGuDisable(GuState::DepthTest);
        sys::sceGuDisable(GuState::AlphaTest);
        sys::sceGuEnable(GuState::Texture2D);
        sys::sceGuTexMode(TexturePixelFormat::Psm5650, 0, 0, 0);
        sys::sceGuTexImage(
            sys::MipmapLevel::None,
            STRIDE as i32,
            STRIDE as i32,
            STRIDE as i32,
            picture.cast(),
        );
        sys::sceGuTexFlush();
        sys::sceGuTexFunc(sys::TextureEffect::Replace, sys::TextureColorComponent::Rgb);
        if scale == [1.0, 1.0] {
            sys::sceGuTexFilter(sys::TextureFilter::Nearest, sys::TextureFilter::Nearest);
        } else {
            sys::sceGuTexFilter(sys::TextureFilter::Linear, sys::TextureFilter::Linear);
        }
        sys::sceGuDrawArray(
            GuPrimitive::Sprites,
            VertexType::TEXTURE_32BITF | VertexType::VERTEX_32BITF | VertexType::TRANSFORM_2D,
            (2 * STRIPS) as i32,
            core::ptr::null(),
            corners.cast::<c_void>(),
        );
        sys::sceGuEnable(GuState::DepthTest);
    }
}

fn fail(step: usize, code: i32) {
    CODE.store(code, Ordering::Relaxed);
    FAILED.store(step, Ordering::Release);
}

unsafe extern "C" fn feed(data: *mut c_void, packets: i32, param: *mut c_void) -> i32 {
    // SAFETY: the decoder gives the room for `packets`, and `param` is the `Source` of the
    // thread that is making this call.
    unsafe {
        let source = &mut *param.cast::<Source>();
        for packet in 0..packets as usize {
            core::ptr::copy_nonoverlapping(
                source.film.add(source.base + source.at * PACKET),
                data.cast::<u8>().add(packet * PACKET),
                PACKET,
            );
            source.at = (source.at + 1) % source.packets;
        }
    }
    packets
}

unsafe extern "C" fn film_thread(_: usize, argument: *mut c_void) -> i32 {
    // SAFETY: the argument is the pointer `spawn` passed, the thread's until it returns.
    let work = unsafe { &mut *(argument.cast::<usize>().read() as *mut Work) };
    // Its own thread's register, as the main thread's.
    crate::mask_float_traps();
    stage(11);
    if FAULT.load(Ordering::Relaxed) == HANG_AT_LOAD {
        hang();
    }
    if load_modules() {
        let began = crate::now();
        if read(work) {
            READ_TOOK.store(crate::now().wrapping_sub(began), Ordering::Relaxed);
            decode(work);
        }
        unload_modules();
    }
    0
}

fn read(work: &mut Work) -> bool {
    // SAFETY: a nul ends the path; the film's buffer is as long as what is read into it.
    unsafe {
        stage(1);
        let file = sys::sceIoOpen(work.path.as_ptr(), sys::IoOpenFlags::RD_ONLY, 0);
        if file.0 < 0 {
            fail(1, file.0);
            return false;
        }
        sys::sceIoLseek(file, work.offset as i64, sys::IoWhence::Set);
        let mut got = 0;
        while got < work.film.len() && !STOP.load(Ordering::Acquire) {
            stage(2);
            let wanted = (work.film.len() - got).min(CHUNK);
            let read = sys::sceIoRead(file, work.film.as_mut_ptr().add(got).cast(), wanted as u32);
            if read <= 0 {
                fail(2, read);
                break;
            }
            got += read as usize;
        }
        sys::sceIoClose(file);
        got == work.film.len()
    }
}

/// Where the film starts for a player at `from`: the last key picture at or before it.
fn start_at(work: &mut Work) -> Option<(usize, usize)> {
    let Ok(header) = pmf::Header::parse(&work.film) else {
        return None;
    };
    let base = header.stream_offset as usize;
    let end = base + header.stream_size as usize;
    if end > work.film.len() || header.stream_size < PACKET as u32 {
        return None;
    }
    let mut keys = [(0, 0); MOST_KEYS];
    let mut count = 0;
    let from = work.from_frame;
    pmf::key_pictures(&work.film[base..end], |key| {
        if key.frame <= from && count < MOST_KEYS {
            keys[count] = (key.frame, key.offset);
            count += 1;
        }
    });
    let (frame, offset) = if count == 0 { (0, 0) } else { keys[count - 1] };
    work.source = Source {
        film: work.film.as_ptr(),
        base,
        packets: header.stream_size as usize / PACKET,
        at: offset / PACKET,
    };
    FRAMES.store(header.expected_frame_count() as u32, Ordering::Release);
    Some((frame, offset))
}

fn decode(work: &mut Work) {
    stage(3);
    let began = crate::now();
    let Some((frame, _)) = start_at(work) else {
        fail(3, 0);
        return;
    };
    SCAN_TOOK.store(crate::now().wrapping_sub(began), Ordering::Relaxed);
    STARTED_AT.store(frame as u32, Ordering::Release);
    // SAFETY: the sizes of the memory are what the library asked for; the handle is the word
    // `Work` holds, which the crate's type names by its address.
    unsafe {
        stage(12);
        let ring = sys::sceMpegRingbufferQueryMemSize(PACKETS as i32);
        let mpeg = sys::sceMpegQueryMemSize(0);
        if !(1..=RING_BYTES as i32).contains(&ring) || !(1..=MPEG_BYTES as i32).contains(&mpeg) {
            fail(12, ring.max(mpeg));
            return;
        }
        stage(4);
        let code = sys::sceMpegInit();
        if code != 0 {
            fail(4, code);
            return;
        }
        decode_with(work);
        sys::sceMpegFinish();
    }
}

unsafe fn decode_with(work: &mut Work) {
    // SAFETY: as `decode`.
    unsafe {
        stage(5);
        let code = sys::sceMpegRingbufferConstruct(
            &mut work.ring,
            PACKETS as i32,
            work.ring_memory.at.cast(),
            work.ring_memory.layout.size() as i32,
            Some(feed),
            (&raw mut work.source).cast(),
        );
        if code != 0 {
            fail(5, code);
            return;
        }
        stage(6);
        let handle: sys::SceMpeg = core::mem::transmute(&raw mut work.handle);
        let code = sys::sceMpegCreate(
            handle,
            work.mpeg_memory.at.cast(),
            work.mpeg_memory.layout.size() as i32,
            &mut work.ring,
            STRIDE as i32,
            0,
            0,
        );
        if code != 0 {
            fail(6, code);
        } else {
            play(work, handle);
            sys::sceMpegDelete(handle);
        }
        sys::sceMpegRingbufferDestruct(&mut work.ring);
    }
}

unsafe fn play(work: &mut Work, handle: sys::SceMpeg) {
    // SAFETY: as `decode`; the decoder is one thread's.
    unsafe {
        stage(7);
        let stream = sys::sceMpegRegistStream(handle, 0, 0);
        if core::mem::transmute::<sys::SceMpegStream, usize>(stream) == 0 {
            fail(7, 0);
            return;
        }
        stage(8);
        let es = sys::sceMpegMallocAvcEsBuf(handle);
        if es.is_null() {
            fail(8, 0);
        } else {
            let mut code = sys::sceMpegInitAu(handle, es, &mut work.au);
            if code == 0 {
                let mut mode = sys::SceMpegAvcMode {
                    unk0: -1,
                    pixel_format: sys::DisplayPixelFormat::Psm5650,
                };
                code = sys::sceMpegAvcDecodeMode(handle, &mut mode);
            }
            if code == 0 {
                pictures(work, handle, stream);
            } else {
                fail(8, code);
            }
            sys::sceMpegFreeAvcEsBuf(handle, es);
        }
        sys::sceMpegUnRegistStream(handle, stream);
    }
}

/// The pictures, at the pace [`WANTED`] asks, until [`STOP`].
unsafe fn pictures(work: &mut Work, handle: sys::SceMpeg, stream: sys::SceMpegStream) {
    let mut empty_since = None;
    // SAFETY: as `decode`.
    unsafe {
        while !STOP.load(Ordering::Acquire) {
            stage(10);
            if LATEST.load(Ordering::Relaxed) != NONE
                && DECODED.load(Ordering::Relaxed) >= WANTED.load(Ordering::Acquire)
            {
                sys::sceKernelDelayThread(2_000);
                continue;
            }
            let taken = [
                LATEST.load(Ordering::Acquire),
                CHOSEN.load(Ordering::Acquire),
                FLYING.load(Ordering::Acquire),
            ];
            let Some(into) = (0..BUFFERS as i32).find(|buffer| !taken.contains(buffer)) else {
                sys::sceKernelDelayThread(1_000);
                continue;
            };
            let free = sys::sceMpegRingbufferAvailableSize(&mut work.ring);
            if free > 0 {
                sys::sceMpegRingbufferPut(&mut work.ring, free, free);
            }
            let mut attribute = 0;
            let code = sys::sceMpegGetAvcAu(handle, stream, &mut work.au, &mut attribute);
            if code != 0 {
                let now = sys::sceKernelGetSystemTimeLow();
                if now.wrapping_sub(*empty_since.get_or_insert(now)) > 2_000_000 {
                    fail(9, code);
                    return;
                }
                sys::sceKernelDelayThread(1_000);
                continue;
            }
            empty_since = None;
            let mut picture = work.pictures.at.add(into as usize * PICTURE);
            let mut got = 0;
            let began = sys::sceKernelGetSystemTimeLow();
            match FAULT.load(Ordering::Relaxed) {
                HANG_DECODING if DECODED.load(Ordering::Relaxed) >= 30 => hang(),
                SLOW => {
                    sys::sceKernelDelayThread(200_000);
                }
                _ => {}
            }
            let code = sys::sceMpegAvcDecode(
                handle,
                &mut work.au,
                STRIDE as i32,
                (&raw mut picture).cast(),
                &mut got,
            );
            let took = sys::sceKernelGetSystemTimeLow().wrapping_sub(began);
            if code != 0 {
                fail(10, code);
                return;
            }
            DECODE_TOTAL.fetch_add(took, Ordering::Relaxed);
            DECODE_WORST.fetch_max(took, Ordering::Relaxed);
            DECODED.fetch_add(1, Ordering::Release);
            if got != 0 {
                LATEST.store(into, Ordering::Release);
            }
        }
    }
}
