//! The PSP's allocator for the engine, put in place of the `psp` crate's by
//! `build-pulse.sh`. The crate's asks the kernel for a block per allocation, and the kernel
//! has too few for the thousands a track load makes. Here small requests come from power of
//! two free lists cut out of large blocks; a large one is still a kernel block of its own.

use crate::sys::{self, SceSysMemBlockTypes, SceSysMemPartitionId, SceUid};
use alloc::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;

/// Bytes before every allocation: its list, or its kernel block and the way back to it.
const HEADER: usize = 16;
/// The largest slot of the lists, and the block they are cut from.
const LARGEST: usize = 32 * 1024;
const CHUNK: usize = 256 * 1024;
const LISTS: usize = 16;
const LARGE: u32 = u32::MAX;

struct State {
    free: [*mut u8; LISTS],
    next: *mut u8,
    end: *mut u8,
}

/// One thread allocates: the prototype starts no other.
struct Heap(UnsafeCell<State>);

unsafe impl Sync for Heap {}

unsafe fn block(size: usize) -> (SceUid, *mut u8) {
    let id = sys::sceKernelAllocPartitionMemory(
        SceSysMemPartitionId::SceKernelPrimaryUserPartition,
        &b"block\0"[0],
        SceSysMemBlockTypes::Low,
        size as u32,
        ptr::null_mut(),
    );
    if id.0 < 0 {
        return (id, ptr::null_mut());
    }
    (id, sys::sceKernelGetBlockHeadAddr(id).cast())
}

unsafe fn put(at: *mut u8, list: u32, id: SceUid, back: usize) {
    let words = at.sub(HEADER).cast::<u32>();
    *words = list;
    *words.add(1) = id.0 as u32;
    *words.add(2) = back as u32;
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align().max(HEADER);
        let slot = (layout.size() + HEADER).next_power_of_two().max(2 * HEADER);
        if align > HEADER || slot > LARGEST {
            let (id, head) = block(layout.size() + HEADER + align);
            if head.is_null() {
                return head;
            }
            let mut at = head.add(HEADER);
            at = at.add(at.align_offset(align));
            put(at, LARGE, id, 0);
            return at;
        }
        let state = &mut *self.0.get();
        let list = slot.trailing_zeros() as usize;
        let free = state.free[list];
        if !free.is_null() {
            state.free[list] = *free.cast::<*mut u8>();
            return free;
        }
        if state.end as usize - (state.next as usize) < slot {
            let (_, head) = block(CHUNK + HEADER);
            if head.is_null() {
                return head;
            }
            state.next = head.add(head.align_offset(HEADER));
            state.end = state.next.add(CHUNK);
        }
        let at = state.next.add(HEADER);
        state.next = state.next.add(slot);
        put(at, list as u32, SceUid(0), 0);
        at
    }

    unsafe fn dealloc(&self, at: *mut u8, _: Layout) {
        let words = at.sub(HEADER).cast::<u32>();
        let list = *words;
        if list == LARGE {
            sys::sceKernelFreePartitionMemory(SceUid(*words.add(1) as i32));
            return;
        }
        let state = &mut *self.0.get();
        *at.cast::<*mut u8>() = state.free[list as usize];
        state.free[list as usize] = at;
    }
}

#[global_allocator]
static ALLOC: Heap = Heap(UnsafeCell::new(State {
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

#[no_mangle]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn memset(ptr: *mut u8, value: u32, num: usize) -> *mut u8 {
    let mut i = 0;

    while i < num {
        *((ptr as usize + i) as *mut u8) = value as u8;
        i += 1;
    }

    ptr
}

#[no_mangle]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, num: isize) -> *mut u8 {
    let mut i = 0;

    while i < num {
        *((dst as isize + i) as *mut u8) = *((src as isize + i) as *mut u8);
        i += 1;
    }

    dst
}

#[no_mangle]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn memcmp(ptr1: *mut u8, ptr2: *mut u8, num: usize) -> i32 {
    let mut i = 0;

    while i < num {
        let val1 = *((ptr1 as usize + i) as *mut u8);
        let val2 = *((ptr2 as usize + i) as *mut u8);
        let diff = val1 as i32 - val2 as i32;

        if diff != 0 {
            return diff;
        }

        i += 1;
    }

    0
}

#[no_mangle]
#[cfg(not(feature = "stub-only"))]
unsafe extern "C" fn memmove(dst: *mut u8, src: *mut u8, num: isize) -> *mut u8 {
    if dst < src {
        let mut i = 0;

        while i < num {
            *((dst as isize + i) as *mut u8) = *((src as isize + i) as *mut u8);
            i += 1;
        }
    } else {
        let mut i = num - 1;

        while i >= 0 {
            *((dst as isize + i) as *mut u8) = *((src as isize + i) as *mut u8);
            i -= 1;
        }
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
