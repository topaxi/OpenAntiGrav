//! The 3DS's view fitted to the PSP's screen, the physics rows' committed values, and the
//! linker's order of functions, which `build-race.sh` makes from a first link (`order.py`).

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=PSP_ORDER");
    if let Ok(order) = std::env::var("PSP_ORDER") {
        println!("cargo:rustc-link-arg-bins=--symbol-ordering-file={order}");
        println!("cargo:rustc-link-arg-bins=--no-warn-symbol-ordering");
    }
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.join("../../..").canonicalize().unwrap();
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let read = |path: &str| {
        let path = root.join(path);
        println!("cargo:rerun-if-changed={}", path.display());
        std::fs::read_to_string(&path).unwrap()
    };
    let view = read("ports/n3ds/app/src/view.rs");
    assert!(view.contains("(400.0 / 240.0)"), "the 3DS's screen");
    let view: Vec<&str> = view.lines().filter(|l| !l.starts_with("//!")).collect();
    let view = view
        .join("\n")
        .replace("(400.0 / 240.0)", "(480.0 / 272.0)");
    std::fs::write(out.join("view.rs"), view).unwrap();

    let test = read("crates/physics/tests/determinism.rs");
    let start = test
        .find("const REFERENCE:")
        .expect("the test has its rows");
    let end = start + test[start..].find("\n];").expect("the rows close") + "\n];".len();
    std::fs::write(out.join("reference.rs"), &test[start..end]).unwrap();
}
