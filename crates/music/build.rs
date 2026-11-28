//! Sets `cfg(oag_libavcodec)` on the targets `Cargo.toml` gives the crate
//! `oag-avcodec`: the two lists are one rule (ADR-0101).

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(oag_libavcodec)");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let target_os = var("CARGO_CFG_TARGET_OS");
    let gnu_windows = target_os == "windows" && var("CARGO_CFG_TARGET_ENV") == "gnu";
    if matches!(target_os.as_str(), "linux" | "android" | "ios") || gnu_windows {
        println!("cargo::rustc-cfg=oag_libavcodec");
    }
}
