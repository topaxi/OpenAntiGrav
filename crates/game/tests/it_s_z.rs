//! The integration tests of this crate whose file name starts with `s` to
//! `z`, linked into one binary.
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

#[path = "support/front_end_seed.rs"]
mod front_end_seed;
mod save_icon_ground_truth;
mod scenery_sort_ground_truth;
mod selection_screens_ground_truth;
mod settings_schema;
mod sfx_ground_truth;
mod sfx_hd_held_ground_truth;
mod sfx_weapon_ground_truth;
mod shake_blur_ground_truth;
mod shield_shell_scroll_ground_truth;
mod shine_ground_truth;
mod skin_template_ground_truth;
mod spawn_heading_ground_truth;
mod speed_lap_2048_ground_truth;
mod speed_lap_hd_ground_truth;
mod split_end_race_ground_truth;
mod split_grid_ground_truth;
mod split_head_to_head_ground_truth;
mod split_hud_ground_truth;
mod split_recording_ground_truth;
mod split_screen_ground_truth;
mod start_countdown_ground_truth;
mod taller_window_ground_truth;
mod team_hull_ground_truth;
mod texture_detail_ground_truth;
mod texture_pack_frontend_ground_truth;
mod texture_pack_pcsx2_ground_truth;
mod texture_pack_titles;
mod title_behaviour_data;
mod track_audio_2048_ground_truth;
mod track_audio_ground_truth;
mod track_panel_ground_truth;
mod trail_order_ground_truth;
mod unlock_cards_pause_2048_ground_truth;
mod unlock_ground_truth;
mod variant_unlock_ground_truth;
mod vita_2048_boot_ground_truth;
mod vita_2048_button_shapes_ground_truth;
mod vita_2048_campaign_progress_ground_truth;
mod vita_2048_dlc_menus_ground_truth;
mod vita_2048_endrace_ground_truth;
mod vita_2048_event_card_ground_truth;
mod vita_2048_focus_ground_truth;
mod vita_2048_menu_walk_ground_truth;
mod vita_2048_music_ground_truth;
mod vita_2048_options_ground_truth;
mod vita_2048_season_cards_ground_truth;
mod vita_2048_sun_occlusion_box_ground_truth;
mod vita_2048_video_screens_ground_truth;
mod vpk_deflated_ground_truth;
mod weapon_stamp_ground_truth;
mod weather_pin_ground_truth;
mod web_official_mods;
mod window_layout_ground_truth;
mod window_seats_grid_ground_truth;
mod wreck_ground_truth;
mod wreck_voice_ground_truth;
mod zone_airbrake_flaps_ground_truth;
mod zone_preview_ground_truth;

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
