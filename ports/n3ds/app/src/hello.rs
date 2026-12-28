//! Stage 1: one line on the screen, and the same line on the card.

use ctru::prelude::*;
use n3ds_sys as _;

fn main() {
    let apt = Apt::new().unwrap();
    let mut hid = Hid::new().unwrap();
    let gfx = Gfx::new().unwrap();
    let _console = Console::new(gfx.top_screen.borrow_mut());

    let line = "OpenAntiGrav on the 3DS: hello";
    println!("{line}");
    std::fs::create_dir_all("sdmc:/oag-n3ds").ok();
    std::fs::write("sdmc:/oag-n3ds/hello.txt", format!("{line}\n")).ok();

    while apt.main_loop() {
        hid.scan_input();
        if hid.keys_down().contains(KeyPad::START) {
            break;
        }
        gfx.wait_for_vblank();
    }
}
