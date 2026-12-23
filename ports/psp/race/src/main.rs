#![no_main]
use n3ds_drive as _;
psp::module!("probe", 1, 0);
fn psp_main() {}
#[unsafe(no_mangle)]
extern "C" fn main(_: isize, _: *const *const u8) -> isize {
    println!("hello");
    0
}
