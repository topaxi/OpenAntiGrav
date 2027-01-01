//! The committed physics rows on the PSP (at 222 and 333 MHz) or on the desktop.

#![cfg_attr(target_os = "psp", no_std)]
#![cfg_attr(target_os = "psp", no_main)]
#![cfg_attr(target_os = "psp", feature(asm_experimental_arch))]

extern crate alloc;

#[cfg(target_os = "psp")]
mod console;
mod rows;

#[cfg(target_os = "psp")]
psp::module!("oag_physics", 1, 1);

#[cfg(target_os = "psp")]
fn psp_main() {
    console::run();
}

#[cfg(not(target_os = "psp"))]
fn main() {
    use std::sync::OnceLock;
    fn clock() -> u64 {
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_nanos() as u64
    }
    println!(
        "desktop, glam's float functions: {}",
        if cfg!(feature = "glam-libm") {
            "libm (as the PSP's)"
        } else {
            "std"
        }
    );
    for row in rows::rows() {
        println!(
            "{:?} {} {} final {:016x} trajectory {:016x}",
            row.script,
            row.ticks,
            if row.matches() { "MATCH" } else { "DIFFERS" },
            row.got.0,
            row.got.1
        );
        // Twice unreported, so that caches and the clock have settled.
        for _ in 0..2 {
            rows::times(&row, clock);
        }
        println!("  us a tick: {}", rows::times(&row, clock));
    }
}
