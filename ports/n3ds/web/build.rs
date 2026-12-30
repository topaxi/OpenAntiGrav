//! The official mods' manifests, built into the module: a browser has no checkout to read
//! them from, and the converter applies them.

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo"))
        .join("../../../assets/mods/official");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&root)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    folders.retain(|folder| folder.join("oag-mod.toml").is_file());
    folders.sort();
    // A page built without them would write other weapon numbers than the command line.
    assert!(
        !folders.is_empty(),
        "no official mods in {}: init the submodule",
        root.display()
    );
    let mut list = String::from("pub const MANIFESTS: &[&str] = &[\n");
    for folder in folders {
        let manifest = folder.join("oag-mod.toml");
        println!("cargo:rerun-if-changed={}", manifest.display());
        writeln!(
            list,
            "    include_str!({:?}),",
            manifest.display().to_string()
        )
        .expect("a string");
    }
    list.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo"));
    std::fs::write(out.join("mods.rs"), list).expect("writing mods.rs");
}
