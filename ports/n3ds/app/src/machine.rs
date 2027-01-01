//! What the console says about itself, and the New 3DS's faster mode.

use std::arch::asm;

/// The rate of `svcGetSystemTick`, which stays the same in either clock mode.
const TICKS_PER_SECOND: f64 = ctru_sys::SYSCLOCK_ARM11 as f64;

/// FPSCR: bits 24 (flush to zero) and 25 (default NaN) among them.
pub fn fpscr() -> u32 {
    let value: u32;
    // SAFETY: reading the VFP status register has no effect on anything.
    unsafe { asm!("vmrs {0}, fpscr", out(reg) value) };
    value
}

/// Clears the cumulative exception flags, so a later [`fpscr`] says what happened since.
pub fn clear_fp_flags() {
    // SAFETY: writes back the status register with only its six sticky flags cleared, which
    // no compiled code reads.
    unsafe { asm!("vmsr fpscr, {0}", in(reg) fpscr() & !0x9f) };
}

/// Whether this is a New 3DS, as `APT_CheckNew3DS` says. Needs `Apt` to be open.
pub fn is_new() -> bool {
    let mut new_model = false;
    // SAFETY: the pointer is a live `bool`.
    let asked = unsafe { ctru_sys::APT_CheckNew3DS(&raw mut new_model) };
    asked == 0 && new_model
}

/// What this 3DS serves of the shared menu.
pub fn menu_support() -> std::borrow::Cow<'static, str> {
    n3ds_drive::menu::support(is_new())
}

/// The 804 MHz clock and the L2 cache, where there are any.
pub fn set_fast(fast: bool) {
    // SAFETY: a documented libctru call; it does nothing on an old 3DS.
    unsafe { ctru_sys::osSetSpeedupEnable(fast) };
}

/// Milliseconds for a fixed count of a two-instruction loop. Only the ratio of two calls
/// means anything: the faster clock makes the same loop take less time.
pub fn loop_ms() -> f64 {
    // SAFETY: reads the system tick counter.
    let start = unsafe { ctru_sys::svcGetSystemTick() };
    // SAFETY: counts one register down to zero.
    unsafe {
        asm!("2:", "subs {0}, {0}, #1", "bne 2b", inout(reg) 20_000_000_u32 => _);
    }
    // SAFETY: as above.
    let ticks = unsafe { ctru_sys::svcGetSystemTick() } - start;
    ticks as f64 / TICKS_PER_SECOND * 1e3
}

/// newlib's `struct mallinfo`, ten `size_t`; the eighth is the bytes in use.
#[repr(C)]
struct Mallinfo([usize; 10]);

unsafe extern "C" {
    fn mallinfo() -> Mallinfo;
}

/// Bytes of the heap in use.
pub fn used_heap() -> usize {
    // SAFETY: reads the allocator's state.
    unsafe { mallinfo() }.0[7]
}

/// The largest single block the linear heap can still give, by asking for it.
pub fn largest_linear() -> u32 {
    let (mut fits, mut over) = (0_u32, 33_554_432_u32);
    while over - fits > 4096 {
        let size = (fits + over) / 2;
        // SAFETY: a block given is freed at once, untouched; `linearFree` takes what
        // `linearAlloc` gave.
        unsafe {
            let at = ctru_sys::linearAlloc(size as usize);
            if at.is_null() {
                over = size;
            } else {
                ctru_sys::linearFree(at);
                fits = size;
            }
        }
    }
    fits
}

/// The memory the program was given and what is still free of it.
pub fn memory() -> Vec<String> {
    let mb = |bytes: u32| f64::from(bytes) / 1_048_576.0;
    // `vramSpaceFree` says 0 until libctru's VRAM allocator has been used once.
    // SAFETY: the block is freed again at once; `vramFree` takes a null pointer.
    unsafe { ctru_sys::vramFree(ctru_sys::vramAlloc(16)) };
    // SAFETY: each call only reads kernel or libctru state.
    let (total, free, heap, used, linear, linear_free, vram_free) = unsafe {
        let region = ctru_sys::MEMREGION_APPLICATION;
        (
            ctru_sys::osGetMemRegionSize(region),
            ctru_sys::osGetMemRegionFree(region),
            ctru_sys::envGetHeapSize(),
            mallinfo().0[7],
            ctru_sys::envGetLinearHeapSize(),
            ctru_sys::linearSpaceFree(),
            ctru_sys::vramSpaceFree(),
        )
    };
    vec![
        format!(
            "# application region (osGetMemRegionSize/Free): {:.1} MB, {:.1} MB free",
            mb(total),
            mb(free)
        ),
        format!(
            "# heap {:.1} MB ({:.2} used), linear {:.1} MB ({:.1} free, largest block {:.1}), VRAM free {:.1} MB",
            mb(heap),
            used as f64 / 1_048_576.0,
            mb(linear),
            mb(linear_free),
            mb(largest_linear()),
            mb(vram_free)
        ),
    ]
}
