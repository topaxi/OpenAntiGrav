//! Movie playback: demux here, decode in process as it plays.
//!
//! A `.PMF` holds H.264 video and ATRAC3+ audio, a PS2 `.PSS` MPEG-2 and PCM,
//! an `.IPF` IPU pictures, HD's `.bik` Bink and 2048's `.mp4` H.264. The
//! containers are ours to read ([`oag_video`]); the codecs are FFmpeg's
//! `libavcodec`, linked and fed one packet per picture by [`libav`] as the
//! movie plays, with no transcode and no cache
//! ([ADR-0105](../../../docs/architecture/adr/0105-movies-decode-in-process-as-they-play.md)).
//! A movie `libav` refuses has no picture, logged as an error
//! ([ADR-0106](../../../docs/architecture/adr/0106-no-build-needs-the-ffmpeg-executable.md));
//! the web has the browser's own H.264 decoder (`webcodecs`).
//!
//! With no decoder at all, playback still happens: the player advances its
//! frame counter over the movie's real duration and the renderer draws the black
//! backdrop the `LogoFMV` screen puts behind the movie anyway. That keeps the
//! **sequencing** faithful, which is what the intro state machine actually
//! depends on, and it is honest about having no picture.
//!
//! # Three pieces, and which thread each runs on
//!
//! | | What it is | Thread |
//! | --- | --- | --- |
//! | `oag_ui::frontend::Player` | A frame counter and the pacing rules. No pixels. | The one that ticks |
//! | [`FrameStore`] | One synchronous `read_frame`, straight off the decoder. | Whoever calls it |
//! | [`Feed`] | A [`FrameStore`] on a worker thread, decoding ahead into a ring. | Its own |
//!
//! `Player` and [`Feed`] are deliberately separate and talk only through a
//! **position** - see `Player::position`. The player says where playback has
//! got to; the feed says which decoded frames it has. Nothing about the feed
//! feeds back into the player, which is what makes moving the decode off the
//! render thread safe - see [ADR-0010](../../../docs/architecture/adr/0010-movie-decode-thread.md).
//!
//! See `docs/architecture/frontend-boot.md`.

mod bink;
mod container_audio;
#[cfg(oag_libavcodec)]
pub mod libav;
mod mp4;
mod mpeg2_ps;
#[cfg(any(target_arch = "wasm32", test))]
mod planes;
mod screen;
mod track;
#[cfg(target_arch = "wasm32")]
mod webcodecs;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use anyhow::{Context, Result, anyhow, bail};
use log::{error, warn};
use oag_present::perf;
use oag_video::{bik, ipf, pmf};

pub use screen::opener as screen_opener;
pub use track::MovieAudio;
use track::movie_audio;
// `FRAME_RATE`/`PS2_DISPLAY_ASPECT` moved to `oag_ui::frontend::player` with
// `Player`: both are timing/shape constants a movie is *played* at, not part
// of decoding one, and `Player` is the part of this file the front end talks
// to. See that module's own doc for why the split falls there.
use oag_ui::frontend::{FRAME_RATE, PS2_DISPLAY_ASPECT};

/// The shape of one decoded picture: planar 8-bit 4:2:0, chroma at half
/// resolution in both axes, rounded up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// Luma width in samples, and the frame width in pixels.
    pub width: u32,
    /// Luma height in samples, and the frame height in pixels.
    pub height: u32,
    /// Chroma plane width in samples.
    pub chroma_width: u32,
    /// Chroma plane height in samples.
    pub chroma_height: u32,
}

impl Geometry {
    /// The geometry of a `width` by `height` 4:2:0 picture.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            chroma_width: width.div_ceil(2),
            chroma_height: height.div_ceil(2),
        }
    }

    /// Bytes in the luma plane.
    #[must_use]
    pub fn luma_len(&self) -> usize {
        (self.width * self.height) as usize
    }

    /// Bytes in each chroma plane.
    #[must_use]
    pub fn chroma_len(&self) -> usize {
        (self.chroma_width * self.chroma_height) as usize
    }

    /// Bytes in a whole picture: luma followed by both chroma planes.
    #[must_use]
    pub fn frame_len(&self) -> usize {
        self.luma_len() + 2 * self.chroma_len()
    }
}

/// A movie that has been demuxed, with its decoder.
#[derive(Debug)]
pub struct Movie {
    /// The PSMF header, for a `.PMF`. `None` for the PS2's loose files: a raw
    /// MPEG-2 program stream (`.PSS`, see [`open_mpeg2_ps`]) carries no such
    /// header, and an `.IPF` has one of its own shape (see [`open_ipuf`]).
    pub header: Option<pmf::Header>,
    /// Frames measured by counting H.264 access units for a `.PMF` or coded
    /// pictures for a raw MPEG-2 program stream, or read straight off the
    /// container's own header for the rest.
    pub frame_count: usize,
    /// Video width in pixels.
    pub width: u32,
    /// Video height in pixels.
    pub height: u32,
    /// The rate this movie presents frames at. A `.PMF` is always
    /// [`FRAME_RATE`]; a PS2 `.PSS` carries its own in its sequence header.
    pub frame_rate: (u64, u64),
    /// The picture's intended display aspect ratio, as `(width, height)`.
    ///
    /// A `.PMF`'s pixels are square, so this is just `(width, height)` and
    /// changes nothing. The PS2's containers are neither their own shape nor
    /// their tag's - `INTRO512.PSS` is a square 512x512 declaring 4:3 - and are
    /// drawn at [`PS2_DISPLAY_ASPECT`], the frame they were cut to fill, which
    /// is measured off the picture rather than read off the stream.
    pub display_aspect: (u32, u32),
    /// [`fingerprint`] of the bytes this was opened from; `None` where they were not read.
    pub fingerprint: Option<u64>,
    /// The movie's pictures, when a decoder took it.
    pub frames: Option<FrameStore>,
    /// Why there is no picture, when there is none.
    pub no_picture_reason: Option<String>,
    /// The movie's own ATRAC3+ track, undecoded.
    ///
    /// `None` on a movie with no audio stream - which `Backdrop.PMF` is, and it
    /// is the movie that plays most - and on the PS2's two containers, neither
    /// of which carries one. Decoding it is [`MovieAudio::decode`]'s job and
    /// deliberately not this module's: see [`MovieAudio`].
    pub audio: Option<MovieAudio>,
}

/// Pixel format a decoded [`VideoFrame`]'s planes are laid out in.
///
/// `I420` is the only variant produced by anything in this file today, but a
/// hardware decoder's native output is commonly
/// `Nv12` (interleaved chroma), and this exists so a future [`VideoDecoder`]
/// can report what it actually decoded instead of being forced to
/// deinterleave before it can report anything. Nothing here converts one into
/// the other: that is each implementation's own job, which is what keeps
/// `video.wesl` at one format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PixelFormat {
    /// Planar 4:2:0: Y, then U, then V, each tightly packed.
    #[default]
    I420,
    /// Semi-planar 4:2:0: Y, then interleaved UV, tightly packed. Not
    /// produced by anything in this file yet.
    Nv12,
    /// Packed RGBA8, what the track screens take (`screen`).
    Rgba8,
}

/// One decoded frame: its pixel format, its shape, and its bytes.
///
/// Tightly packed in format order (`I420`: Y, U, V; `Nv12`: Y, UV) - no
/// stride padding. `Renderer::upload_frame` is the only reader.
#[derive(Debug, Clone, Default)]
pub struct VideoFrame {
    /// How `bytes` is laid out.
    pub format: PixelFormat,
    /// Luma width in samples, and the frame width in pixels.
    pub width: u32,
    /// Luma height in samples, and the frame height in pixels.
    pub height: u32,
    /// Chroma plane width in samples.
    pub chroma_width: u32,
    /// Chroma plane height in samples.
    pub chroma_height: u32,
    /// The plane data.
    pub bytes: Vec<u8>,
}

/// Something that can decode a movie's frames, in order, by index.
///
/// `libavcodec` in process ([`libav`]) and the browser's WebCodecs implement
/// it. The trait exists so [`FrameStore`] can
/// hold a decoder without knowing which one, the same way `oag-disc`'s `SectorSource` trait lets a
/// `DiscImage` hold a sector source without knowing whether it is a CHD or a
/// raw ISO.
///
/// `Debug` is a supertrait for the same reason `SectorSource` makes it one: a
/// blanket `Debug` for `Box<dyn VideoDecoder>` would overlap the standard
/// library's impl for `Box<T: Debug>`, so every implementor derives or writes
/// its own instead. `Send` is a supertrait because [`Feed::spawn`] moves the
/// decoder onto a worker thread.
pub trait VideoDecoder: std::fmt::Debug + Send {
    /// A short, human-readable name for what is actually decoding -
    /// `"libavcodec"`, `"WebCodecs"`. Exists for the `dev` performance overlay (see
    /// [`oag_present::perf`]), so a player or a screenshot can tell which tier
    /// served a given movie without reading a log.
    fn label(&self) -> &'static str;

    /// The frame shape this decoder produces.
    fn geometry(&self) -> Geometry;

    /// The stream's codec, `None` where the decoder does not say. For the `dev` overlay.
    fn codec(&self) -> Option<&'static str> {
        None
    }

    /// The size the stream is coded at, which [`Self::geometry`] may have scaled.
    fn coded_size(&self) -> (u32, u32) {
        (self.geometry().width, self.geometry().height)
    }

    /// Whether [`Self::frame`] returns with the picture decoded, so that its time is the
    /// decode's. An asynchronous decoder's is only a poll.
    fn blocks_on_decode(&self) -> bool {
        true
    }

    /// How many frames the movie holds.
    fn len(&self) -> usize;

    /// Whether the movie holds no frames at all.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Decodes frame `index` into `out`.
    ///
    /// `out`'s format and geometry are set as soon as decoding starts, before
    /// this can fail, so a caller that reuses one `VideoFrame` across many
    /// calls never sees stale metadata beside a fresh error - only `out.bytes`
    /// is unspecified when this returns `Err`.
    ///
    /// Playback here is always forwards, or a rewind to frame zero on a loop
    /// (see [`frame_at`]), so an implementation is free to treat `index`
    /// sequentially rather than supporting true random access.
    fn frame(&mut self, index: usize, out: &mut VideoFrame) -> Result<()>;

    /// Drops decoder state and starts again from frame zero.
    fn rewind(&mut self);
}

/// What [`VideoDecoder::frame`] fails with when the frame is not decoded *yet*.
///
/// Only an asynchronous decoder returns it (the browser's WebCodecs, in
/// `webcodecs.rs`), and only the web's inline [`Feed`] sees it: that feed polls
/// once a frame instead of blocking a thread, and retries the same position on
/// its next poll. It is not a failure, so it never marks a feed failed.
#[derive(Debug)]
pub struct Pending;

impl std::fmt::Display for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the frame is not decoded yet")
    }
}

impl std::error::Error for Pending {}

/// A movie, decoded a frame at a time.
///
/// Playback is sequential, so this decodes forward and only rewinds when asked
/// for a frame it has already passed - which is what a looping movie like the
/// menu backdrop does at every wrap.
///
/// **Every call here blocks for as long as the decode takes**, which on the PSP
/// backdrop is anything from 0.03 ms to 30 ms. That is fine off the render
/// thread - a headless capture wanting one exact frame, or the worker inside a
/// [`Feed`] - and is why anything drawing in a loop uses a [`Feed`] instead.
#[derive(Debug)]
pub struct FrameStore {
    /// What errors name the movie by: its key and its decoder.
    path: PathBuf,
    source: Box<dyn VideoDecoder>,
    /// How many frames the movie plays.
    pub len: usize,
    /// Bytes in the luma plane.
    pub luma_len: usize,
    /// Bytes in each chroma plane.
    pub chroma_len: usize,
    /// Chroma plane width in samples.
    pub chroma_width: u32,
    /// Chroma plane height in samples.
    pub chroma_height: u32,
}

impl FrameStore {
    /// Decodes frame `index` into `out`.
    pub fn read_frame(&mut self, index: usize, out: &mut VideoFrame) -> Result<()> {
        self.source
            .frame(index, out)
            .with_context(|| format!("decoding frame {index} of {}", self.path.display()))
    }

    /// What errors name the movie by.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What is actually decoding this movie, as [`VideoDecoder::label`] says.
    /// See [`VideoDecoder::label`].
    #[must_use]
    pub fn decoder_label(&self) -> &'static str {
        self.source.label()
    }
}

/// One decoded frame, and where in the playback order it belongs.
///
/// `position` is the [`oag_ui::frontend::Player::position`] this frame is the picture for, and it
/// is what a consumer compares against. `index` is the frame's index *within the
/// movie* and is only the same number until a loop wraps.
#[derive(Debug)]
pub struct Frame {
    /// How many frames into playback this one is, counting every loop.
    pub position: u64,
    /// Which frame of the movie it is, counting from zero.
    pub index: usize,
    /// The decoded picture.
    pub picture: VideoFrame,
}

/// Which frame of a `len`-frame movie is the picture at `position`.
///
/// A loop wraps: position 270 of a 270-frame movie is frame 0 again, which is
/// exactly what makes the wrap cheap. A decoder rewinding to frame 0
/// costs a flush plus **one** frame's decode, because frame 0 is the
/// very next frame wanted - unlike a seek backwards into the middle of a movie,
/// which has to re-decode everything before it.
///
/// `None` means a movie that does not repeat has run out: the intro ends rather
/// than starting again.
fn frame_at(position: u64, len: usize, repeat: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if repeat {
        // `len` came from a `usize`, so the remainder fits one.
        Some((position % len as u64) as usize)
    } else {
        usize::try_from(position).ok().filter(|&index| index < len)
    }
}

/// How many decoded frames a [`Feed`] keeps ahead of the playhead.
///
/// Four, which at 30 Hz is 133 ms of slack against a worst case of 30 ms - so a
/// frame is essentially always waiting - and at 480x272 costs 4 x 196 KB, or
/// 784 KB. The PS2's 512x512 backdrop is 393 KB a frame and so 1.5 MB. Both are
/// noise next to the 52 MB and 2.7 s stall that decoding the whole movie into
/// RAM up front would cost.
///
/// It is a **bound**, not a target: the worker fills the ring and then parks, so
/// this is also what stops a decoder that runs at 900 frames a second from
/// racing thirty seconds ahead of a movie played at 30.
const LOOKAHEAD: usize = 4;

/// The decoded frames a [`Feed`]'s worker has run ahead by, oldest first.
///
/// Pure and threading-free on purpose: everything that decides *which* frame is
/// shown lives here and is unit-tested, and the worker around it is a thin shell
/// - the same split `display::viewport` and `upscale::target_size` use.
#[derive(Debug)]
struct Ring {
    slots: VecDeque<Frame>,
    capacity: usize,
}

impl Ring {
    fn new(capacity: usize) -> Self {
        Self {
            slots: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// Whether the worker should park rather than decode another frame.
    fn is_full(&self) -> bool {
        self.slots.len() >= self.capacity
    }

    fn push(&mut self, frame: Frame) {
        self.slots.push_back(frame);
    }

    fn clear(&mut self) {
        self.slots.clear();
    }

    /// The newest frame at or before `position`, dropping anything older.
    ///
    /// Three cases, and each is a policy rather than an accident:
    ///
    /// - **Nothing decoded that far yet** - `None`. The caller keeps the picture
    ///   it last uploaded. A held frame is a frame late; an empty one is a green
    ///   rectangle, because zeroed I420 planes are not black.
    /// - **Exactly the frame asked for** - it comes back, and the ring is that
    ///   much emptier, which is what lets the worker decode another.
    /// - **The playhead jumped** - a slow frame can move it several frames on.
    ///   Everything skipped over is dropped and the *newest* frame at or before
    ///   the playhead comes back, so playback never runs backwards and never
    ///   drifts behind by more than it has to.
    fn take_upto(&mut self, position: u64) -> Option<Frame> {
        let mut newest = None;
        while self
            .slots
            .front()
            .is_some_and(|frame| frame.position <= position)
        {
            newest = self.slots.pop_front();
        }
        newest
    }
}

/// What a [`Feed`]'s worker and its consumer share.
#[derive(Debug)]
struct State {
    ring: Ring,
    /// The position the worker will decode next.
    next: u64,
    /// Bumped by [`Feed::restart`].
    ///
    /// A restart can land while the worker is up to 30 ms into a decode, and the
    /// frame that decode produces belongs to the playback that was abandoned. The
    /// worker re-reads the epoch after decoding and **throws the frame away** if
    /// it moved, so a stale frame can never be pushed at a position the new
    /// playback will later ask for. Without this the *second* time the menus
    /// open is wrong and the first time is fine, which is the worst shape a bug
    /// can have.
    epoch: u64,
    /// Why decoding stopped, when it did. Taken by the consumer, reported once.
    error: Option<String>,
    /// That decoding stopped, which outlives [`State::error`] being taken.
    ///
    /// Two fields for one event because they answer different questions and have
    /// different lifetimes: `error` is a message to report **once**, and this is
    /// the fact the worker parks on **forever**. Folding them into one would mean
    /// `take_error` silently put the worker back to work on a decoder that had
    /// already failed - which happens to be harmless today only because nothing
    /// notifies the condvar there, and a correctness argument that rests on a
    /// missing `notify` is not one.
    failed: bool,
    /// Set when a movie that does not repeat has been decoded to its end.
    done: bool,
    /// Set by [`Feed::drop`], so the worker returns instead of waiting.
    stop: bool,
}

/// A [`FrameStore`] on a worker thread, decoding ahead of the playhead.
///
/// # Why this exists
///
/// Decoding a frame takes up to 30 ms and drawing one has 4 ms to spare at 240
/// frames a second, so the two cannot be the same thread. The worker decodes
/// forward into a ring of [`LOOKAHEAD`] frames and parks when it is full;
/// whoever is drawing asks for *the newest frame at or before* the position the
/// [`oag_ui::frontend::Player`] has reached, uploads it if there is one, and keeps the frame it
/// already has if there is not.
///
/// # Why it is safe against the determinism rules
///
/// `docs/architecture/determinism.md` requires the simulation to be
/// single-threaded, and this does not touch it. The feed is **write-only toward
/// the GPU**: a [`oag_ui::frontend::Player`] hands it a position and it hands back pixels. Nothing
/// it produces is ever read back into sequencing - the intro's state machine
/// compares [`oag_ui::frontend::Player::frames_produced`] against its own 144, 231 and 260, and
/// that number comes from the player whether a picture ever arrives or not. So
/// no simulation state, and no state the simulation reads, can depend on when a
/// decode finished. See
/// [ADR-0010](../../../docs/architecture/adr/0010-movie-decode-thread.md).
///
/// **What ADR-0019 changed, and what it did not.** That number no longer always
/// comes from a *fixed-timestep* `update`: a movie with a sounding track is
/// paced by [`oag_ui::frontend::Player::follow`] instead, so the sequencing of that movie now
/// depends on the audio device's clock. ADR-0010's argument survives unchanged,
/// because it is about the **decode** thread and this is not it - the feed still
/// cannot influence the player, and a decode that ran long still cannot move a
/// state transition. What is new is a second clock, not a second writer, and it
/// is not the renderer's. Headless runs are unaffected either way: with no
/// device the mixer is advanced by [`oag_sound::Audio::tick`] at exactly the
/// tick rate, so the two clocks are the same number.
#[derive(Debug)]
pub struct Feed {
    shared: Arc<Shared>,
    /// `None` only between [`Feed::drop`] taking it and the join finishing.
    worker: Option<std::thread::JoinHandle<()>>,
    /// How many frames the movie plays. Copied out of the [`FrameStore`] before
    /// it moved onto the worker, because the player needs it and the store is no
    /// longer reachable from here.
    len: usize,
    /// The store's [`FrameStore::decoder_label`], copied out for the same
    /// reason as `len` - the store itself is not reachable from here once
    /// the worker owns it.
    decoder_label: &'static str,
    /// Chroma plane width in samples, for the renderer's plane geometry.
    pub chroma_width: u32,
    /// Chroma plane height in samples, for the renderer's plane geometry.
    pub chroma_height: u32,
    /// Luma width in samples, and the frame width in pixels.
    pub width: u32,
    /// Luma height in samples, and the frame height in pixels.
    pub height: u32,
    /// The store and `repeat`, on the web, where there is no worker: the
    /// browser decodes asynchronously, and [`Feed::take_upto`] polls it.
    #[cfg(target_arch = "wasm32")]
    inline: (FrameStore, bool),
}

/// The mutex and the condition the worker parks on.
#[derive(Debug)]
struct Shared {
    /// What the `dev` overlay shows of this movie.
    stream: Arc<perf::video::Stream>,
    state: Mutex<State>,
    /// Signalled when the ring gains room, when a restart happens, and when the
    /// worker should stop. One condition rather than three: the worker re-checks
    /// all of them on every wake, so telling them apart would only be a way to
    /// miss one.
    wake: Condvar,
}

impl Feed {
    /// Moves `store` onto a worker thread and starts decoding.
    ///
    /// `repeat` is the movie's own nature rather than a setting: the menu
    /// backdrop loops and the intro does not, exactly as [`oag_ui::frontend::Player::new`] takes
    /// it. A feed that repeats never finishes; one that does not parks on the
    /// last frame with it still in the ring.
    ///
    /// `width` and `height` are the movie's, for the renderer's plane geometry.
    #[must_use]
    pub fn spawn(store: FrameStore, repeat: bool, width: u32, height: u32) -> Self {
        let len = store.len;
        let decoder_label = store.decoder_label();
        let stream = Arc::new(perf::video::Stream::new(
            store.source.codec(),
            store.source.coded_size(),
        ));
        let (chroma_width, chroma_height) = (store.chroma_width, store.chroma_height);
        let shared = Arc::new(Shared {
            stream,
            state: Mutex::new(State {
                ring: Ring::new(LOOKAHEAD),
                next: 0,
                epoch: 0,
                error: None,
                failed: false,
                done: false,
                stop: false,
            }),
            wake: Condvar::new(),
        });
        #[cfg(not(target_arch = "wasm32"))]
        let worker = std::thread::Builder::new()
            // Named so it is obvious in a debugger and in `top` which thread the
            // decode is on, this being the whole point of it existing.
            .name("movie-decode".to_string())
            .spawn({
                let shared = Arc::clone(&shared);
                move || decode_loop(&shared, store, len, repeat)
            })
            // A machine that cannot start a thread cannot run the game either,
            // and the alternative is threading a fallible constructor through
            // every caller for a case that does not happen.
            .expect("spawning the movie decode thread");

        Self {
            shared,
            #[cfg(not(target_arch = "wasm32"))]
            worker: Some(worker),
            #[cfg(target_arch = "wasm32")]
            worker: None,
            len,
            decoder_label,
            chroma_width,
            chroma_height,
            width,
            height,
            #[cfg(target_arch = "wasm32")]
            inline: (store, repeat),
        }
    }

    /// How many frames the movie plays.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// What is actually decoding this movie, as [`VideoDecoder::label`] says. Asking also
    /// makes this the stream the `dev` overlay's `VIDEO` row describes
    /// ([`perf::video::show`]): the caller asks about the movie it has on screen.
    #[must_use]
    pub fn decoder_label(&self) -> &'static str {
        perf::video::show(&self.shared.stream);
        self.decoder_label
    }

    /// Whether the movie plays no frames at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The newest decoded frame at or before `position`, or `None` for none yet.
    ///
    /// `None` is an ordinary answer and means *keep showing what you have*: see
    /// [`Ring::take_upto`] for why that is the only safe fallback.
    pub fn take_upto(&mut self, position: u64) -> Option<Frame> {
        #[cfg(target_arch = "wasm32")]
        pump(&self.shared, &mut self.inline.0, self.len, self.inline.1);
        let taken = {
            let mut state = self.lock();
            state.ring.take_upto(position)
        };
        // Only when something came out, because only then did the ring gain the
        // room the worker is parked waiting for.
        if taken.is_some() {
            self.shared.wake.notify_all();
        }
        taken
    }

    /// Puts playback back at position zero.
    ///
    /// Called when a [`oag_ui::frontend::Player`] is rebuilt at frame zero - opening the menus a
    /// second time - because the feed's positions and the player's have to share
    /// an origin or every comparison after the first open is meaningless.
    ///
    /// Cheap: the ring is dropped and the worker decodes frame 0, which is one
    /// decoder flush and one frame, not a walk through the movie.
    pub fn restart(&mut self) {
        {
            let mut state = self.lock();
            state.ring.clear();
            state.next = 0;
            state.epoch += 1;
            state.done = false;
            // `failed` is deliberately not cleared. A decoder that failed is not
            // retried: the failure is in the file, not in the moment, so a
            // restarted feed on a broken movie stays parked and the menus keep
            // whatever picture they had, rather than failing once per open.
        }
        self.shared.wake.notify_all();
    }

    /// Why decoding stopped, the once.
    ///
    /// Taken rather than borrowed: a decode failure is reported by whoever is
    /// drawing, and a frame loop that reported the same one sixty times a second
    /// would bury it.
    pub fn take_error(&mut self) -> Option<String> {
        self.lock().error.take()
    }

    /// The shared state, with a poisoned lock treated as a lost worker.
    ///
    /// The worker only panics if the decoder does, and then there is nothing
    /// left to decode with - so recovering the guard and carrying on with a ring
    /// that will never be refilled is strictly better than bringing the drawing
    /// thread down with it. The picture freezes; the game does not stop.
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        {
            let mut state = self.lock();
            state.stop = true;
        }
        self.shared.wake.notify_all();
        // Joined rather than detached so the `FrameStore` - a decoder and a
        // multi-megabyte blob - is definitely gone before the next feed opens
        // one, and so a worker cannot outlive the process's teardown.
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Decodes forward forever, parking whenever the ring is full.
///
/// Split out of [`Feed::spawn`] so the loop reads as a loop. It owns `store`
/// outright, which is the point: the only decoder is on this thread, and the
/// drawing thread has no way to reach it.
#[cfg(not(target_arch = "wasm32"))]
fn decode_loop(shared: &Shared, mut store: FrameStore, len: usize, repeat: bool) {
    let lock = || {
        shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };

    loop {
        // Claim the next position to decode, waiting while there is nothing to
        // do. The lock is released before decoding, so a 30 ms decode never
        // holds up the drawing thread's `take_upto`.
        let (epoch, position) = {
            let mut state = lock();
            loop {
                if state.stop {
                    return;
                }
                if !state.failed && !state.done && !state.ring.is_full() {
                    break (state.epoch, state.next);
                }
                state = shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        decode_step(shared, &mut store, len, repeat, epoch, position);
    }
}

/// Decodes into the ring until there is nothing to do or the decoder answers
/// [`Pending`]: the web's feed, which has no worker, from `take_upto`.
#[cfg(any(target_arch = "wasm32", test))]
fn pump(shared: &Shared, store: &mut FrameStore, len: usize, repeat: bool) {
    while claim(shared)
        .is_some_and(|(epoch, position)| decode_step(shared, store, len, repeat, epoch, position))
    {
    }
}

/// The position to decode next and its epoch, or `None` when there is nothing
/// to do: [`decode_loop`]'s wait condition, for the web's feed, which polls
/// rather than waits.
#[cfg(any(target_arch = "wasm32", test))]
fn claim(shared: &Shared) -> Option<(u64, u64)> {
    let state = shared
        .state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let idle = state.stop || state.failed || state.done || state.ring.is_full();
    (!idle).then_some((state.epoch, state.next))
}

/// Decodes the claimed `position` and pushes it; `false` when the decoder had
/// it [`Pending`], which is retried on the next poll.
fn decode_step(
    shared: &Shared,
    store: &mut FrameStore,
    len: usize,
    repeat: bool,
    epoch: u64,
    position: u64,
) -> bool {
    let lock = || {
        shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let Some(index) = frame_at(position, len, repeat) else {
        // A movie that does not repeat, decoded to its end. Its last frame
        // is still in the ring for whoever wants it.
        let mut state = lock();
        if state.epoch == epoch {
            state.done = true;
        }
        return true;
    };

    let mut picture = VideoFrame::default();
    let started =
        (perf::video::wanted() && store.source.blocks_on_decode()).then(web_time::Instant::now);
    let decoded = store.read_frame(index, &mut picture);
    if let Some(started) = started.filter(|_| decoded.is_ok()) {
        shared.stream.record(started.elapsed());
    }

    let mut state = lock();
    // Restarted while this was decoding: the frame belongs to playback that
    // no longer exists, so it is dropped rather than pushed. The next pass
    // round claims position 0 and `read_frame` rewinds by itself.
    if state.epoch != epoch {
        return true;
    }
    match decoded {
        Ok(()) => {
            state.ring.push(Frame {
                position,
                index,
                picture,
            });
            state.next = position + 1;
        }
        Err(e) if e.downcast_ref::<Pending>().is_some() => return false,
        Err(e) => {
            state.error = Some(format!("{e:#}"));
            state.failed = true;
        }
    }
    true
}

/// How much of a movie to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extent {
    /// Every frame.
    Whole,
    /// Only the first `n` frames.
    ///
    /// The intro state stops at frame 260 whatever the movie's length.
    Frames(usize),
}

impl Extent {
    fn limit(self, available: usize) -> usize {
        match self {
            Self::Whole => available,
            Self::Frames(n) => n.min(available),
        }
    }
}

/// How a caller wants a movie opened, beyond which frames of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Decode {
    /// Skip the picture entirely and report a picture-less movie instead -
    /// still with a correct frame count, width, height and frame rate, since
    /// those come from parsing the container rather than decoding it.
    pub no_video: bool,
}

/// What a movie load is doing, for a caller that is drawing a wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Opening the movie's decoder, which takes milliseconds.
    Decoding,
}

/// Where a movie load reports its [`Step`], for a caller that is drawing a wait.
///
/// `None` for the callers with nowhere to show one - a headless capture, the
/// ground-truth tests, `--dry-run` - which is also why this is a borrowed
/// callback rather than a channel: nothing is spawned to service it, and a
/// caller that passes `None` costs nothing at all.
pub type Watch<'a> = Option<&'a (dyn Fn(Step) + Sync)>;

/// Reports `step` if anyone is listening.
fn watched(watch: Watch<'_>, step: Step) {
    if let Some(watch) = watch {
        watch(step);
    }
}

/// The movie's first `wanted` pictures, decoded in process ([`libav`]).
///
/// A movie the decoder refuses has no picture and is logged as an error, once
/// per movie opened.
#[cfg(not(target_arch = "wasm32"))]
fn pictures(blob: &[u8], key: &str, wanted: usize, watch: Watch<'_>) -> Result<FrameStore> {
    watched(watch, Step::Decoding);
    #[cfg(oag_libavcodec)]
    return libav::frame_store(blob, key, wanted)
        .inspect_err(|e| error!("{key} will not decode, so it has no picture: {e:#}"));
    #[cfg(not(oag_libavcodec))]
    {
        let _ = (blob, wanted);
        error!("{key} has no picture: this build links no libavcodec");
        bail!("this build links no libavcodec")
    }
}

/// The web's [`pictures`]: the page's `libavcodec` module (ADR-0107), which
/// carries every picture codec but H.264. [`open_psmf`] and [`mp4::open`] hand
/// theirs to the browser's own WebCodecs instead. No `ffmpeg` to fall back on.
#[cfg(target_arch = "wasm32")]
fn pictures(blob: &[u8], key: &str, wanted: usize, watch: Watch<'_>) -> Result<FrameStore> {
    watched(watch, Step::Decoding);
    libav::frame_store(blob, key, wanted)
}

/// Opens a movie: its shape off the container, and a decoder for its pictures.
///
/// Dispatches on the blob's own magic rather than on which platform it came
/// from - a `.PMF`'s `PSMF` header, a raw MPEG-2 program stream's pack start
/// code, an `.IPF`'s `IPUF`, a `.bik`'s `BIK`, or a Wipeout 2048 `.mp4`'s
/// `ftyp` - because what a decode path needs to know is what the file is, not
/// what disc it happened to come off. Wipeout HD is what makes that more than
/// a tidy principle: its 37 `.bik` files are the first video this project
/// reads off a console that is not the one the container was written on, and
/// 2048's 26 `.mp4` files are the second.
///
/// `key` names the movie in logs. Nothing is written for it: a container-hosted
/// audio track is held as the packets cut out of `blob`.
pub fn open(
    blob: &[u8],
    key: &str,
    extent: Extent,
    how: Decode,
    watch: Watch<'_>,
) -> Result<Movie> {
    let mut movie = open_container(blob, key, extent, how, watch)?;
    let print = fingerprint(blob);
    log::debug!("movie {key}: fingerprint {print:016x}");
    movie.fingerprint = Some(print);
    Ok(movie)
}

/// Which file was opened, whatever it was asked for as: FNV-1a 64 over its length and its
/// first 64 KiB.
#[must_use]
pub fn fingerprint(blob: &[u8]) -> u64 {
    let head = &blob[..blob.len().min(0x1_0000)];
    let length = (blob.len() as u64).to_le_bytes();
    length
        .iter()
        .chain(head)
        .fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

fn open_container(
    blob: &[u8],
    key: &str,
    extent: Extent,
    how: Decode,
    watch: Watch<'_>,
) -> Result<Movie> {
    if blob.starts_with(pmf::MAGIC) {
        open_psmf(blob, key, extent, how, watch)
    } else if blob.starts_with(&mpeg2_ps::START_CODE) {
        mpeg2_ps::open(blob, key, extent, how, watch)
    } else if blob.starts_with(&ipf::MAGIC) {
        open_ipuf(blob, key, extent, how, watch)
    } else if bik::is_bink(blob) {
        bink::open(blob, key, extent, how, watch)
    } else if oag_video::mp4::is_mp4(blob) {
        mp4::open(blob, key, extent, how, watch)
    } else {
        let head = &blob[..blob.len().min(4)];
        bail!("{key} is not a movie container this build recognises (starts with {head:02x?})")
    }
}

/// Demuxes a `.PMF` and opens a decoder for its pictures.
fn open_psmf(
    blob: &[u8],
    key: &str,
    extent: Extent,
    how: Decode,
    watch: Watch<'_>,
) -> Result<Movie> {
    let header = pmf::Header::parse(blob).context("parsing the PSMF header")?;
    let video = header
        .video
        .context("this movie declares no video stream")?;

    let demuxed = pmf::demux(blob).context("demuxing the program stream")?;
    if demuxed.stray_bytes != 0 {
        // Not fatal, but it means the walk lost sync and the frame count below
        // is suspect, so it must be visible rather than swallowed.
        warn!(
            "{} byte(s) of {key} were not part of any pack or PES packet",
            demuxed.stray_bytes
        );
    }

    let frame_count = pmf::frame_count(&demuxed.video);
    let expected = header.expected_frame_count() as usize;
    // The header's duration and the elementary stream's access units are two
    // independent measurements of the same thing. Disagreeing by more than a
    // frame means one of them is being read wrong.
    if frame_count.abs_diff(expected) > 1 {
        warn!("{key} has {frame_count} access units but its duration implies {expected}");
    }

    let width = u32::from(video.width);
    let height = u32::from(video.height);

    // Unwrapped here rather than where it is played, because this is the only
    // place the demuxed packets exist: `pmf::demux` has been handing them over
    // to nothing since it was written, which is what ADR-0019 exists to end.
    // Undecoded, though - see `MovieAudio`.
    let audio = header
        .audio
        .and_then(|stream| movie_audio(&demuxed, stream, key));

    if how.no_video {
        return Ok(Movie {
            fingerprint: None,
            header: Some(header),
            frame_count,
            width,
            height,
            frame_rate: FRAME_RATE,
            display_aspect: (width, height),
            frames: None,
            no_picture_reason: Some("--no-video was given".to_string()),
            audio,
        });
    }

    let wanted = extent.limit(frame_count);

    // The web has no `libavcodec`, but its browser decodes H.264 itself: see
    // `webcodecs.rs`.
    #[cfg(target_arch = "wasm32")]
    let made = {
        let _ = watch;
        oag_video::chunks::Stream::annex_b(demuxed.video)
            .ok_or_else(|| anyhow!("{key} has no H.264 SPS"))
            .and_then(|stream| webcodecs::frame_store(stream, key, width, height, wanted))
    };
    #[cfg(not(target_arch = "wasm32"))]
    let made = pictures(blob, key, wanted, watch);
    let (frames, no_picture_reason) = match made {
        Ok(frames) => (Some(frames), None),
        Err(reason) => (None, Some(format!("{reason:#}"))),
    };
    Ok(Movie {
        fingerprint: None,
        header: Some(header),
        frame_count,
        width,
        height,
        frame_rate: FRAME_RATE,
        display_aspect: (width, height),
        frames,
        no_picture_reason,
        audio,
    })
}

/// The rate a PS2 `.IPF` backdrop is presented at, by declared width.
///
/// **An `IPUF` container declares no frame rate at all**, so this is inferred
/// rather than read, and the inference is the disc's own pairing:
/// `SCES_547.48`'s `FUN_0019b168` rewrites the front-end XML's
/// `Data\Movies\Backdrop.ipf` to `Data\Movies\bg512.ipf` or
/// `Data\Movies\bg640.ipf` on exactly the same global (`0x0027a85c`) that picks
/// `Intro512.pss` against `Intro640.pss` - and those two *do* declare their
/// rates, measured at 25/1 and 30000/1001. So `bg512` is the 50 Hz cut and
/// `bg640` the 60 Hz one - a player's answer, not a region: `refresh-mode.md`.
///
/// It checks out arithmetically as well: 225 frames at 25 Hz is 9.000 s and
/// 270 at 30000/1001 is 9.009 s, so the two cuts are the same nine-second loop.
/// Swapping the pairing would make one of them 10.8 s and the other 7.5 s.
///
/// See `docs/formats/ipf.md`.
fn backdrop_frame_rate(width: u32) -> (u64, u64) {
    if width == 640 {
        (30_000, 1001)
    } else {
        (25, 1)
    }
}

/// Opens a PS2 `.IPF` backdrop and a decoder for its pictures.
///
/// The container is [`oag_video::ipf`]: fixed-size slots around one IPU
/// frame each, and each slot is one packet for the decoder.
///
/// Width, height and frame count come from the container and are exact. The
/// frame rate does not, because there is none to read: see
/// [`backdrop_frame_rate`].
fn open_ipuf(
    blob: &[u8],
    key: &str,
    extent: Extent,
    how: Decode,
    watch: Watch<'_>,
) -> Result<Movie> {
    let parsed = ipf::parse(blob).map_err(|e| anyhow!("parsing {key} as an IPF: {e}"))?;
    let width = parsed.header.width;
    let height = parsed.header.height;
    let frame_count = parsed.len();
    let frame_rate = backdrop_frame_rate(width);

    if how.no_video {
        return Ok(Movie {
            fingerprint: None,
            header: None,
            frame_count,
            width,
            height,
            frame_rate,
            display_aspect: PS2_DISPLAY_ASPECT,
            frames: None,
            no_picture_reason: Some("--no-video was given".to_string()),
            audio: None,
        });
    }

    let (frames, no_picture_reason) = match pictures(blob, key, extent.limit(frame_count), watch) {
        Ok(frames) => (Some(frames), None),
        Err(reason) => (None, Some(format!("{reason:#}"))),
    };
    Ok(Movie {
        fingerprint: None,
        header: None,
        frame_count,
        width,
        height,
        frame_rate,
        display_aspect: PS2_DISPLAY_ASPECT,
        frames,
        no_picture_reason,
        audio: None,
    })
}

#[cfg(test)]
mod tests;
