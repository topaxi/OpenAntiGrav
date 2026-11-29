//! Sets `cfg(oag_libavcodec)` where `Cargo.toml` links `oag-avcodec` (ADR-0101): that
//! crate's build script says so, so the target list lives in `Cargo.toml` alone.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(oag_libavcodec)");
    if std::env::var_os("DEP_OAG_AVCODEC_FFMPEG_LINKED").is_some() {
        println!("cargo::rustc-cfg=oag_libavcodec");
    }
}
