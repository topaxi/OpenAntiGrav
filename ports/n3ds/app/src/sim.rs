//! Stage 2 for a console: the shared scenario at both clocks, on screen and on the card.

use n3ds_sys as _;
use std::fs::File;
use std::io::{BufWriter, Write as _};

use ctru::prelude::*;

mod machine;

const RESULT: &str = "sdmc:/oag-n3ds/stage2.txt";

/// A line for the card and the screen.
fn say(file: &mut BufWriter<File>, line: &str) {
    println!("{line}");
    writeln!(file, "{line}").ok();
}

fn main() {
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.top_screen.borrow_mut());
    // Before the next frame is drawn, so a long computation does not start on a black screen.
    let show = || {
        // SAFETY: the screens are open (`gfx`); these push the console's pixels out.
        unsafe {
            ctru_sys::gfxFlushBuffers();
            ctru_sys::gfxSwapBuffers();
        }
        gfx.wait_for_vblank();
    };

    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    let mut file = BufWriter::new(File::create(RESULT).unwrap());
    let started = std::time::Instant::now();
    let clock = || started.elapsed().as_secs_f64();

    let new_model = machine::is_new();
    let model = if new_model { "New" } else { "old" };
    say(
        &mut file,
        &format!("# model: {model} 3DS, FPSCR {:08x}", machine::fpscr()),
    );
    for line in machine::memory() {
        say(&mut file, &line);
    }
    n3ds_scenario::facts(&mut |line| say(&mut file, line));
    // `facts` rounds a number to zero on purpose; the flags count from here.
    machine::clear_fp_flags();
    println!("checking the committed scenarios...");
    show();
    let (matched, rows) = n3ds_scenario::committed_rows(
        &mut |line| {
            writeln!(file, "{line}").ok();
        },
        &clock,
    );

    let mut results = Vec::new();
    let mut loops = [0.0; 2];
    for (index, (fast, name)) in [(false, "normal"), (true, "fast")].into_iter().enumerate() {
        machine::set_fast(fast);
        loops[index] = machine::loop_ms();
        println!("running the race, {name} clock...");
        show();
        writeln!(file, "# the race at the {name} clock").ok();
        // The tick lines of the first run alone: the second is checked by its hashes, and
        // two copies would break the comparison with the desktop's file.
        let run = n3ds_scenario::race(
            &mut |line| {
                if !fast || line.starts_with('#') {
                    writeln!(file, "{line}").ok();
                }
            },
            &clock,
        );
        file.flush().ok();
        results.push((name, run.matches_desktop(), run.times(), run.final_hash));
    }

    say(
        &mut file,
        &format!(
            "# loop: normal {:.1} ms, fast {:.1} ms, ratio {:.2} (3 = 804 MHz on)",
            loops[0],
            loops[1],
            loops[0] / loops[1]
        ),
    );
    // 0x80: a subnormal went into an operation. 0x08: a result was rounded to zero.
    let flags = machine::fpscr();
    let all_match = matched == rows && results.iter().all(|result| result.1);
    // A clear screen, so the summary is all there is to photograph.
    print!("\x1b[2J\x1b[H");
    say(
        &mut file,
        &format!("# {model} 3DS, FPSCR after the runs {flags:08x}"),
    );
    for line in machine::memory() {
        say(&mut file, &line);
    }
    println!(
        "loop ratio fast/normal: {:.2} (3 = 804 MHz)",
        loops[0] / loops[1]
    );
    for (name, matches, times, hash) in &results {
        say(&mut file, &format!("# {name} clock: {times}"));
        println!(
            "  hash {hash:016x} {}",
            if *matches { "MATCH" } else { "DIFFERS" }
        );
    }
    println!("committed scenarios: {matched} of {rows} match");
    say(
        &mut file,
        if all_match {
            "# RESULT: the hashes MATCH the desktop's."
        } else {
            "# RESULT: the hashes DO NOT MATCH the desktop's."
        },
    );
    writeln!(file, "# done in {:.1} s", clock()).ok();
    let saved = file.flush().is_ok();
    println!(
        "{}",
        if saved {
            "DONE. Saved to sdmc:/oag-n3ds/stage2.txt"
        } else {
            "DONE. The card could not be written."
        }
    );
    println!("Press START to quit.");

    while apt.main_loop() {
        hid.scan_input();
        if hid.keys_down().contains(KeyPad::START) {
            break;
        }
        gfx.wait_for_vblank();
    }
}
