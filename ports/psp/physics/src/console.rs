//! The PSP's side: both clocks, one screen, `result.txt` beside the program.

use alloc::{format, string::String, vec::Vec};

use psp::sys;

use crate::rows;

/// The float unit's control register as the kernel gave it, after which its exceptions are
/// off: with one on, a 0/0 stops the program on the console and not in PPSSPP.
fn mask_float_traps() -> (u32, u32) {
    let (before, after): (u32, u32);
    // SAFETY: reads and writes this thread's floating point control register only.
    unsafe {
        core::arch::asm!(
            ".set push",
            ".set noat",
            "cfc1 {before}, $31",
            "nop",
            "and {after}, {before}, {keep}",
            "ctc1 {after}, $31",
            "nop",
            ".set pop",
            before = out(reg) before,
            after = out(reg) after,
            keep = in(reg) !0x0000_0f80_u32,
        );
    }
    (before, after)
}

fn float_status() -> u32 {
    let status: u32;
    // SAFETY: reads the floating point control register.
    unsafe {
        core::arch::asm!(".set push", ".set noat", "cfc1 {0}, $31", "nop", ".set pop", out(reg) status)
    };
    status
}

fn clock() -> u64 {
    // SAFETY: reads the system timer.
    u64::from(unsafe { sys::sceKernelGetSystemTimeLow() }) * 1000
}

fn set_clock(mhz: i32) -> i32 {
    // SAFETY: the two settings the firmware offers games: 222 and 333 MHz.
    unsafe {
        sys::scePowerSetClockFrequency(mhz, mhz, mhz / 2);
        sys::scePowerGetCpuClockFrequency()
    }
}

fn write(lines: &[String]) {
    let mut text = String::new();
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    // SAFETY: the path ends in a nul and the handle is closed.
    unsafe {
        let file = sys::sceIoOpen(
            c"result.txt".as_ptr().cast(),
            sys::IoOpenFlags::WR_ONLY | sys::IoOpenFlags::CREAT | sys::IoOpenFlags::TRUNC,
            0o777,
        );
        if file.0 >= 0 {
            sys::sceIoWrite(file, text.as_ptr().cast(), text.len());
            sys::sceIoClose(file);
        }
    }
}

fn show(lines: &mut Vec<String>, line: String) {
    psp::dprintln!("{}", line);
    lines.push(line);
}

/// `sqrt.s` against the correctly rounded root, over every 2039th bit pattern of `range`: the
/// count tried and of those that differ.
fn square_roots(range: core::ops::Range<u32>) -> (u32, u32) {
    let (mut tried, mut differ) = (0, 0);
    for bits in range.step_by(2039) {
        let x = f32::from_bits(bits);
        let hardware: f32;
        // SAFETY: one FPU instruction on a register.
        unsafe { core::arch::asm!("sqrt.s {0}, {1}", out(freg) hardware, in(freg) x) };
        // Rounding the 64-bit root once more gives the correctly rounded 32-bit one.
        let exact = libm::sqrt(f64::from(x)) as f32;
        tried += 1;
        differ += u32::from(hardware.to_bits() != exact.to_bits());
    }
    (tried, differ)
}

fn wait_for_cross() {
    let mut pad = sys::SceCtrlData::default();
    loop {
        // SAFETY: reads the buttons into `pad` and waits for the screen's blank.
        unsafe {
            sys::sceCtrlReadBufferPositive(&mut pad, 1);
            sys::sceDisplayWaitVblankStart();
        }
        if pad.buttons.contains(sys::CtrlButtons::CROSS) {
            return;
        }
    }
}

pub fn run() {
    psp::enable_home_button();
    let fcr31 = mask_float_traps();
    // SAFETY: the two calls read the user partition's free memory.
    let (largest, total) = unsafe {
        (
            sys::sceKernelMaxFreeMemSize(),
            sys::sceKernelTotalFreeMemSize(),
        )
    };
    let lines = &mut Vec::new();
    show(
        lines,
        "OAG: ONE craft's physics, 3 committed rows. NOT the 8-craft race.".into(),
    );
    show(
        lines,
        format!("free at start: largest {largest} total {total} B"),
    );
    show(
        lines,
        format!("FCR31 {:08x}, then {:08x}", fcr31.0, fcr31.1),
    );
    show(
        lines,
        "us per tick; hash = the state hash, us per tick".into(),
    );
    show(
        lines,
        format!(
            "square root in this build: {}",
            if cfg!(feature = "hw-sqrt") {
                "sqrt.s (patched libm)"
            } else {
                "libm's software"
            }
        ),
    );
    for mhz in [222, 333] {
        let actual = set_clock(mhz);
        for row in rows::rows() {
            show(
                lines,
                format!(
                    "{actual} MHz {:?} {} {}",
                    row.script,
                    row.ticks,
                    if row.matches() { "MATCH" } else { "DIFFERS" }
                ),
            );
            show(
                lines,
                format!(" final {:016x} traj {:016x}", row.got.0, row.got.1),
            );
            if !row.matches() {
                show(
                    lines,
                    format!(
                        " WANT  {:016x} traj {:016x}",
                        row.expected.0, row.expected.1
                    ),
                );
            }
            show(lines, format!(" {}", rows::times(&row, clock)));
            write(lines);
        }
    }
    // Normal floats only: a subnormal may trap, and is tried after CROSS.
    let (tried, differ) = square_roots(f32::MIN_POSITIVE.to_bits()..f32::INFINITY.to_bits());
    show(
        lines,
        format!("sqrt.s against the exact root: {differ} of {tried} differ"),
    );
    let after = float_status();
    show(
        lines,
        format!("FCR31 after the runs {after:08x}. All saved: result.txt"),
    );
    show(
        lines,
        "PHOTO NOW. HOME quits. CROSS tries a subnormal (may crash).".into(),
    );
    write(lines);
    wait_for_cross();
    // With everything saved and photographed: what the float unit does with a subnormal result.
    let tiny = core::hint::black_box(f32::MIN_POSITIVE) * core::hint::black_box(0.5_f32);
    show(lines, format!("MIN_POSITIVE/2 = {:08x}", tiny.to_bits()));
    write(lines);
    let (tried, differ) = square_roots(1..f32::MIN_POSITIVE.to_bits());
    show(
        lines,
        format!("sqrt.s on subnormals: {differ} of {tried} differ"),
    );
    write(lines);
    loop {
        // SAFETY: waits for the screen's blank.
        unsafe { sys::sceDisplayWaitVblankStart() };
    }
}
