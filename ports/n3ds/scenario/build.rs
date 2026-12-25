//! Compiles the committed determinism scenarios of the main tree into this crate, so the
//! console runs them against the same reference constants. The test files are used as they
//! are; only their crate-level doc lines are dropped, so that `include!` accepts them.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    let crates = Path::new(&manifest).join("../../../crates");
    let support = crates.join("gameplay/tests/determinism_support/mod.rs");

    let suites = [
        (
            "physics_probe",
            "physics/tests/determinism.rs",
            "REFERENCE.iter().map(|&(ticks, script, f, t)| { let got = probe::run(script, ticks); (ticks, got.final_hash == f && got.trajectory_hash == t, got.final_hash, got.trajectory_hash) }).collect()",
        ),
        (
            "gameplay_rocket",
            "gameplay/tests/determinism.rs",
            "REFERENCE.iter().map(|&(ticks, f, t)| { let got = run(ticks); (ticks, got == (f, t), got.0, got.1) }).collect()",
        ),
        (
            "gameplay_volley",
            "gameplay/tests/determinism_volley.rs",
            "REFERENCE_VOLLEY.iter().map(|&(ticks, f, t)| { let got = run_volley(ticks); (ticks, got == (f, t), got.0, got.1) }).collect()",
        ),
    ];

    let mut all = String::new();
    for (name, file, body) in suites {
        let path = crates.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        let source = std::fs::read_to_string(&path).unwrap();
        let mut text = String::new();
        for line in source.lines().filter(|line| !line.starts_with("//!")) {
            if line == "mod determinism_support;" {
                writeln!(text, "#[path = {:?}]", support.display().to_string()).unwrap();
            }
            writeln!(text, "{line}").unwrap();
        }
        writeln!(
            text,
            "pub fn check() -> Vec<(u32, bool, u64, u64)> {{ {body} }}"
        )
        .unwrap();
        let generated = Path::new(&out).join(format!("{name}.rs"));
        std::fs::write(&generated, text).unwrap();
        writeln!(
            all,
            "#[allow(unused, clippy::all)]\npub mod {name} {{ include!({:?}); }}",
            generated.display().to_string()
        )
        .unwrap();
    }
    std::fs::write(Path::new(&out).join("committed.rs"), all).unwrap();
}
