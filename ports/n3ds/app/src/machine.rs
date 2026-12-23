//! What the console says about itself, and the New 3DS's faster mode. Every line starts
//! with `#`, so the result files of two machines still compare.

use std::arch::asm;

/// The rate of `svcGetSystemTick`, which stays the same in either clock mode.
const TICKS_PER_SECOND: f64 = ctru_sys::SYSCLOCK_ARM11 as f64;

/// System ticks for a fixed count of a two-instruction loop. Only the ratio of two calls
/// means anything: the faster clock makes the same loop take fewer ticks.
fn loop_ticks() -> u64 {
    // SAFETY: reads the system tick counter.
    let start = unsafe { ctru_sys::svcGetSystemTick() };
    // SAFETY: counts one register down to zero.
    unsafe {
        asm!("2:", "subs {0}, {0}, #1", "bne 2b", inout(reg) 20_000_000_u32 => _);
    }
    // SAFETY: as above.
    unsafe { ctru_sys::svcGetSystemTick() - start }
}

/// Switches the 804 MHz clock and the L2 cache on where there are any, and returns the
/// lines that say what was found. Needs `Apt` to be open.
pub fn start() -> Vec<String> {
    let mut new_model = false;
    // SAFETY: the pointer is a live `bool`.
    let asked = unsafe { ctru_sys::APT_CheckNew3DS(&raw mut new_model) };
    let normal = loop_ticks();
    // SAFETY: a documented libctru call; it does nothing on an old 3DS.
    unsafe { ctru_sys::osSetSpeedupEnable(true) };
    let fast = loop_ticks();
    let mb = |bytes: u32| f64::from(bytes) / 1_048_576.0;
    // SAFETY: each call only reads kernel or libctru state.
    let (total, free, heap, linear, linear_free, vram_free) = unsafe {
        let region = ctru_sys::MEMREGION_APPLICATION;
        (
            ctru_sys::osGetMemRegionSize(region),
            ctru_sys::osGetMemRegionFree(region),
            ctru_sys::envGetHeapSize(),
            ctru_sys::envGetLinearHeapSize(),
            ctru_sys::linearSpaceFree(),
            ctru_sys::vramSpaceFree(),
        )
    };
    vec![
        format!("# APT_CheckNew3DS: new {new_model}, result {asked:#x}"),
        format!(
            "# memory, application region (osGetMemRegionSize/Free): {:.1} MB, {:.1} MB free",
            mb(total),
            mb(free)
        ),
        format!(
            "# memory given to this program (envGetHeapSize + envGetLinearHeapSize): heap {:.1} MB, linear {:.1} MB ({:.1} MB free), VRAM free {:.1} MB",
            mb(heap),
            mb(linear),
            mb(linear_free),
            mb(vram_free)
        ),
        format!(
            "# clock, a fixed loop before and after osSetSpeedupEnable(true): {:.1} ms, {:.1} ms (ratio {:.2}; about 3 means 804 MHz is on)",
            normal as f64 / TICKS_PER_SECOND * 1e3,
            fast as f64 / TICKS_PER_SECOND * 1e3,
            normal as f64 / fast as f64
        ),
    ]
}
