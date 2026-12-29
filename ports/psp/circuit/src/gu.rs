//! The whole of the drawing API in use: plain `sceGu` calls behind a few functions.
//!
//! Vertices, indices and textures handed to the GE stay where they are for the run, in main
//! memory (written back once, `Gpu::flush`) or in video memory.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};

use alloc::vec::Vec;
use glam::Mat4;
use oag_console_pack as pack;
use psp::sys::{
    self, AlphaFunc, BlendFactor, BlendOp, ClearBuffer, DepthFunc, DisplayPixelFormat,
    DisplaySetBufSync, FrontFaceDirection, GuContextType, GuPrimitive, GuQueueMode, GuState,
    GuSyncBehavior, GuSyncMode, MatrixMode, MipmapLevel, ScePspFMatrix4, ScePspFVector4,
    ShadingModel, TextureColorComponent, TextureEffect, TextureFilter, TextureLevelMode,
    TexturePixelFormat, VertexType,
};

pub const WIDTH: i32 = 480;
pub const HEIGHT: i32 = 272;
/// Texels of one buffer row.
const STRIDE: i32 = 512;
/// Bytes of one 16-bit buffer, and where textures start: two of them and the depth buffer.
pub const BUFFER: usize = (STRIDE * HEIGHT) as usize * 2;
pub const TEXTURES_AT: usize = BUFFER * 3;
/// The side of the card's target, and its bytes at 16 bits.
const CARD: i32 = 128;
pub const CARD_BYTES: usize = (CARD * CARD) as usize * 2;

/// What the draw targets may take from the top of video memory.
pub const TARGET_ROOM: usize = 256 * 1024;

/// The video memory past the buffers, handed out from both ends until they meet: textures
/// from [`TEXTURES_AT`] up, draw targets from the top down.
#[allow(dead_code)] // not every program that draws asks for room
pub struct VideoRoom {
    bottom: usize,
    top: usize,
}

#[allow(dead_code)]
impl VideoRoom {
    pub fn new() -> Self {
        Self {
            bottom: TEXTURES_AT,
            top: video_bytes(),
        }
    }

    /// Where a draw target of `bytes` lies, or nothing when the two ends would meet or the
    /// targets would pass [`TARGET_ROOM`].
    pub fn target(&mut self, bytes: usize) -> Option<usize> {
        let floor = self.bottom.max(video_bytes().saturating_sub(TARGET_ROOM));
        let at = self.top.checked_sub(bytes).filter(|at| *at >= floor)?;
        self.top = at;
        Some(at)
    }

    /// Where a texture of `bytes` lies, or nothing when the two ends would meet.
    pub fn texture(&mut self, bytes: usize) -> Option<usize> {
        let at = self.bottom;
        let end = at.checked_add(bytes).filter(|end| *end <= self.top)?;
        self.bottom = end;
        Some(at)
    }

    /// What the draw targets have taken.
    pub fn targets(&self) -> usize {
        video_bytes() - self.top
    }
}

/// The video memory's size.
pub fn video_bytes() -> usize {
    // SAFETY: reads a constant of the machine.
    unsafe { sys::sceGeEdramGetSize() as usize }
}

/// Where `at` bytes into video memory lies, as the processor and the GE address it.
pub fn video_address(at: usize) -> u32 {
    // SAFETY: reads a constant of the machine.
    unsafe { sys::sceGeEdramGetAddr() as u32 + at as u32 }
}

/// The most indices one primitive command takes, a multiple of three.
const MOST: u32 = 65_535;

const LEVELS: [MipmapLevel; 8] = [
    MipmapLevel::None,
    MipmapLevel::Level1,
    MipmapLevel::Level2,
    MipmapLevel::Level3,
    MipmapLevel::Level4,
    MipmapLevel::Level5,
    MipmapLevel::Level6,
    MipmapLevel::Level7,
];

/// Words of one GE list. The fullest measured, a race, takes a quarter of it.
const WORDS: usize = 0x2_0000;
/// Room [`memory`] leaves for the commands that follow the vertices.
const SPARE: usize = 64 * 1024;

#[repr(C, align(16))]
struct List([u32; WORDS]);
/// The two lists of the two-list laps: one is built while the GE runs the other. A one-list
/// picture is built in the first, with the GE idle.
static mut PAIR: [List; 2] = [List([0; WORDS]), List([0; WORDS])];

/// The fullest a closed list has been, in bytes, and the draws [`memory`] refused.
static PEAK: AtomicU32 = AtomicU32::new(0);
static REFUSED: AtomicU32 = AtomicU32::new(0);

/// `bytes` of the open list for a draw's vertices, or `None`, and the draw counted, when the
/// list has no room for them.
///
/// # Safety
///
/// A list is open.
pub unsafe fn memory(bytes: usize) -> Option<*mut c_void> {
    // SAFETY: the caller's.
    unsafe {
        if sys::sceGuCheckList() as usize + bytes + SPARE > size_of::<List>() {
            REFUSED.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        Some(sys::sceGuGetMemory(bytes as i32))
    }
}

/// The fullest list so far and a list's size, in bytes, and the draws refused.
pub fn list_use() -> (u32, usize, u32) {
    (
        PEAK.load(Ordering::Relaxed),
        size_of::<List>(),
        REFUSED.load(Ordering::Relaxed),
    )
}

/// A texture as the GE is told of it.
pub struct Texture {
    width: u16,
    height: u16,
    format: pack::PspFormat,
    levels: Vec<*const u8>,
    lod_code: f32,
}

impl Texture {
    pub fn in_memory(source: &pack::PspTexture<'_>) -> Self {
        Self {
            width: source.width,
            height: source.height,
            format: source.format,
            lod_code: source.lod_code,
            levels: source
                .levels
                .iter()
                .take(LEVELS.len())
                .map(|level| level.as_ptr())
                .collect(),
        }
    }

    /// A copy `at` bytes into video memory.
    ///
    /// # Safety
    ///
    /// `at` is a multiple of 16, the levels fit after it, and nothing else uses that range.
    pub unsafe fn in_video(source: &pack::PspTexture<'_>, mut at: usize) -> Self {
        let mut texture = Self::in_memory(source);
        for (level, bytes) in texture.levels.iter_mut().zip(&source.levels) {
            // SAFETY: the caller's range; the second address bypasses the data cache.
            unsafe {
                let edram = sys::sceGeEdramGetAddr();
                let into = ((edram as usize + at) | 0x4000_0000) as *mut u8;
                core::ptr::copy_nonoverlapping(bytes.as_ptr(), into, bytes.len());
                *level = edram.add(at);
            }
            at += bytes.len().next_multiple_of(16);
        }
        texture
    }

    /// Bytes [`Texture::in_video`] takes.
    pub fn bytes(source: &pack::PspTexture<'_>) -> usize {
        source
            .levels
            .iter()
            .map(|level| level.len().next_multiple_of(16))
            .sum()
    }
}

/// Microseconds of one frame's work, and the display list it took.
#[derive(Clone, Copy, Default)]
pub struct Times {
    /// Building the list. The GE runs it as it grows.
    pub build: u32,
    /// Waiting for the GE after the list was closed.
    pub wait: u32,
    /// Waiting for the screen's blank, with two lists.
    pub blank: u32,
    /// With two lists, the GE's time for the frame before: from handing it over to its end.
    pub ge: u32,
    pub list_bytes: u32,
    /// With [`Gpu::submit_paced`], for how many blanks the picture before the one just
    /// finished was on the screen; zero where that is not known.
    pub shown: u32,
}

/// When the GE last finished a list, and when the queued one was handed over.
static FINISHED: AtomicU32 = AtomicU32::new(0);

/// The buffer the GE's interrupt shows when the list is done, as its place in video memory
/// and one, or zero for none; and the count of blanks when a buffer was last shown.
static SHOW: AtomicU32 = AtomicU32::new(0);
static SHOWN_AT: AtomicU32 = AtomicU32::new(0);

/// Runs in the GE's interrupt at a list's end.
extern "C" fn finished(_: i32, _: *mut c_void) {
    // SAFETY: reads the clock.
    FINISHED.store(
        unsafe { sys::sceKernelGetSystemTimeLow() },
        Ordering::Relaxed,
    );
    show_waiting();
}

/// Shows the buffer [`SHOW`] names from the next blank on. Where the firmware refuses, it
/// stays named, for the program to show it itself.
fn show_waiting() {
    let Some(buffer) = SHOW.load(Ordering::Relaxed).checked_sub(1) else {
        return;
    };
    // SAFETY: the address of a finished buffer.
    let answer = unsafe {
        sys::sceDisplaySetFrameBuf(
            sys::sceGeEdramGetAddr().add(buffer as usize),
            STRIDE as usize,
            DisplayPixelFormat::Psm5650,
            DisplaySetBufSync::NextFrame,
        )
    };
    if answer as i32 >= 0 {
        SHOWN_AT.store(blanks(), Ordering::Relaxed);
        SHOW.store(0, Ordering::Relaxed);
    }
}

/// Waits for the GE to finish what it was handed, so that memory it reads may be let go.
/// Outside an open list only.
#[allow(dead_code)] // the race program's menu
pub fn idle() {
    // SAFETY: waits on the GE's queue, which may be empty.
    unsafe { sys::sceGuSync(GuSyncMode::Finish, GuSyncBehavior::Wait) };
}

/// Held by whatever owns memory the GE reads, as its first field: dropping it waits for the
/// GE, one list behind, before the fields after it are let go.
#[allow(dead_code)] // the race program's menu
#[derive(Default)]
pub struct Waits;

impl Drop for Waits {
    fn drop(&mut self) {
        idle();
    }
}

/// The screen's blanks so far.
pub fn blanks() -> u32 {
    // SAFETY: reads a counter.
    unsafe { sys::sceDisplayGetVcount() }
}

/// Between two blanks, and how close to one a wait for it is not trusted, microseconds.
const BLANK: u32 = 16_683;
const NEAR: u32 = 1_000;

pub struct Gpu {
    started: u32,
    /// The list and buffer being built in a two-list lap, and whether the GE has one.
    building: usize,
    queued: bool,
    /// A two-list frame goes to the screen at its next blank, and the next list waits for
    /// that. Off for the laps that are timed, which tear.
    pub vsync: bool,
    /// The camera's share of a texture's level bias, [`Gpu::camera`].
    level_frame: f32,
    /// [`Gpu::begin_frame`] and [`Gpu::end_frame`] record one list while the GE draws the
    /// one before, so a frame is shown one frame after it is built.
    pub deferred: bool,
    /// Where in video memory the one-list laps draw.
    back: usize,
    /// When the last wait for a queued list ended, when that list was handed over, and
    /// how long the GE took for it.
    drawn: u32,
    sent: u32,
    ge: u32,
    /// The count of blanks when the picture on the screen was shown.
    shown_at: Option<u32>,
    /// The clock at a blank, or shortly after one.
    blank_at: u32,
}

impl Gpu {
    pub fn new() -> Self {
        // SAFETY: the documented start-up order; the buffers are offsets into video memory
        // that do not overlap.
        unsafe {
            sys::sceGuInit();
            sys::sceGuStart(GuContextType::Direct, list());
            sys::sceGuDrawBuffer(DisplayPixelFormat::Psm5650, core::ptr::null_mut(), STRIDE);
            sys::sceGuDispBuffer(WIDTH, HEIGHT, BUFFER as *mut c_void, STRIDE);
            sys::sceGuDepthBuffer((BUFFER * 2) as *mut c_void, STRIDE);
            sys::sceGuOffset(2048 - (WIDTH as u32 / 2), 2048 - (HEIGHT as u32 / 2));
            sys::sceGuViewport(2048, 2048, WIDTH, HEIGHT);
            sys::sceGuDepthRange(65_535, 0);
            sys::sceGuScissor(0, 0, WIDTH, HEIGHT);
            sys::sceGuEnable(GuState::ScissorTest);
            sys::sceGuDepthFunc(DepthFunc::GreaterOrEqual);
            sys::sceGuEnable(GuState::DepthTest);
            sys::sceGuEnable(GuState::ClipPlanes);
            sys::sceGuFrontFace(FrontFaceDirection::CounterClockwise);
            sys::sceGuShadeModel(ShadingModel::Smooth);
            sys::sceGuTexScale(1.0, 1.0);
            sys::sceGuTexOffset(0.0, 0.0);
            sys::sceGuFinish();
            sys::sceGuSync(GuSyncMode::Finish, GuSyncBehavior::Wait);
            sys::sceDisplayWaitVblankStart();
            sys::sceGuDisplay(true);
            sys::sceGuSetCallback(sys::GuCallbackId::Finish, Some(finished));
        }
        Self {
            started: 0,
            building: 0,
            queued: false,
            vsync: false,
            level_frame: 0.0,
            deferred: false,
            back: 0,
            drawn: 0,
            sent: 0,
            ge: 0,
            shown_at: None,
            blank_at: 0,
        }
    }

    /// Takes the camera's vertical projection scale for the level choice: the original
    /// adds `8.2 - log2(272 * m11)` to each texture's own term
    /// (`docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`, "The per-texture level bias").
    pub fn camera(&mut self, m11: f32) {
        self.level_frame = 8.2 - libm::log2f(272.0 * m11);
    }

    /// The level bias of a texture with this code: none of its own, a bias of exactly zero,
    /// or its own term (`oag_mesh::mesh::texlod_code`).
    fn bias(&self, code: f32) -> f32 {
        if code == 0.0 {
            // The frame's own `Gu_TexLevelMode(2, 1.0)`.
            1.0
        } else if code < 0.0 {
            0.0
        } else {
            (code - 64.0 + self.level_frame).clamp(-8.0, 7.5)
        }
    }

    /// Writes the data cache back, so the GE reads what was loaded.
    pub fn flush(&mut self) {
        // SAFETY: a cache writeback takes no arguments.
        unsafe { sys::sceKernelDcacheWritebackAll() };
    }

    /// Clears to `colour` (red in the low byte) and takes the camera's matrices.
    pub fn begin_frame(&mut self, colour: u32, projection: Mat4, view: Mat4) {
        self.begin_frame_with(colour, projection, view, |_| {});
    }

    /// [`Gpu::begin_frame`], with `first` drawing before the clear ([`Gpu::card`]).
    pub fn begin_frame_with(
        &mut self,
        colour: u32,
        projection: Mat4,
        view: Mat4,
        first: impl FnOnce(&mut Self),
    ) {
        if self.deferred {
            return self.begin_deferred_with(colour, projection, view, first);
        }
        self.drain();
        // SAFETY: the GE is idle; state calls inside the list opened here.
        unsafe {
            self.started = sys::sceKernelGetSystemTimeLow();
            sys::sceGuStart(GuContextType::Direct, list());
        }
        first(self);
        self.clear(colour, projection, view);
    }

    /// As [`Gpu::begin_frame`], into a list the GE is not handed until [`Gpu::submit`].
    pub fn begin_deferred(&mut self, colour: u32, projection: Mat4, view: Mat4) {
        self.begin_deferred_with(colour, projection, view, |_| {});
    }

    fn begin_deferred_with(
        &mut self,
        colour: u32,
        projection: Mat4,
        view: Mat4,
        first: impl FnOnce(&mut Self),
    ) {
        // SAFETY: the list of this index is not the one queued; the buffer is not the one
        // the GE draws into or the screen shows.
        unsafe {
            self.started = sys::sceKernelGetSystemTimeLow();
            sys::sceGuStart(GuContextType::Send, pair(self.building));
            sys::sceGuDrawBufferList(
                DisplayPixelFormat::Psm5650,
                (self.building * BUFFER) as *mut c_void,
                STRIDE,
            );
        }
        first(self);
        self.clear(colour, projection, view);
    }

    fn clear(&mut self, colour: u32, projection: Mat4, view: Mat4) {
        // SAFETY: state calls inside an open list.
        unsafe {
            sys::sceGuTexScale(1.0, 1.0);
            sys::sceGuTexOffset(0.0, 0.0);
            sys::sceGuClearColor(colour);
            sys::sceGuClearDepth(0);
            sys::sceGuDepthMask(0);
            sys::sceGuClear(ClearBuffer::COLOR_BUFFER_BIT | ClearBuffer::DEPTH_BUFFER_BIT);
            sys::sceGuSetMatrix(MatrixMode::Projection, &matrix(projection));
            sys::sceGuSetMatrix(MatrixMode::View, &matrix(view));
            sys::sceGuSetMatrix(MatrixMode::Model, &matrix(Mat4::IDENTITY));
        }
    }

    /// Another view for the draws that follow.
    pub fn view(&mut self, view: Mat4) {
        // SAFETY: a state call inside a frame.
        unsafe { sys::sceGuSetMatrix(MatrixMode::View, &matrix(view)) };
    }

    /// Closes the deferred list, waits for the GE to finish the one before, shows that
    /// frame and hands this one over.
    pub fn submit(&mut self) -> Times {
        self.submit_over(|_| {})
    }

    /// [`Gpu::submit`], with `over` writing on the frame before, between the GE finishing
    /// it and the screen showing it. It is given that buffer's place in video memory.
    pub fn submit_over(&mut self, over: impl FnOnce(usize)) -> Times {
        // SAFETY: closes the list `begin_deferred` opened; after the wait the GE is idle.
        unsafe {
            let list_bytes = sys::sceGuFinish() as u32;
            PEAK.fetch_max(list_bytes, Ordering::Relaxed);
            let closed = sys::sceKernelGetSystemTimeLow();
            self.drain_over(over);
            let done = sys::sceKernelGetSystemTimeLow();
            self.sent = sys::sceKernelGetSystemTimeLow();
            sys::sceGuSendList(
                GuQueueMode::Tail,
                pair(self.building),
                core::ptr::null_mut(),
            );
            self.queued = true;
            self.building ^= 1;
            Times {
                build: closed.wrapping_sub(self.started),
                // The wait for the GE, and apart from it the wait for the screen's blank.
                wait: self
                    .drawn
                    .wrapping_sub(closed)
                    .min(done.wrapping_sub(closed)),
                blank: done
                    .wrapping_sub(closed)
                    .saturating_sub(self.drawn.wrapping_sub(closed)),
                ge: self.ge,
                list_bytes,
                shown: 0,
            }
        }
    }

    /// Closes the deferred list and hands it over once the GE is done with the one before
    /// and that one's buffer is on the screen. A picture stays `every` blanks at least.
    /// With one, the GE's interrupt shows a picture, so the processor may already be at the
    /// next; with more, the program does, so that the pictures come evenly.
    pub fn submit_paced(&mut self, every: u32) -> Times {
        // SAFETY: closes the list `begin_deferred` opened; after the wait the GE is idle.
        unsafe {
            let list_bytes = sys::sceGuFinish() as u32;
            PEAK.fetch_max(list_bytes, Ordering::Relaxed);
            let closed = sys::sceKernelGetSystemTimeLow();
            let (mut wait, mut shown) = (0, 0);
            if self.queued {
                sys::sceGuSync(GuSyncMode::Finish, GuSyncBehavior::Wait);
                self.drawn = sys::sceKernelGetSystemTimeLow();
                wait = self.drawn.wrapping_sub(closed);
                self.ge = FINISHED.load(Ordering::Relaxed).wrapping_sub(self.sent);
                if every > 1 {
                    while self
                        .shown_at
                        .is_some_and(|at| blanks().wrapping_sub(at) < every)
                    {
                        self.wait_for_blank();
                    }
                    SHOW.store(
                        (self.building ^ 1) as u32 * BUFFER as u32 + 1,
                        Ordering::Relaxed,
                    );
                }
                show_waiting();
                let at = SHOWN_AT.load(Ordering::Relaxed);
                shown = self
                    .shown_at
                    .replace(at)
                    .map_or(0, |last| at.wrapping_sub(last));
                // The buffer drawn into next is on the screen until the blank after that.
                while blanks() == at {
                    self.wait_for_blank();
                }
            }
            let done = sys::sceKernelGetSystemTimeLow();
            self.blank_at = done;
            if every == 1 {
                SHOW.store(self.building as u32 * BUFFER as u32 + 1, Ordering::Relaxed);
            }
            self.sent = sys::sceKernelGetSystemTimeLow();
            sys::sceGuSendList(
                GuQueueMode::Tail,
                pair(self.building),
                core::ptr::null_mut(),
            );
            self.queued = true;
            self.building ^= 1;
            Times {
                build: closed.wrapping_sub(self.started),
                wait,
                blank: done.wrapping_sub(closed).saturating_sub(wait),
                ge: self.ge,
                list_bytes,
                shown,
            }
        }
    }

    /// Sleeps to the next blank, or for a moment when that is near: a wait begun just before
    /// a blank can sleep through to the one after, so the caller looks at the count again.
    fn wait_for_blank(&self) {
        // SAFETY: reads the clock and sleeps.
        unsafe {
            let since = sys::sceKernelGetSystemTimeLow().wrapping_sub(self.blank_at);
            if BLANK - since % BLANK < NEAR {
                sys::sceKernelDelayThread(50);
            } else {
                sys::sceDisplayWaitVblank();
            }
        }
    }

    /// Waits for the queued list, if any, and puts its frame on the screen.
    pub fn drain(&mut self) {
        self.drain_over(|_| {});
    }

    fn drain_over(&mut self, over: impl FnOnce(usize)) {
        if !self.queued {
            return;
        }
        // SAFETY: the buffer shown is the one the finished list drew.
        unsafe {
            sys::sceGuSync(GuSyncMode::Finish, GuSyncBehavior::Wait);
            self.drawn = sys::sceKernelGetSystemTimeLow();
            self.ge = FINISHED.load(Ordering::Relaxed).wrapping_sub(self.sent);
            over((self.building ^ 1) * BUFFER);
            let shown = sys::sceGeEdramGetAddr().add((self.building ^ 1) * BUFFER);
            sys::sceDisplaySetFrameBuf(
                shown,
                STRIDE as usize,
                DisplayPixelFormat::Psm5650,
                if self.vsync {
                    DisplaySetBufSync::NextFrame
                } else {
                    DisplaySetBufSync::Immediate
                },
            );
            if self.vsync {
                sys::sceDisplayWaitVblankStart();
            }
        }
        self.queued = false;
    }

    /// Hands the screen back to the one-list laps, which swap the two buffers themselves.
    pub fn reset_buffers(&mut self) {
        self.drain();
        SHOW.store(0, Ordering::Relaxed);
        self.shown_at = None;
        self.building = 0;
        self.back = 0;
        // SAFETY: the GE is idle.
        unsafe {
            sys::sceGuStart(GuContextType::Direct, list());
            sys::sceGuDrawBuffer(DisplayPixelFormat::Psm5650, core::ptr::null_mut(), STRIDE);
            sys::sceGuDispBuffer(WIDTH, HEIGHT, BUFFER as *mut c_void, STRIDE);
            sys::sceGuFinish();
            sys::sceGuSync(GuSyncMode::Finish, GuSyncBehavior::Wait);
        }
    }

    /// Takes the display back after the debug screen, which leaves it in 32-bit mode.
    pub fn restore_display(&mut self) {
        // SAFETY: the GE is idle and the address is one of the two buffers. Only a change at
        // the next blank may change the pixel format.
        unsafe {
            sys::sceDisplaySetFrameBuf(
                sys::sceGeEdramGetAddr(),
                STRIDE as usize,
                DisplayPixelFormat::Psm5650,
                DisplaySetBufSync::NextFrame,
            );
            sys::sceDisplayWaitVblankStart();
        }
    }

    /// Nearly no pixels, so that what is left of the GE's time is its work a vertex.
    pub fn scissor(&mut self, tiny: bool) {
        // SAFETY: a state call inside a frame.
        unsafe {
            if tiny {
                sys::sceGuScissor(0, 0, 1, 1);
            } else {
                sys::sceGuScissor(0, 0, WIDTH, HEIGHT);
            }
        }
    }

    /// One draw of the compact form.
    pub fn draw_compact(&mut self, set: &crate::compact::Set, draw: &crate::compact::Draw) {
        self.draw_compact_at(Mat4::IDENTITY, set, draw);
    }

    /// [`Gpu::draw_compact`] of a model that `place` puts in the world.
    pub fn draw_compact_at(
        &mut self,
        place: Mat4,
        set: &crate::compact::Set,
        draw: &crate::compact::Draw,
    ) {
        let uv = (draw.uv_scale, draw.uv_offset);
        self.draw_compact_as(place * draw.model, uv, set, draw);
    }

    /// The draw's vertices through `model`, their texture coordinates scaled and offset.
    pub fn draw_compact_as(
        &mut self,
        model: Mat4,
        (uv_scale, uv_offset): ([f32; 2], [f32; 2]),
        set: &crate::compact::Set,
        draw: &crate::compact::Draw,
    ) {
        let indices = set.indices(draw);
        let primitive = if draw.strip {
            GuPrimitive::TriangleStrip
        } else {
            GuPrimitive::Triangles
        };
        // A strip is cut on an even vertex and takes the two before it, which keeps winding.
        let (most, over) = if draw.strip {
            (65_534, 2)
        } else {
            (MOST as usize, 0)
        };
        // SAFETY: the data is written back and alive for the run.
        unsafe {
            sys::sceGuSetMatrix(MatrixMode::Model, &matrix(model));
            sys::sceGuTexScale(uv_scale[0], uv_scale[1]);
            sys::sceGuTexOffset(uv_offset[0], uv_offset[1]);
            let mut at = 0;
            while at + over < indices.len() {
                let count = (indices.len() - at).min(most);
                sys::sceGuDrawArray(
                    primitive,
                    VertexType::from_bits_truncate(draw.kind.bits()),
                    count as i32,
                    indices.as_ptr().add(at).cast(),
                    set.vertices(draw).cast(),
                );
                at += count - over;
            }
        }
    }

    /// Writes what `build` draws into `list` as a list of its own, returning its words.
    /// Inside no other list: the GE's state is whatever it is when the list is called.
    ///
    /// # Safety
    ///
    /// `list` is large enough for it, was written back and invalidated, and lives and stays
    /// unchanged for as long as it is called. [`Gpu::new`] has run.
    pub unsafe fn record(&mut self, list: *mut u128, build: impl FnOnce(&mut Self)) -> usize {
        // SAFETY: the caller's; the context returns to the one before at the end.
        unsafe {
            sys::sceGuStart(GuContextType::Call, list.cast());
            build(self);
            sys::sceGuFinish() as usize / 4
        }
    }

    /// Runs a list [`Gpu::record`] wrote.
    ///
    /// # Safety
    ///
    /// `list` is one, still in place, inside a frame.
    pub unsafe fn call(&mut self, list: *const u128) {
        // SAFETY: the caller's.
        unsafe { sys::sceGuCallList(list.cast()) };
    }

    /// Sets up [`Gpu::shade`]: black at `alpha` over what is drawn, depth tested, depth not
    /// written, and fogless like the road under it.
    pub fn begin_shade(&mut self, alpha: u8) {
        // SAFETY: state calls inside a frame.
        unsafe {
            sys::sceGuDisable(GuState::Texture2D);
            sys::sceGuDisable(GuState::AlphaTest);
            sys::sceGuEnable(GuState::Blend);
            sys::sceGuBlendFunc(
                BlendOp::Add,
                BlendFactor::SrcAlpha,
                BlendFactor::OneMinusSrcAlpha,
                0,
                0,
            );
            sys::sceGuDepthMask(1);
            sys::sceGuColor(u32::from(alpha) << 24);
        }
    }

    /// `count` points of 16-bit positions that `place` puts in the world, three a triangle.
    ///
    /// # Safety
    ///
    /// `points` holds `count` of them, written back, and stays unchanged until the GE has drawn
    /// the list. [`Gpu::begin_shade`] has run.
    pub unsafe fn shade(&mut self, place: Mat4, points: *const [i16; 3], count: u32, culled: bool) {
        // SAFETY: the caller's.
        unsafe {
            if culled {
                sys::sceGuEnable(GuState::CullFace);
            } else {
                sys::sceGuDisable(GuState::CullFace);
            }
            sys::sceGuSetMatrix(MatrixMode::Model, &matrix(place));
            sys::sceGuDrawArray(
                GuPrimitive::Triangles,
                VertexType::VERTEX_16BIT | VertexType::TRANSFORM_3D,
                count as i32,
                core::ptr::null(),
                points.cast(),
            );
        }
    }

    /// Ends what [`Gpu::begin_shade`] set up.
    pub fn end_shade(&mut self) {
        // SAFETY: a state call inside a frame.
        unsafe { sys::sceGuDepthMask(0) };
    }

    /// Sets up [`Gpu::overlay`]: blended over what is drawn, depth tested, depth not written,
    /// in world space. [`Gpu::end_shade`] ends it.
    pub fn begin_overlay(&mut self) {
        // SAFETY: state calls inside a frame.
        unsafe {
            sys::sceGuDisable(GuState::Texture2D);
            sys::sceGuDisable(GuState::AlphaTest);
            sys::sceGuDisable(GuState::CullFace);
            sys::sceGuEnable(GuState::Blend);
            sys::sceGuBlendFunc(
                BlendOp::Add,
                BlendFactor::SrcAlpha,
                BlendFactor::OneMinusSrcAlpha,
                0,
                0,
            );
            sys::sceGuDepthMask(1);
            sys::sceGuSetMatrix(MatrixMode::Model, &matrix(Mat4::IDENTITY));
        }
    }

    /// Untextured triangles of one colour, red in its low byte, over `points`: `corners` names
    /// three a triangle. Between [`Gpu::begin_overlay`] and [`Gpu::end_shade`].
    pub fn overlay(
        &mut self,
        colour: u32,
        points: impl ExactSizeIterator<Item = [f32; 3]>,
        corners: &[u32],
    ) {
        #[repr(C)]
        struct Point {
            colour: u32,
            at: [f32; 3],
        }
        let (count, corners) = (points.len(), &corners[..corners.len().min(MOST as usize)]);
        if corners.is_empty() {
            return;
        }
        let size = count * size_of::<Point>();
        // SAFETY: the block comes from the open list, which outlives the draw, and takes
        // `count` points and the indices behind them.
        unsafe {
            let Some(block) = memory(size + corners.len() * size_of::<u16>()) else {
                return;
            };
            let vertices = block.cast::<Point>();
            for (i, at) in points.take(count).enumerate() {
                vertices.add(i).write(Point { colour, at });
            }
            let indices = block.byte_add(size).cast::<u16>();
            for (i, corner) in corners.iter().enumerate() {
                indices.add(i).write(*corner as u16);
            }
            sys::sceGuDrawArray(
                GuPrimitive::Triangles,
                VertexType::COLOR_8888
                    | VertexType::VERTEX_32BITF
                    | VertexType::INDEX_16BIT
                    | VertexType::TRANSFORM_3D,
                corners.len() as i32,
                indices.cast_const().cast(),
                vertices.cast_const().cast(),
            );
        }
    }

    /// Paints the card `at` bytes into video memory: draws into the top left of the frame's
    /// own buffer with `projection` and no depth test, over black, then copies that square to
    /// the card. Only in [`Gpu::begin_frame_with`], whose clear takes the buffer back. No
    /// other draw target is ever set: a real PSP put a card drawn to one of its own over the
    /// picture on screen, which no emulator showed.
    pub fn card(&mut self, at: usize, projection: Mat4, draw: impl FnOnce(&mut Self)) {
        // SAFETY: state calls inside a frame; `at` is in video memory past the buffers and
        // the textures, and the buffer being built is not read while it holds the card.
        unsafe {
            sys::sceGuOffset(2048 - (CARD as u32 / 2), 2048 - (CARD as u32 / 2));
            sys::sceGuViewport(2048, 2048, CARD, CARD);
            sys::sceGuScissor(0, 0, CARD, CARD);
            sys::sceGuClearColor(0);
            sys::sceGuClear(ClearBuffer::COLOR_BUFFER_BIT);
            // The card's pieces lie flat in their draw order.
            sys::sceGuDisable(GuState::DepthTest);
            sys::sceGuSetMatrix(MatrixMode::Projection, &matrix(projection));
            sys::sceGuSetMatrix(MatrixMode::View, &matrix(Mat4::IDENTITY));
            draw(self);
            let buffer = if self.deferred {
                self.building * BUFFER
            } else {
                self.back
            };
            let memory = sys::sceGeEdramGetAddr();
            sys::sceGuCopyImage(
                DisplayPixelFormat::Psm5650,
                0,
                0,
                CARD,
                CARD,
                STRIDE,
                memory.add(buffer).cast(),
                0,
                0,
                CARD,
                memory.add(at).cast(),
            );
            // The copy ends before anything samples the card.
            sys::sceGuTexSync();
            sys::sceGuOffset(2048 - (WIDTH as u32 / 2), 2048 - (HEIGHT as u32 / 2));
            sys::sceGuViewport(2048, 2048, WIDTH, HEIGHT);
            sys::sceGuScissor(0, 0, WIDTH, HEIGHT);
            sys::sceGuEnable(GuState::DepthTest);
        }
    }

    /// Draws `draw`'s model over what the frame holds, untested against its depth. The
    /// camera has to be set again for anything drawn in the world afterwards.
    pub fn overlay_model(&mut self, projection: Mat4, view: Mat4, draw: impl FnOnce(&mut Self)) {
        // SAFETY: state calls inside a frame.
        unsafe { sys::sceGuDisable(GuState::DepthTest) };
        self.matrices(projection, view);
        draw(self);
        // SAFETY: as above.
        unsafe { sys::sceGuEnable(GuState::DepthTest) };
    }

    /// Empties the depth buffer, for a model drawn over a finished picture that still has to
    /// test its own parts against each other.
    pub fn clear_depth(&mut self) {
        // SAFETY: state calls inside a frame.
        unsafe {
            sys::sceGuClearDepth(0);
            sys::sceGuClear(ClearBuffer::DEPTH_BUFFER_BIT);
        }
    }

    /// Whether texture coordinates past the picture's edge repeat it, the default, or hold its
    /// edge.
    pub fn repeat_textures(&mut self, repeat: bool) {
        let mode = || {
            if repeat {
                sys::GuTexWrapMode::Repeat
            } else {
                sys::GuTexWrapMode::Clamp
            }
        };
        // SAFETY: a state call inside a frame.
        unsafe { sys::sceGuTexWrap(mode(), mode()) };
    }

    /// The camera's matrices.
    pub fn matrices(&mut self, projection: Mat4, view: Mat4) {
        // SAFETY: state calls inside a frame.
        unsafe {
            sys::sceGuSetMatrix(MatrixMode::Projection, &matrix(projection));
            sys::sceGuSetMatrix(MatrixMode::View, &matrix(view));
        }
    }

    /// The card [`Gpu::card`] painted at `at` as the texture that follows.
    pub fn card_texture(&mut self, at: usize) {
        // SAFETY: state calls inside a frame; the target is in video memory.
        unsafe {
            // The GE's texture cache may hold the target's texels from before it was painted.
            sys::sceGuTexFlush();
            sys::sceGuEnable(GuState::Texture2D);
            sys::sceGuTexMode(TexturePixelFormat::Psm5650, 0, 0, 0);
            sys::sceGuTexImage(
                MipmapLevel::None,
                CARD,
                CARD,
                CARD,
                sys::sceGeEdramGetAddr().add(at).cast(),
            );
        }
        self.sampling(1, 0.0);
    }

    /// The fixed-function state of one material.
    pub fn material(&mut self, material: &pack::Material, culled: bool, writes_depth: bool) {
        // SAFETY: state calls inside a frame.
        unsafe {
            match material.blend {
                pack::Blend::Opaque => sys::sceGuDisable(GuState::Blend),
                pack::Blend::Alpha => {
                    sys::sceGuEnable(GuState::Blend);
                    sys::sceGuBlendFunc(
                        BlendOp::Add,
                        BlendFactor::SrcAlpha,
                        BlendFactor::OneMinusSrcAlpha,
                        0,
                        0,
                    );
                }
                pack::Blend::Additive => {
                    sys::sceGuEnable(GuState::Blend);
                    sys::sceGuBlendFunc(
                        BlendOp::Add,
                        BlendFactor::SrcAlpha,
                        BlendFactor::Fix,
                        0,
                        0xff_ffff,
                    );
                }
            }
            if material.alpha_ref > 0.0 {
                sys::sceGuEnable(GuState::AlphaTest);
                sys::sceGuAlphaFunc(
                    AlphaFunc::Greater,
                    material.ge_alpha_ref(),
                    0xff,
                );
            } else {
                sys::sceGuDisable(GuState::AlphaTest);
            }
            if culled {
                sys::sceGuEnable(GuState::CullFace);
            } else {
                sys::sceGuDisable(GuState::CullFace);
            }
            sys::sceGuDepthMask(i32::from(!writes_depth));
        }
    }

    /// The texture times the vertex colour, or the colour alone.
    pub fn texture(&mut self, texture: Option<&Texture>) {
        // SAFETY: state calls inside a frame; the levels outlive it.
        unsafe {
            let Some(texture) = texture else {
                sys::sceGuDisable(GuState::Texture2D);
                return;
            };
            sys::sceGuEnable(GuState::Texture2D);
            let format = match texture.format {
                pack::PspFormat::Rgb565 => TexturePixelFormat::Psm5650,
                pack::PspFormat::Rgba4444 => TexturePixelFormat::Psm4444,
            };
            let levels = texture.levels.len();
            sys::sceGuTexMode(format, levels as i32 - 1, 0, 1);
            for (level, (&at, name)) in texture.levels.iter().zip(LEVELS).enumerate() {
                let width = i32::from(texture.width >> level);
                let height = i32::from(texture.height >> level);
                sys::sceGuTexImage(name, width, height, width, at.cast());
            }
            self.sampling(levels, texture.lod_code);
        }
    }

    /// How the texture just set is read: its texels times the vertex colour, levels by
    /// depth, the original's slope and trilinear filter
    /// (`docs/rendering/frame-audit.md`, "The level law, measured").
    pub fn sampling(&mut self, levels: usize, lod_code: f32) {
        self.level_bias(lod_code);
        self.filtering(levels);
    }

    /// The part of [`Gpu::sampling`] that goes with the camera.
    pub fn level_bias(&mut self, lod_code: f32) {
        // SAFETY: a state call inside a frame.
        unsafe { sys::sceGuTexLevelMode(TextureLevelMode::Slope, self.bias(lod_code)) };
    }

    /// The part of [`Gpu::sampling`] that stays as it is.
    pub fn filtering(&mut self, levels: usize) {
        // SAFETY: state calls inside a frame.
        unsafe {
            sys::sceGuTexFunc(TextureEffect::Modulate, TextureColorComponent::Rgba);
            sys::sceGuTexSlope(1.0 / 256.0);
            let min = if levels > 1 {
                TextureFilter::LinearMipmapLinear
            } else {
                TextureFilter::Linear
            };
            sys::sceGuTexFilter(min, TextureFilter::Linear);
            sys::sceGuTexFlush();
        }
    }

    /// Triangles of `vertices`, by the `u16` indices.
    pub fn draw(&mut self, vertices: &[u8], indices: &[u8]) {
        let mut count = (indices.len() / 2) as u32;
        let mut at = indices.as_ptr();
        while count > 0 {
            let part = count.min(MOST);
            // SAFETY: both blocks are on 16 bytes, written back and alive for the run, and
            // `pack::read` checked every index against the draw's vertices.
            unsafe {
                sys::sceGuDrawArray(
                    GuPrimitive::Triangles,
                    VertexType::TEXTURE_32BITF
                        | VertexType::COLOR_8888
                        | VertexType::VERTEX_32BITF
                        | VertexType::INDEX_16BIT
                        | VertexType::TRANSFORM_3D,
                    part as i32,
                    at.cast(),
                    vertices.as_ptr().cast(),
                );
                at = at.add(part as usize * 2);
            }
            count -= part;
        }
    }

    /// Closes the list and waits for the GE.
    pub fn end_frame(&mut self) -> Times {
        if self.deferred {
            return self.submit();
        }
        // SAFETY: closes the list `begin_frame` opened.
        unsafe {
            let list_bytes = sys::sceGuFinish() as u32;
            PEAK.fetch_max(list_bytes, Ordering::Relaxed);
            let closed = sys::sceKernelGetSystemTimeLow();
            sys::sceGuSync(GuSyncMode::Finish, GuSyncBehavior::Wait);
            let done = sys::sceKernelGetSystemTimeLow();
            Times {
                build: closed.wrapping_sub(self.started),
                wait: done.wrapping_sub(closed),
                blank: 0,
                ge: 0,
                list_bytes,
                shown: 0,
            }
        }
    }

    /// Shows the frame just drawn, with `vsync` at the screen's next blank.
    pub fn show(&mut self, vsync: bool) {
        // SAFETY: the GE is idle after `end_frame`.
        unsafe {
            if vsync {
                sys::sceDisplayWaitVblankStart();
            }
            sys::sceGuSwapBuffers();
            self.back ^= BUFFER;
        }
    }
}

fn pair(at: usize) -> *mut c_void {
    // SAFETY: the address of one of the two, no reference is made.
    unsafe { (&raw mut PAIR).cast::<List>().add(at).cast() }
}

/// The list of a one-list picture and of the state calls between pictures.
fn list() -> *mut c_void {
    pair(0)
}

pub fn matrix(m: Mat4) -> ScePspFMatrix4 {
    let [x, y, z, w] = m
        .to_cols_array_2d()
        .map(|[x, y, z, w]| ScePspFVector4 { x, y, z, w });
    ScePspFMatrix4 { x, y, z, w }
}
