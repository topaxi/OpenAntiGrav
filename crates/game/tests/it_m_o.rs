//! The integration tests of this crate whose file name starts with `m` to
//! `o`, linked into one binary.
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

mod mag_floor_scroll_ground_truth;
mod magstrip_wire_2048_ground_truth;
mod magstrip_wire_hd_ground_truth;
mod medal_message_ground_truth;
mod menu_class_pin;
mod menu_definition_settings;
mod menu_desktop_identity;
mod menu_disc_help;
mod menu_graphics_advanced;
mod menu_marquee_capture_ground_truth;
mod menu_pilots_row;
mod menu_screen_filter;
mod menu_screen_size;
mod menu_sfx_ground_truth;
mod menu_stereo;
mod menu_water_row;
mod menu_web_rows;
mod mine_launch_audio_ground_truth;
mod mine_texture_scroll_ground_truth;
mod mod_shader_frame_ground_truth;
mod mode_data_ground_truth;
mod mods_ai_aim;
mod mods_effect_takeovers;
mod mods_fallback;
mod mods_list;
mod mods_menu;
mod mods_order;
mod mods_page;
mod mods_pages;
mod mods_switch;
mod mods_weapon_stats;
mod movie_container_audio_ground_truth;
mod movie_ground_truth;
mod mp_time_trial_ground_truth;
mod music_order_row;
mod music_pool_ground_truth;
mod music_resume_ground_truth;
mod net_fake_router;
mod net_hosted_ground_truth;
mod net_loyalty_ground_truth;
mod net_own_results_ground_truth;
mod net_play_rejoin;
mod net_rejoin_ground_truth;
mod net_skins_ground_truth;
mod now_playing_ground_truth;
mod official_remix;
mod omega_2048_map_ground_truth;
mod omega_base_only_ground_truth;
mod omega_campaign_launch_ground_truth;
mod omega_campaign_screens_ground_truth;
mod omega_colour_template_ground_truth;
mod omega_held_loops_ground_truth;
mod omega_hull_sh_ambient_ground_truth;
mod omega_menu_backdrop_ground_truth;
mod omega_menu_blocks_ground_truth;
mod omega_music_ground_truth;
mod omega_track_model_ground_truth;
mod original_ai_ground_truth;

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
mod omega_event_endrace_ground_truth;
mod omega_event_xp_ground_truth;
mod online_connect_ground_truth;
// The certificate authority the net tests issue from.
#[allow(dead_code, reason = "shared with oag-net's tests")]
#[path = "../../net/tests/pki.rs"]
mod pki;
