//! A line of text on the screen, printed from a heap string so the allocator runs too.

#![no_std]
#![no_main]

extern crate alloc;

psp::module!("oag_hello", 1, 1);

fn psp_main() {
    psp::enable_home_button();
    let sum: u32 = (1..=100).collect::<alloc::vec::Vec<u32>>().iter().sum();
    psp::dprintln!("OpenAntiGrav on PSP: heap sum 1..=100 = {sum}");
    loop {
        // SAFETY: waits for the display's vertical blank; no arguments, no state.
        unsafe { psp::sys::sceDisplayWaitVblankStart() };
    }
}
