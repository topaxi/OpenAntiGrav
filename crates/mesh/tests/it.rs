//! Every integration test of this crate, linked into one binary.
//!
//! One binary compiles the shared generic code once and links once;
//! `Cargo.toml` sets `autotests = false` and names this file as the only
//! `[[test]]`. A test keeps its name behind its file's module:
//! `cargo nextest run -p oag-mesh <file>::` runs one file's tests.
//!
//! A new test file is only compiled once it is listed here, and
//! `every_test_file_is_listed` below fails until it is.

mod archive_cache;
mod authored_mips_ground_truth;
mod depth_bias_ground_truth;
mod hd_lod_ground_truth;
mod hd_speed_pad_owner_ground_truth;
mod hd_zone_ne_census_ground_truth;
mod hd_zone_wave_census_ground_truth;
mod omega_hull_vertex_colour_ground_truth;
mod omega_material_clock_ground_truth;
mod omega_pvs_placement_ground_truth;
mod omega_vertex_lit_ground_truth;
mod psp2_airbrake_flaps_ground_truth;
mod psp2_backface_cull_ground_truth;
mod psp2_banner_skin_ground_truth;
mod psp2_decal_road_ground_truth;
mod psp2_material_clock_ground_truth;
mod psp2_nitro_hull_ground_truth;
mod psp2_scenery_animation_ground_truth;
mod psp2_texture_dedupe_ground_truth;
mod psp2_window_glass_ground_truth;
mod pure_no_fog_ground_truth;
mod pure_track_shadow_ground_truth;
mod rcs_siblings_ground_truth;
mod shake_ground_truth;
mod track_albedo;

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
