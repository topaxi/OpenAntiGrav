//! Compiles the WESL under `shaders/` to the plain WGSL `wgpu` is handed.
//!
//! Every artifact lands in `$OUT_DIR/<name>.wgsl` and is pulled in with
//! `include_str!`, so nothing past this script knows WESL exists. Every artifact,
//! and every plain `.wgsl` under `src/`, is validated with `naga` so a bad
//! shader fails the build.

/// `(artifact, module path, features switched on)`. One module may be built
/// more than once, as `prepare_inputs` is for MSAA.
const ARTIFACTS: &[(&str, &str, &[&str])] = &[
    ("anaglyph", "package::anaglyph", &[]),
    ("fxaa", "package::fxaa", &[]),
    ("led_wall", "package::led_wall", &[]),
    ("fill_depth", "package::fill_depth", &[]),
    ("smaa", "package::smaa", &[]),
    ("fsr1", "package::fsr1", &[]),
    ("motion_blur", "package::motion_blur", &[]),
    ("omega_tonemap", "package::omega_tonemap", &[]),
    ("omega_bloom", "package::omega_bloom", &[]),
    ("wo_composite", "package::wo_composite", &[]),
    ("wo_rings", "package::wo_rings", &[]),
    ("wo_rings_msaa", "package::wo_rings", &["msaa"]),
    ("hd_bloom", "package::hd_bloom", &[]),
    ("hd_zoom", "package::hd_zoom", &[]),
    ("photo_fx", "package::photo_fx", &[]),
    ("photo_fx_msaa", "package::photo_fx", &["msaa"]),
    ("ps2_bloom", "package::ps2_bloom", &[]),
    ("bloom", "package::bloom", &[]),
    ("fsr3_clear", "package::fsr3::clear", &[]),
    ("fsr3_prepare_inputs", "package::fsr3::prepare_inputs", &[]),
    (
        "fsr3_prepare_inputs_msaa",
        "package::fsr3::prepare_inputs",
        &["msaa"],
    ),
    ("fsr3_luma_pyramid", "package::fsr3::luma_pyramid", &[]),
    (
        "fsr3_shading_change_pyramid",
        "package::fsr3::shading_change_pyramid",
        &[],
    ),
    ("fsr3_shading_change", "package::fsr3::shading_change", &[]),
    (
        "fsr3_prepare_reactivity",
        "package::fsr3::prepare_reactivity",
        &[],
    ),
    (
        "fsr3_luma_instability",
        "package::fsr3::luma_instability",
        &[],
    ),
    ("fsr3_accumulate", "package::fsr3::accumulate", &[]),
    ("fsr3_rcas", "package::fsr3::rcas", &[]),
    // The passes upstream computes in halves, for a device with `SHADER_F16` (`Formats::half`).
    ("fsr3_accumulate_f16", "package::fsr3::accumulate", &["f16"]),
    // The passes that write a narrowed intermediate, built again with the formats upstream holds
    // them in (`Formats::narrow`). `clear`, `accumulate` and `rcas` write nothing that narrows.
    (
        "fsr3_prepare_inputs_narrow",
        "package::fsr3::prepare_inputs",
        &["narrow"],
    ),
    (
        "fsr3_prepare_inputs_msaa_narrow",
        "package::fsr3::prepare_inputs",
        &["msaa", "narrow"],
    ),
    (
        "fsr3_luma_pyramid_narrow",
        "package::fsr3::luma_pyramid",
        &["narrow"],
    ),
    (
        "fsr3_shading_change_pyramid_narrow",
        "package::fsr3::shading_change_pyramid",
        &["narrow"],
    ),
    (
        "fsr3_shading_change_narrow",
        "package::fsr3::shading_change",
        &["narrow"],
    ),
    (
        "fsr3_prepare_reactivity_narrow",
        "package::fsr3::prepare_reactivity",
        &["narrow"],
    ),
    (
        "fsr3_luma_instability_narrow",
        "package::fsr3::luma_instability",
        &["narrow"],
    ),
];

fn main() {
    for &(name, module, features) in ARTIFACTS {
        oag_shader_check::link("shaders", name, module, features);
    }
    // `screen.wgsl` is the prelude every screen-filter preset is compiled after:
    // it calls the preset's `param_*()` functions, so it is no module alone.
    // `Preset::new` validates it with each preset at runtime, and the presets
    // are covered by `oag-game`'s tests.
    oag_shader_check::check_dir("src", &["screen.wgsl"]);
    println!("cargo::rerun-if-changed=build.rs");
}
