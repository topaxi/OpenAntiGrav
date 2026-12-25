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
}
