//! The PSP's allocator for the engine, put in place of the `psp` crate's by
//! `build-pulse.sh`. The crate's asks the kernel for a block per allocation, and the kernel
//! has too few for the thousands a track load makes. Here small requests come from power of
//! two free lists cut out of large blocks; a large one is still a kernel block of its own. A
//! chunk of the lists goes back to the kernel only in [`oag_trim_heap`], and only when nothing
//! in it is live, so chunks are taken from the top of the heap: left between the large blocks,
//! they cut the free memory into pieces too small for a race.

use crate::sys::{self, SceSysMemBlockTypes, SceSysMemPartitionId, SceUid};
use alloc::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::fmt::Write;
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Bytes before every allocation: its list, or its kernel block and the way back to it.
const HEADER: usize = 16;
/// The largest slot of the lists, and the block they are cut from. A larger request is a
/// kernel block, given back when freed. Smaller would make a race ask the kernel several
/// times a picture for its 9 to 14 KB buffers (`ports/psp/README.md`, "Memory").
const LARGEST: usize = 16 * 1024;
const CHUNK: usize = 256 * 1024;
const LISTS: usize = LARGEST.trailing_zeros() as usize + 1;
const LARGE: u32 = u32::MAX;

/// At the head of each chunk, in its own [`HEADER`] bytes.
struct Chunk {
    next: *mut Chunk,
    id: SceUid,
    /// Slots of this chunk handed out and not freed.
    live: u32,
}

struct State {
    chunks: *mut Chunk,
    free: [*mut u8; LISTS],
    next: *mut u8,
    end: *mut u8,
}

/// Global heap of every thread: `State` is accessed only while a [`Held`] lives, and no kernel
/// memory call is made while one does.
struct Heap(UnsafeCell<State>);

static LOCKED: AtomicBool = AtomicBool::new(false);

/// The heap's lock. Not `sceKernelCpuSuspendIntr`: the kernel links `Kernel_Library` by writing
/// one jump over a stub, and the `psp` crate's stub leaves an address in that jump's delay slot,
/// which a PSP runs and crashes on (an emulator does not).
struct Held;

impl Held {
    fn take() -> Self {
        while LOCKED.swap(true, Ordering::Acquire) {
            // Sleeping lets a holder of lower priority finish.
            unsafe { sys::sceKernelDelayThread(50) };
        }
        Held
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        LOCKED.store(false, Ordering::Release);
    }
}

unsafe impl Sync for Heap {}

/// The chunk a slot of the lists was cut from, as its header names it.
unsafe fn chunk_of(at: *mut u8) -> *mut Chunk {
    *at.sub(HEADER).cast::<u32>().add(1) as *mut Chunk
}

/// Gives back every chunk with nothing live in it. Free-list and chunk unlinking run under
/// the lock, and kernel frees run afterwards; it walks every free list, so it
/// belongs between races.
#[no_mangle]
pub unsafe fn oag_trim_heap() {
    let mut dead: *mut Chunk = ptr::null_mut();
    {
        let _held = Held::take();
        let state = &mut *ALLOC.0.get();
        for list in &mut state.free {
            let mut link: *mut *mut u8 = list;
            while !(*link).is_null() {
                let at = *link;
                if (*chunk_of(at)).live == 0 {
                    *link = *at.cast::<*mut u8>();
                } else {
                    link = at.cast();
                }
            }
        }
        let mut link: *mut *mut Chunk = &mut state.chunks;
        while !(*link).is_null() {
            let chunk = *link;
            if (*chunk).live > 0 {
                link = &mut (*chunk).next;
                continue;
            }
            *link = (*chunk).next;
            // The chunk being cut from goes with its uncut end.
            if state.end > chunk.cast()
                && state.end <= chunk.cast::<u8>().add(HEADER + CHUNK + HEADER)
            {
                state.next = ptr::null_mut();
                state.end = ptr::null_mut();
            }
            (*chunk).next = dead;
            dead = chunk;
        }
    }
    while !dead.is_null() {
        let chunk = dead;
        let next = (*chunk).next;
        let id = (*chunk).id;
        sys::sceKernelFreePartitionMemory(id);
        dead = next;
    }
}

/// What the newest chunk still has to cut: free to the program, taken to the kernel.
#[no_mangle]
pub unsafe fn oag_uncut() -> usize {
    let _held = Held::take();
    let state = &*ALLOC.0.get();
    state.end as usize - state.next as usize
}

/// The least the kernel has had free since the program last wrote its own figure here.
#[no_mangle]
pub static OAG_LOWEST_FREE: AtomicUsize = AtomicUsize::new(usize::MAX);

unsafe fn block(size: usize, end: SceSysMemBlockTypes) -> (SceUid, *mut u8) {
    let id = sys::sceKernelAllocPartitionMemory(
        SceSysMemPartitionId::SceKernelPrimaryUserPartition,
        &b"block\0"[0],
        end,
        size as u32,
        ptr::null_mut(),
    );
    if id.0 < 0 {
        return (id, ptr::null_mut());
    }
    OAG_LOWEST_FREE.fetch_min(sys::sceKernelTotalFreeMemSize(), Ordering::Relaxed);
    (id, sys::sceKernelGetBlockHeadAddr(id).cast())
}

unsafe extern "Rust" {
    /// Says it on the screen, without allocating. The program's: this crate draws no words.
    safe fn oag_say_out_of_memory(wanted: usize);
}

/// Appends `oom.txt` with what was asked for and what the kernel had left, says so on the
/// screen and stops until HOME: the abort that would follow a failed allocation writes nothing
/// and can hang the console. Nothing here allocates.
unsafe fn say_failed(wanted: usize) -> ! {
    let mut line = Line([0; 128], 0);
    let _ = writeln!(
        line,
        "allocation failed: wanted {wanted} B, free largest {} total {} B",
        sys::sceKernelMaxFreeMemSize(),
        sys::sceKernelTotalFreeMemSize()
    );
    let file = sys::sceIoOpen(
        b"oom.txt\0".as_ptr(),
        sys::IoOpenFlags::WR_ONLY | sys::IoOpenFlags::CREAT | sys::IoOpenFlags::APPEND,
        0o777,
    );
    if file.0 >= 0 {
        sys::sceIoWrite(file, line.0.as_ptr().cast(), line.1);
        sys::sceIoClose(file);
    }
    // Time for the GE to finish a list it may still be drawing over the text.
    sys::sceKernelDelayThread(100_000);
    sys::sceDisplaySetMode(sys::DisplayMode::Lcd, 480, 272);
    sys::sceDisplaySetFrameBuf(
        sys::sceGeEdramGetAddr(),
        512,
        sys::DisplayPixelFormat::Psm8888,
        sys::DisplaySetBufSync::NextFrame,
    );
    oag_say_out_of_memory(wanted);
    loop {
        sys::sceKernelSleepThread();
    }
}

struct Line([u8; 128], usize);

impl Write for Line {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = (self.1 + text.len()).min(self.0.len());
        self.0[self.1..end].copy_from_slice(&text.as_bytes()[..end - self.1]);
        self.1 = end;
        Ok(())
    }
}

unsafe fn put(at: *mut u8, list: u32, id: SceUid, back: usize) {
    let words = at.sub(HEADER).cast::<u32>();
    *words = list;
    *words.add(1) = id.0 as u32;
    *words.add(2) = back as u32;
}

unsafe impl GlobalAlloc for Heap {
    #[inline(never)]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align().max(HEADER);
        if align > HEADER || layout.size() > LARGEST - HEADER {
            let (id, head) = block(layout.size() + HEADER + align, SceSysMemBlockTypes::Low);
            if head.is_null() {
                say_failed(layout.size());
            }
            let mut at = head.add(HEADER);
            at = at.add(at.align_offset(align));
            put(at, LARGE, id, 0);
            return at;
        }
        let slot = (layout.size() + HEADER).next_power_of_two().max(2 * HEADER);
        let list = slot.trailing_zeros() as usize;
        {
            let _held = Held::take();
            let state = &mut *self.0.get();
            let free = state.free[list];
            if !free.is_null() {
                state.free[list] = *free.cast::<*mut u8>();
                (*chunk_of(free)).live += 1;
                return free;
            }
            if state.end as usize - state.next as usize >= slot {
                let at = state.next.add(HEADER);
                state.next = state.next.add(slot);
                // The newest chunk is the one being cut from.
                (*state.chunks).live += 1;
                put(at, list as u32, SceUid(state.chunks as i32), 0);
                return at;
            }
        }

        let (id, head) = block(CHUNK + 2 * HEADER, SceSysMemBlockTypes::High);
        if head.is_null() {
            say_failed(CHUNK);
        }
        let chunk = head.add(head.align_offset(HEADER)).cast::<Chunk>();

        let _held = Held::take();
        let state = &mut *self.0.get();
        chunk.write(Chunk {
            next: state.chunks,
            id,
            live: 0,
        });
        state.chunks = chunk;
        state.next = chunk.cast::<u8>().add(HEADER);
        state.end = state.next.add(CHUNK);
        let at = state.next.add(HEADER);
        state.next = state.next.add(slot);
        (*chunk).live += 1;
        put(at, list as u32, SceUid(chunk as i32), 0);
        at
    }

    #[inline(never)]
    unsafe fn dealloc(&self, at: *mut u8, _: Layout) {
        let words = at.sub(HEADER).cast::<u32>();
        let list = *words;
        if list == LARGE {
            sys::sceKernelFreePartitionMemory(SceUid(*words.add(1) as i32));
            return;
        }
        let _held = Held::take();
        let state = &mut *self.0.get();
        (*chunk_of(at)).live -= 1;
        *at.cast::<*mut u8>() = state.free[list as usize];
        state.free[list as usize] = at;
    }
}

#[global_allocator]
static ALLOC: Heap = Heap(UnsafeCell::new(State {
    chunks: ptr::null_mut(),
    free: [ptr::null_mut(); LISTS],
    next: ptr::null_mut(),
    end: ptr::null_mut(),
}));

// The rest is the `psp` crate's own (MIT).
#[cfg(not(feature = "std"))]
#[alloc_error_handler]
fn aeh(_: Layout) -> ! {
    loop {
        core::hint::spin_loop()
    }
}

#[path = "mem.rs"]
mod mem;

#[no_mangle]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn memset(ptr: *mut u8, value: u32, num: usize) -> *mut u8 {
    mem::fill(ptr, value as u8, num);
    ptr
}

#[no_mangle]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, num: usize) -> *mut u8 {
    mem::forward(dst, src, num);
    dst
}

// Out of line: every string comparison in the program otherwise carries its own copy.
#[no_mangle]
#[inline(never)]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn memcmp(ptr1: *const u8, ptr2: *const u8, num: usize) -> i32 {
    mem::compare(ptr1, ptr2, num)
}

#[no_mangle]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn memmove(dst: *mut u8, src: *const u8, num: usize) -> *mut u8 {
    if (dst as usize) <= src as usize {
        mem::forward(dst, src, num);
    } else {
        mem::backward(dst, src, num);
    }
    dst
}

#[no_mangle]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn strlen(s: *mut u8) -> usize {
    let mut len = 0;

    while *s.add(len) != 0 {
        len += 1;
    }

    len
}
