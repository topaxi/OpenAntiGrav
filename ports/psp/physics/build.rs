//! Lifts the committed rows out of the main tree's determinism test, so no constant is
//! copied here.

use std::path::Path;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let test = Path::new(&manifest).join("../../../crates/physics/tests/determinism.rs");
    println!("cargo:rerun-if-changed={}", test.display());
    let source = std::fs::read_to_string(&test).unwrap();
    let start = source
        .find("const REFERENCE:")
        .expect("the test has its rows");
    let end = start + source[start..].find("\n];").expect("the rows close") + "\n];".len();
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("reference.rs");
    std::fs::write(out, &source[start..end]).unwrap();
}
