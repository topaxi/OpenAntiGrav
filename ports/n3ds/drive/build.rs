//! Hashes the sources of the crates a speed plan is learned by, so a saved plan of another
//! planner is learned again (`src/plans.rs`).

use std::path::{Path, PathBuf};

const PLANNER_CRATES: [&str; 12] = [
    "ai", "core", "formats", "gameplay", "physics", "pulse", "race", "raceplay", "tables", "title",
    "vex", "weapons",
];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder)
        .expect("a source folder")
        .flatten()
    {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

fn main() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates");
    let mut found = Vec::new();
    for name in PLANNER_CRATES {
        let folder = crates.join(name).join("src");
        println!("cargo::rerun-if-changed={}", folder.display());
        sources(&folder, &mut found);
    }
    found.sort();
    // FNV-1a; the name in the file and its length keep one file from passing as two.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for path in found {
        let name = path.strip_prefix(&crates).expect("under crates").display();
        let bytes = std::fs::read(&path).expect("a source file");
        for byte in format!("{name}\0{}\0", bytes.len()).bytes().chain(bytes) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    println!("cargo::rustc-env=OAG_PLANNER={hash:016x}");
}
