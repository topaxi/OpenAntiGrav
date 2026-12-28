//! The integration tests of this crate whose file name starts with `s` to
//! `z`, linked into one binary.
//!
//! Each `tests/<name>.rs` used to be its own test binary, and each one linked
//! the crate's whole dependency graph. `Cargo.toml` sets `autotests = false`
//! and lists one `[[test]]` per first-letter range instead: few enough links
//! to keep that saving, and enough binaries that a cold build compiles them in
//! parallel and an edit to one test file recompiles only its range. A test
//! keeps its name behind its file's module: `cargo nextest run -p oag-raceplay
//! <file>::` runs one file's tests.
//!
//! A new test file is only compiled once it is listed in the range its first
//! letter falls in, and `every_test_file_is_listed` below fails until it is.

// Tests index several parallel slot arrays with one slot; clippy 1.100 flags that.
#![allow(clippy::needless_range_loop)]

mod perturb;

mod scenery_fx_ground_truth;
mod sfx_2048_weapon_cues_ground_truth;
mod sfx_repeating_ground_truth;
mod sfx_timeline_ground_truth;
mod sfx_xfade_2048_ground_truth;
mod sfx_xfade_ground_truth;
mod sh_probes_ground_truth;
mod shadow_ground_truth;
mod shadow_stability_ground_truth;
mod shield_difficulty_ground_truth;
mod shield_drain_board;
mod ship_debris_ground_truth;
mod ship_spawn_ground_truth;
mod shuriken_ground_truth;
mod slipstream_energy_turbo_ground_truth;
mod slipstream_ground_truth;
mod sol_ground_truth;
mod speed_plan_ground_truth;
mod speed_plan_stamp_ground_truth;
mod stall_rescue_ground_truth;
mod start_gantry_board_grade_ground_truth;
mod start_gantry_clock_inherit_ground_truth;
mod start_gantry_go_hold_ground_truth;
mod start_gantry_hd_laps_ground_truth;
mod start_gantry_hd_mount_ground_truth;
mod start_gantry_omega_ground_truth;
mod start_gantry_report_ground_truth;
mod start_gantry_report_pure_ground_truth;
mod start_laser_rig_ground_truth;
mod start_line_ground_truth;
mod start_pose_ground_truth;
mod stereo_law_ground_truth;
mod stereo_sight_ground_truth;
mod stereo_tag_ground_truth;
mod stuck_census;
#[cfg(feature = "ballisticng")]
mod survey;
mod texture_file_ground_truth;
mod texture_file_listing_ground_truth;
mod texture_file_titles_ground_truth;
mod texture_pack_ground_truth;
mod texture_stream_ground_truth;
mod track_audio_hd_ground_truth;
mod track_pads_ground_truth;
mod track_props_ground_truth;
mod track_scenery_ground_truth;
mod track_shader_ground_truth;
mod track_ship_handling_ground_truth;
mod trackfile_ground_truth;
mod trail_hits_mod_ground_truth;
mod transit_ground_truth;
mod two_title_field_ground_truth;
mod view_independence_ground_truth;
mod vita_2048_campaign_grid_ground_truth;
mod vita_2048_countdown_ground_truth;
mod vita_2048_eliminator_ground_truth;
mod vita_2048_hud_event_ground_truth;
mod vita_2048_lighting_ground_truth;
mod vita_2048_original_ai_ground_truth;
mod vita_2048_sprite_flare_ground_truth;
mod vita_2048_wall_contact_ground_truth;
mod vita_2048_weapon_ribbons_ground_truth;
mod vita_2048_zone_scenery_ground_truth;
mod wall_collision_ground_truth;
mod wall_penalty_ground_truth;
mod water_tail_ground_truth;
mod weapon_floor_sweep;
mod weapon_slowdown_ground_truth;
mod weapons_row_ground_truth;
mod weather_ground_truth;
mod weather_splash_ground_truth;
mod window_flyby_ground_truth;
mod wrong_way_ground_truth;
mod zone_announcer_ground_truth;
mod zone_battle_bar_sweep;
mod zone_battle_ground_truth;
mod zone_class_2048_ground_truth;
mod zone_craft_ground_truth;
mod zone_fallback_ground_truth;
mod zone_grade_ground_truth;
mod zone_ground_truth;
mod zone_hover_sweep;
mod zone_sky_ground_truth;
mod zone_start_ground_truth;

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

mod zone_flaps_ground_truth;
mod zone_weapon_pads_ground_truth;
mod zz_contact_2048;
mod zz_contact_sweep;
