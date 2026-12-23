//! Stage 2: the shared scenario, written to the card as it runs.

use std::io::Write as _;

use ctru::prelude::*;

mod machine;

/// FPSCR bits 24 (flush to zero) and 25 (default NaN).
fn fpscr() -> u32 {
    let value: u32;
    // SAFETY: reading the VFP status register has no effect on anything.
    unsafe { core::arch::asm!("vmrs {0}, fpscr", out(reg) value) };
    value
}

fn main() {
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.top_screen.borrow_mut());

    println!("running the simulation...");
    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    let file = std::fs::File::create("sdmc:/oag-n3ds/stage2.txt").unwrap();
    let mut file = std::io::BufWriter::new(file);
    let start = std::time::Instant::now();
    writeln!(file, "# fpscr {:08x}", fpscr()).unwrap();
    for line in machine::start() {
        println!("{line}");
        writeln!(file, "{line}").unwrap();
    }
    n3ds_scenario::run(
        &mut |line| {
            writeln!(file, "{line}").unwrap();
            if !line.starts_with("tick ") {
                println!("{line}");
            }
        },
        &|| start.elapsed().as_secs_f64(),
    );
    writeln!(file, "# done in {:.1} s", start.elapsed().as_secs_f64()).unwrap();
    file.flush().unwrap();
    println!("done, START to quit");

    while apt.main_loop() {
        hid.scan_input();
        if hid.keys_down().contains(KeyPad::START) {
            break;
        }
        gfx.wait_for_vblank();
    }
}
