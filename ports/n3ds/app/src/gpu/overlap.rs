//! The GPU drawing one frame while the processor records the next.
//!
//! citro3d's frame calls wait for the GPU before they record, so a frame costs both. Here the
//! draws are still citro3d's, recorded into one of two command buffers of our own, and the
//! clear, the list and the copy to the screen go through our own GX queue. Nothing the GPU
//! reads changes meanwhile: geometry and textures are fixed, uniforms are in the list.

use std::sync::atomic::{AtomicU32, Ordering};

use citro3d_sys as c3d;

/// Words of one command buffer.
const WORDS: usize = 0x8_0000;
/// libctru's `GX_CMDLIST_FLUSH`, a macro the bindings do not carry.
const GX_CMDLIST_FLUSH: u8 = 1 << 1;
const DIM: u32 = (400 << 16) | 240;

/// The system tick, its low half, when the queue last finished.
static DONE: AtomicU32 = AtomicU32::new(0);

extern "C" fn done(_: *mut ctru_sys::gxCmdQueue_s) {
    DONE.store(now(), Ordering::Release);
}

fn now() -> u32 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() as u32 }
}

fn ms(ticks: u32) -> f32 {
    ticks as f32 / ctru_sys::SYSCLOCK_ARM11 as f32 * 1e3
}

/// The GPU is the system's while the program is suspended or the lid is shut: what it has
/// is finished first.
unsafe extern "C" fn suspending(kind: ctru_sys::APT_HookType, queue: *mut libc::c_void) {
    if kind == ctru_sys::APTHOOK_ONSUSPEND || kind == ctru_sys::APTHOOK_ONSLEEP {
        // SAFETY: the hook lives no longer than the queue it was given.
        unsafe { ctru_sys::gxCmdQueueWait(queue.cast(), i64::MAX) };
    }
}

pub struct Overlap {
    hook: Box<ctru_sys::aptHookCookie>,
    queue: Box<ctru_sys::gxCmdQueue_s>,
    _entries: Box<[ctru_sys::gxCmdEntry_s; 32]>,
    lists: [*mut u32; 2],
    list: usize,
    clears: [Option<u32>; 2],
    /// The card drawn into this frame, to clear before the list runs.
    card: Option<*mut c3d::C3D_RenderTarget>,
    /// Whether the frame the GPU has, or had last, shows both eyes.
    submitted: Option<bool>,
    running: bool,
    submitted_at: u32,
    recorded_from: u32,
    processing: f32,
    drawing: f32,
    /// What the last frame's end waited for the GPU and for the screen, in ms.
    waited: (f32, f32),
    /// A test build's ways, [`Self::trial`].
    lone_fills: bool,
    split_eyes: bool,
    /// The first eye's list, where the second has one of its own.
    first: Option<(*mut u32, u32)>,
}

impl Overlap {
    /// Takes the GPU over. citro3d must have no frame open or queued.
    pub fn new() -> Option<Self> {
        let mut lists = [std::ptr::null_mut(); 2];
        for list in &mut lists {
            // SAFETY: a fresh linear allocation, kept for the run.
            *list = unsafe { ctru_sys::linearAlloc(WORDS * 4) }.cast::<u32>();
            if list.is_null() {
                return None;
            }
        }
        // SAFETY: a queue and its entries are plain data, valid as zeroes; both are boxed, so
        // the addresses the system is given do not move.
        let (mut queue, mut entries) = unsafe {
            let queue: Box<ctru_sys::gxCmdQueue_s> =
                Box::new(std::mem::MaybeUninit::zeroed().assume_init());
            let entries: Box<[ctru_sys::gxCmdEntry_s; 32]> =
                Box::new(std::mem::MaybeUninit::zeroed().assume_init());
            (queue, entries)
        };
        queue.entries = entries.as_mut_ptr();
        queue.maxEntries = 32;
        queue.callback = Some(done);
        // SAFETY: the queue outlives the binding (`drop` unbinds it).
        unsafe { ctru_sys::GX_BindQueue(&mut *queue) };
        // SAFETY: the cookie is boxed and `drop` removes it before the queue goes.
        let hook = unsafe {
            let mut hook: Box<ctru_sys::aptHookCookie> =
                Box::new(std::mem::MaybeUninit::zeroed().assume_init());
            let queue: *mut ctru_sys::gxCmdQueue_s = &mut *queue;
            ctru_sys::aptHook(&mut *hook, Some(suspending), queue.cast());
            hook
        };
        Some(Self {
            hook,
            queue,
            _entries: entries,
            lists,
            list: 0,
            clears: [None; 2],
            card: None,
            submitted: None,
            running: false,
            submitted_at: 0,
            recorded_from: 0,
            processing: 0.0,
            drawing: 0.0,
            waited: (0.0, 0.0),
            lone_fills: false,
            split_eyes: false,
            first: None,
        })
    }

    pub fn begin(&mut self) {
        self.recorded_from = now();
        self.clears = [None; 2];
        self.card = None;
        // SAFETY: the list is `WORDS` words and the GPU has the other one.
        unsafe { ctru_sys::GPUCMD_SetBuffer(self.lists[self.list], WORDS as u32, 0) };
    }

    /// For one test build: `lone_fills` gives every memory fill its own entry in the queue,
    /// `split_eyes` the next frame's second eye a command list of its own.
    pub fn trial(&mut self, lone_fills: bool, split_eyes: bool) {
        (self.lone_fills, self.split_eyes) = (lone_fills, split_eyes);
    }

    /// Whether the last frame handed over showed both eyes.
    pub fn both(&self) -> bool {
        self.submitted == Some(true)
    }

    /// The draws from here on go to `target`, which is cleared to `rgba` first.
    pub fn eye(&mut self, eye: usize, target: *mut c3d::C3D_RenderTarget, rgba: u32) {
        self.clears[eye] = Some(rgba);
        // `Gpu::again` copies from the list it is in, so no race may run split.
        if eye == 1 && self.split_eyes {
            let (mut list, mut words) = (std::ptr::null_mut(), 0);
            // SAFETY: a list is open; what follows goes after the closed part.
            unsafe {
                write(ctru_sys::GPUREG_FRAMEBUFFER_FLUSH, 1);
                write(ctru_sys::GPUREG_FRAMEBUFFER_INVALIDATE, 1);
                write(ctru_sys::GPUREG_EARLYDEPTH_CLEAR, 1);
                ctru_sys::GPUCMD_Split(&mut list, &mut words);
            }
            self.first = Some((list, words));
        }
        // SAFETY: the target lives as long as citro3d.
        unsafe {
            c3d::C3D_SetFrameBuf(&mut (*target).frameBuf);
            c3d::C3D_SetViewport(0, 0, 240, 400);
        }
    }

    /// The draws from here on go to `target`, 16 bits of colour and of depth, which is
    /// cleared first.
    pub fn card(&mut self, target: *mut c3d::C3D_RenderTarget) {
        self.card = Some(target);
        // SAFETY: the target lives as long as citro3d.
        unsafe {
            let frame = &mut (*target).frameBuf;
            let (width, height) = (u32::from(frame.width), u32::from(frame.height));
            c3d::C3D_SetFrameBuf(frame);
            c3d::C3D_SetViewport(0, 0, width, height);
        }
    }

    /// Takes our queue off the GPU's commands, or puts it back. Call with it finished.
    pub fn bind(&mut self, ours: bool) {
        let queue: *mut ctru_sys::gxCmdQueue_s = if ours {
            &mut *self.queue
        } else {
            std::ptr::null_mut()
        };
        // SAFETY: the queue is idle and stopped, and outlives the binding.
        unsafe { ctru_sys::GX_BindQueue(queue) };
    }

    /// Waits for the GPU to finish what it has.
    pub fn finish(&mut self) {
        if !self.running {
            return;
        }
        // SAFETY: the bound queue, running.
        unsafe {
            ctru_sys::gxCmdQueueWait(&mut *self.queue, i64::MAX);
            ctru_sys::gxCmdQueueStop(&mut *self.queue);
            ctru_sys::gxCmdQueueClear(&mut *self.queue);
        }
        self.running = false;
        self.drawing = ms(DONE.load(Ordering::Acquire).wrapping_sub(self.submitted_at));
    }

    /// Ends the recording, shows the frame before it and hands this one to the GPU. Returns
    /// the recording's milliseconds and the last drawn frame's GPU milliseconds.
    pub fn waited(&self) -> (f32, f32) {
        self.waited
    }

    /// `low` says `targets` hold 16 bits of colour and of depth.
    pub fn end(
        &mut self,
        targets: [*mut c3d::C3D_RenderTarget; 2],
        low: bool,
        vsync: bool,
    ) -> (f32, f32) {
        let (mut list, mut words) = (std::ptr::null_mut(), 0);
        // SAFETY: closes the list `begin` opened.
        unsafe {
            write(ctru_sys::GPUREG_FRAMEBUFFER_FLUSH, 1);
            write(ctru_sys::GPUREG_EARLYDEPTH_CLEAR, 1);
            ctru_sys::GPUCMD_Split(&mut list, &mut words);
        }
        self.processing = ms(now().wrapping_sub(self.recorded_from));
        let asked = now();
        self.finish();
        let drawn = now();
        self.waited = (ms(drawn.wrapping_sub(asked)), 0.0);
        let both = self.clears[1].is_some();
        // SAFETY: the screens are open; the queue is idle and stopped.
        unsafe {
            if let Some(shown) = self.submitted {
                ctru_sys::gfxSet3D(shown);
                ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, shown);
            }
            if vsync {
                let from = now();
                ctru_sys::gspWaitForEvent(ctru_sys::GSPGPU_EVENT_VBlank0, true);
                self.waited.1 = ms(now().wrapping_sub(from));
            }
            let control = (ctru_sys::GX_FILL_TRIGGER | ctru_sys::GX_FILL_32BIT_DEPTH) as u16;
            if let Some(target) = self.card {
                let frame = &(*target).frameBuf;
                let bytes = 2 * usize::from(frame.width) * usize::from(frame.height);
                let colour = frame.colorBuf.cast::<u8>();
                let depth = frame.depthBuf.cast::<u8>();
                let sixteen = ctru_sys::GX_FILL_TRIGGER as u16;
                fill(
                    self.lone_fills,
                    (colour.cast(), 0, colour.add(bytes).cast(), sixteen),
                    (depth.cast(), 0, depth.add(bytes).cast(), sixteen),
                );
            }
            for (&target, clear) in targets.iter().zip(self.clears) {
                let Some(rgba) = clear else { continue };
                if low {
                    let pixels = 2 * 240 * 400;
                    let colour = (*target).frameBuf.colorBuf.cast::<u8>();
                    let depth = (*target).frameBuf.depthBuf.cast::<u8>();
                    let sixteen = ctru_sys::GX_FILL_TRIGGER as u16;
                    fill(
                        self.lone_fills,
                        (
                            colour.cast(),
                            rgb565(rgba),
                            colour.add(pixels).cast(),
                            sixteen,
                        ),
                        (depth.cast(), 0, depth.add(pixels).cast(), sixteen),
                    );
                    continue;
                }
                let colour = (*target).frameBuf.colorBuf.cast::<u32>();
                let depth = (*target).frameBuf.depthBuf.cast::<u32>();
                fill(
                    self.lone_fills,
                    (colour, rgba, colour.add(240 * 400), control),
                    (depth, 0, depth.add(240 * 400), control),
                );
            }
            if let Some((first, words)) = self.first.take() {
                let _ = ctru_sys::GX_ProcessCommandList(first, words * 4, GX_CMDLIST_FLUSH);
            }
            let _ = ctru_sys::GX_ProcessCommandList(list, words * 4, GX_CMDLIST_FLUSH);
            // The input's format in bits 8 to 10, the screen's in 12 to 14.
            let from = if low {
                ctru_sys::GX_TRANSFER_FMT_RGB565
            } else {
                ctru_sys::GX_TRANSFER_FMT_RGBA8
            };
            let transfer =
                u32::from(from as u8) << 8 | u32::from(ctru_sys::GX_TRANSFER_FMT_RGB8 as u8) << 12;
            for ((&target, clear), side) in targets
                .iter()
                .zip(self.clears)
                .zip([ctru_sys::GFX_LEFT, ctru_sys::GFX_RIGHT])
            {
                if clear.is_none() {
                    continue;
                }
                let screen = ctru_sys::gfxGetFramebuffer(
                    ctru_sys::GFX_TOP,
                    side,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                let _ = ctru_sys::GX_DisplayTransfer(
                    (*target).frameBuf.colorBuf.cast(),
                    DIM,
                    screen.cast(),
                    DIM,
                    transfer,
                );
            }
            self.submitted_at = now();
            ctru_sys::gxCmdQueueRun(&mut *self.queue);
        }
        self.running = true;
        self.split_eyes = false;
        self.submitted = Some(both);
        self.list ^= 1;
        (self.processing, self.drawing)
    }
}

/// Where a memory fill starts, its value, where it ends and how it is done.
type Fill = (*mut u32, u32, *mut u32, u16);

/// Clears a colour and a depth buffer on the two fill units at once, or with `lone` one
/// after the other on the first: the GX queue goes on when the first unit is done and does
/// not look at the second.
///
/// # Safety
///
/// Both spans must be memory the GPU may fill, and a queue bound.
unsafe fn fill(lone: bool, colour: Fill, depth: Fill) {
    let none = std::ptr::null_mut();
    // SAFETY: the caller's.
    unsafe {
        if lone {
            for (from, value, to, control) in [colour, depth] {
                let _ = ctru_sys::GX_MemoryFill(from, value, to, control, none, 0, none, 0);
            }
        } else {
            let _ = ctru_sys::GX_MemoryFill(
                colour.0, colour.1, colour.2, colour.3, depth.0, depth.1, depth.2, depth.3,
            );
        }
    }
}

fn rgb565(rgba: u32) -> u32 {
    (rgba >> 27) << 11 | (rgba >> 18 & 0x3f) << 5 | (rgba >> 11 & 0x1f)
}

/// One register, all four bytes.
///
/// # Safety
///
/// A command list must be open.
unsafe fn write(register: u32, value: u32) {
    // SAFETY: the caller's.
    unsafe { ctru_sys::GPUCMD_AddSingleParam((0xf << 16) | register, value) };
}

impl Drop for Overlap {
    fn drop(&mut self) {
        self.finish();
        // SAFETY: nothing is queued, and the hook was added in `new`.
        unsafe {
            ctru_sys::aptUnhook(&mut *self.hook);
            ctru_sys::GX_BindQueue(std::ptr::null_mut());
        }
    }
}
