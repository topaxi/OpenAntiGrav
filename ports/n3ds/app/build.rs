//! Assembles the vertex shader with devkitPro's `picasso`.

fn main() {
    let devkitpro = std::env::var("DEVKITPRO").unwrap_or_default();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=shaders/circuit.v.pica");
    let status = std::process::Command::new(format!("{devkitpro}/tools/bin/picasso"))
        .arg("-o")
        .arg(out.join("circuit.shbin"))
        .arg("shaders/circuit.v.pica")
        .status()
        .expect("picasso runs (set DEVKITPRO)");
    assert!(status.success(), "picasso failed");
    link_without_libsysbase(&out);
}

/// Keeps devkitARM's `libsysbase` out of the link, `n3ds-sys` standing in for it, and writes
/// each program's link map for `check-link.sh`.
fn link_without_libsysbase(out: &std::path::Path) {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rerun-if-changed=nosysbase.specs");
    println!("cargo:rustc-link-arg-bins=-specs={manifest}/nosysbase.specs");
    // `build.sh` names the folder its programs land in; without it the maps stay in `OUT_DIR`.
    println!("cargo:rerun-if-env-changed=OAG_N3DS_MAPS");
    let maps = std::env::var("OAG_N3DS_MAPS").map_or(out.to_path_buf(), Into::into);
    for bin in ["race", "soundtest", "hello", "sim", "circuit"] {
        println!(
            "cargo:rustc-link-arg-bin={bin}=-Wl,-Map={}/{bin}.map",
            maps.display()
        );
    }
}
