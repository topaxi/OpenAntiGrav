//! Every integration test of this crate, linked into one binary.
//!
//! Each `tests/<name>.rs` used to be its own test binary, and each one linked
//! the crate's whole dependency graph. One binary compiles the shared generic
//! code once and links once; `Cargo.toml` sets `autotests = false` and names
//! this file as the only `[[test]]`. A test keeps its name behind its file's
//! module: `cargo nextest run -p oag-rcs <file>::` runs one file's tests.
//!
//! A new test file is only compiled once it is listed here, and
//! `every_test_file_is_listed` below fails until it is.

mod rcsmodel_common;

mod cannon_bolt_ground_truth;
mod coverage_ground_truth;
mod gcn_ground_truth;
mod gxp_electricity_ground_truth;
mod gxp_ground_truth;
mod hd_bitangent_sign_ground_truth;
mod hd_gantry_curve_ground_truth;
mod hd_lineage_blend_ground_truth;
mod hd_pvs_ground_truth;
mod hd_uv_flip_ground_truth;
mod magstrip_arc_fp_ground_truth;
mod omega_animation_ground_truth;
mod omega_declaration_ground_truth;
mod omega_material_param_ground_truth;
mod omega_nodes_ground_truth;
mod omega_vertex_colour_factor_ground_truth;
mod points2_ground_truth;
mod psp2_animation_ground_truth;
mod psp2_engine_trail_ground_truth;
mod psp2_flat_census_ground_truth;
mod psp2_holo_billboard_ground_truth;
mod psp2_material_param_ground_truth;
mod psp2_pvs_ground_truth;
mod psp2_rcsmodel_ground_truth;
mod psp2_sampler_use_ground_truth;
mod psp2_texcoord_flip_ground_truth;
mod rcsmaterial_ground_truth;
mod rcsmodel_decl_ground_truth;
mod rcsmodel_ground_truth;
mod rcsmodel_material_ground_truth;
mod rcsmodel_stride_ground_truth;
mod rcsmodel_surface_ground_truth;
mod rcsmodel_vertex_ground_truth;
mod specular_power_ground_truth;
mod start_gantry_2048_ground_truth;
mod weapon_glow_ground_truth;
mod zone_shader_census_ground_truth;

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
