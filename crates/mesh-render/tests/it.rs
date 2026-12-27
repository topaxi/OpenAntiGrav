//! Every integration test of this crate, linked into one binary.
//!
//! One binary compiles the shared generic code once and links once;
//! `Cargo.toml` sets `autotests = false` and names this file as the only
//! `[[test]]`. A test keeps its name behind its file's module:
//! `cargo nextest run -p oag-mesh-render <file>::` runs one file's tests.
//!
//! A new test file is only compiled once it is listed here, and
//! `every_test_file_is_listed` below fails until it is.

mod archive_cache;
mod clamp_textures;
mod hd_cap_scroll_lit_path;
mod hd_picture_tint_ground_truth;
mod hd_sky_reflection_ground_truth;
mod lowered;
mod omega_crowd_shadowed_check;
mod omega_glass_reflect_check;
mod omega_normal_map_ground_truth;
mod omega_panel_map_ground_truth;
mod omega_tarmac_markings_ground_truth;
mod omega_transparency_ground_truth;
mod psp2_alpha_emissive_ground_truth;
mod psp2_authored_mips_ground_truth;
mod psp2_banner_art_ground_truth;
mod psp2_cannon_bolt_ground_truth;
mod psp2_decal_lerp_ground_truth;
mod psp2_electricity_ground_truth;
mod psp2_hull_vertex_colour_ground_truth;
mod psp2_reflective_window_ground_truth;
mod psp2_sign_glow_ground_truth;
mod psp2_static_hologram_ground_truth;
mod psp2_twin_blend_ground_truth;
mod psp2_two_taps_frames;
mod psp2_weapon_glow_ground_truth;
mod track_albedo;

mod alpha_test_cutout;
mod cutout_then_transparent;
mod depth_bias_coplanar;
mod gantry_zone_exempt;
mod hd_absorb_shell_output_scale;
mod hd_airbrake_flaps_ground_truth;
mod hd_ambient_role_census_ground_truth;
mod hd_banner_art_ground_truth;
mod hd_behind_glass_ground_truth;
mod hd_billboard_glass_ground_truth;
mod hd_bomb_lit_path;
mod hd_chevron_pulse_ground_truth;
mod hd_chevron_pulse_lit_path;
mod hd_crowd_bustle_lit_path;
mod hd_emissive_glow_ground_truth;
mod hd_emissive_lit_path;
mod hd_flame_encoded_tap;
mod hd_gantry_curve_replay_ground_truth;
mod hd_holo_billboard_ground_truth;
mod hd_holo_billboard_lit_path;
mod hd_hud_glow_lit_path;
mod hd_hull_colour_factor_ground_truth;
mod hd_hull_env_probe;
mod hd_hull_glow_role_ground_truth;
mod hd_hull_normal_lit_path;
mod hd_light_bar_ground_truth;
mod hd_light_cone_ground_truth;
mod hd_light_cone_lit_path;
mod hd_lightmapped_albedo_ground_truth;
mod hd_lightmapped_emissive_ground_truth;
mod hd_lit_alpha_ground_truth;
mod hd_mag_wave_ground_truth;
mod hd_mag_wave_lit_path;
mod hd_original_speed_pad_ground_truth;
mod hd_pad_ne_ground_truth;
mod hd_pad_ne_lit_path;
mod hd_plasma_ribbon_lit_path;
mod hd_program_glow_ground_truth;
mod hd_program_glow_mask;
mod hd_quake_lift;
mod hd_rock_blend_ground_truth;
mod hd_scenery_animation_ground_truth;
mod hd_sea_planar_lit_path;
mod hd_shadowed_track_redraw;
mod hd_snow_rock_ground_truth;
mod hd_snow_rock_lit_path;
mod hd_specular_exponent_ground_truth;
mod hd_spu_vertex_light;
mod hd_static_hologram_ground_truth;
mod hd_static_hologram_lit_path;
mod hd_track_surface_ground_truth;
mod hd_twin_blend_ground_truth;
mod hd_twin_blend_lit_path;
mod hd_uv_overlay_ground_truth;
mod hd_uv_overlay_lit_path;
mod hd_vertex_scroll_ground_truth;
mod hd_vineta_ceiling_ground_truth;
mod hd_water_ground_truth;
mod hd_weapon_pad_glow_ground_truth;
mod hd_zone_light_cells_ground_truth;
mod model_digest;
mod moving_normal_inverse_transpose;
mod msaa_load_keeps_view;
mod msaa_resolve_viewport;
mod node_anim_pipeline;
mod omega_crowd_lit_path;
mod omega_nova_prelit;
mod omega_panel_map_lit_path;
mod omega_sea_lit_path;
mod omega_shield_lightning_lit_path;
mod omega_tarmac_lit_path;
mod own_shield_lit_path;
mod psp2_circuit_pads_ground_truth;
mod psp2_engine_additive_flame;
mod psp2_engine_flare_ground_truth;
mod psp2_glow_ground_truth;
mod psp2_nova_sun_mask_smooth;
mod psp2_reflective_window_lit_path;
mod psp2_vertex_blend_lit_path;
mod psp2_video_screen_lit_path;
mod psp2_zone_hull_ground_truth;
mod psp_slope_lod;
mod readback;
mod shader_census_ground_truth;
mod tangent_guarded_fetches;
mod threaded_pipelines;
mod velocity_target;
mod vertex_buffer_census_ground_truth;
mod vita_emistint_lit_path;
mod vita_fc17_edge_lit_path;
mod vita_glass_grab_lit_path;
mod vita_hull_albedo_lit_path;
mod vita_lit_laws;
mod vita_nova_phong_lit_path;
mod vita_tech_de_ra;
mod weapon_pad_order_ground_truth;
mod zone_cube;
mod zone_fins;
mod zone_recolour;
mod zone_spu_light;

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
