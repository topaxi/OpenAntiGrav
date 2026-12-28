//! Compiles the header probe for the console, so `struct _reent` and `devoptab_t` are read from
//! the toolchain's headers and not restated by hand.

fn main() {
    println!("cargo:rerun-if-changed=c/layout.c");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("horizon") {
        return;
    }
    let devkitpro = std::env::var("DEVKITPRO").expect("DEVKITPRO is set for a console build");
    cc::Build::new()
        .compiler(format!("{devkitpro}/devkitARM/bin/arm-none-eabi-gcc"))
        .archiver(format!("{devkitpro}/devkitARM/bin/arm-none-eabi-ar"))
        .file("c/layout.c")
        .flag("-march=armv6k")
        .flag("-mtune=mpcore")
        .flag("-mfloat-abi=hard")
        .flag("-mtp=soft")
        .compile("n3ds_sys_layout");
}
