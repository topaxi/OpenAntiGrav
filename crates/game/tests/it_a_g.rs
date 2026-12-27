//! The integration tests of this crate whose file name starts with `a` to
//! `g`, linked into one binary.
//!
//! Each `tests/<name>.rs` used to be its own test binary, and each one linked
//! the crate's whole dependency graph. `Cargo.toml` sets `autotests = false`
//! and lists one `[[test]]` per first-letter range instead: few enough links
//! to keep that saving, and enough binaries that a cold build compiles them in
//! parallel and an edit to one test file recompiles only its range. A test
//! keeps its name behind its file's module: `cargo nextest run -p oag-game
//! <file>::` runs one file's tests.
//!
//! A new test file is only compiled once it is listed in the range its first
//! letter falls in, and `every_test_file_is_listed` below fails until it is.

// Tests index several parallel slot arrays with one slot; clippy 1.100 flags that.
#![allow(clippy::needless_range_loop)]

mod absorb_mask_ground_truth;
mod ahead_pipelines_ground_truth;
mod ai_speed_plan_sweep;
mod astc_quality_ground_truth;
mod benchmark_stats_ground_truth;
mod bomb_orbit_ground_truth;
mod boot_ground_truth;
mod boot_legal_wrap_ground_truth;
mod boot_notice_ground_truth;
mod campaign_cell_class_census_ground_truth;
mod campaign_cursor_ground_truth;
mod campaign_medal;
mod campaign_pointer_ground_truth;
mod campaign_return_2048_ground_truth;
mod caustic_pass_ground_truth;
mod cloud_drift_ground_truth;
mod cockpit_hit_ground_truth;
mod countdown_voice_ground_truth;
mod custom_campaign_ground_truth;
mod demo_ground_truth;
mod dlc_ground_truth;
mod drive_ground_truth;
mod early_pipelines_ground_truth;
mod endrace_prefetch_2048_ground_truth;
mod endrace_split_ground_truth;
mod endrace_trophy_ground_truth;
mod endrace_voice_ground_truth;
mod flaps_2048_ground_truth;
mod flyby_pane_ground_truth;
mod flyby_voice_ground_truth;
mod footer_hint_ground_truth;
#[path = "support/front_end_seed.rs"]
mod front_end_seed;
mod ghost_options_ground_truth;
mod glow_stamp_ground_truth;
mod group_volumes_2048_ground_truth;

/// A `tests/*.rs` file missing from every `tests/it*.rs` listing compiles into
/// nothing, and its tests stop running without a word.
#[test]
fn every_test_file_is_listed() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let files: Vec<(String, String)> = std::fs::read_dir(&tests)
        .expect("tests/ is readable")
        .map(|entry| entry.expect("tests/ entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .map(|path| {
            let stem = path.file_stem().and_then(|f| f.to_str()).expect("UTF-8");
            let text = std::fs::read_to_string(&path).expect("test file is readable");
            (stem.to_string(), text)
        })
        .collect();
    let listings: Vec<&str> = files
        .iter()
        .filter(|(_, text)| text.contains("fn every_test_file_is_listed()"))
        .map(|(_, text)| text.as_str())
        .collect();
    for (stem, text) in &files {
        if text.contains("fn every_test_file_is_listed()") {
            continue;
        }
        let line = format!("\nmod {stem};\n");
        let listed: usize = listings.iter().map(|l| l.matches(&line).count()).sum();
        assert_eq!(
            listed, 1,
            "tests/{stem}.rs is listed {listed} times in tests/it*.rs, not once"
        );
    }
}
