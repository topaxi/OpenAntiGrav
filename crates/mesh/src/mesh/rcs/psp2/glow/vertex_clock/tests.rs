use super::*;
use oag_rcs::rcsmodel::psp2::material::Param;

fn material(stem: &str, params: &[(&str, f32)]) -> Material {
    Material {
        name: format!("data/environments2048/sol/materials/{stem}.rcsmaterial"),
        technique: None,
        textures: Vec::new(),
        lightmap: None,
        params: params
            .iter()
            .map(|&(name, v)| Param {
                hash: name_hash(name),
                bits: vec![v.to_bits()],
            })
            .collect(),
        samplers: Vec::new(),
        state: None,
    }
}

fn of(stem: &str, params: &[(&str, f32)]) -> Option<[f32; 2]> {
    authored_rate(&material(stem, params)).map(|(rate, _)| rate)
}

#[test]
fn a_literal_clock_scrolls_one_tile_a_second_on_the_axis_its_program_adds_it_to() {
    assert_eq!(
        of("fc01_Effects_VScroll_Emissive_Alpha", &[]),
        Some([0.0, 1.0])
    );
    assert_eq!(
        of("fc01_Effects_VScroll_Emissive_Alpha_glow", &[]),
        Some([0.0, 1.0])
    );
    assert_eq!(of("cf_startbeam_glow", &[]), Some([0.0, 1.0]));
    assert_eq!(of("fc01_emissive_simple_uscroll", &[]), Some([1.0, 0.0]));
}

#[test]
fn a_uniform_clock_takes_the_material_s_own_rates() {
    let two = [("U_offest_per_second", -1.0), ("V_offest_per_second", 0.5)];
    for stem in [
        "mr_uvanim_em_alpha",
        "jd_uvanim_emissivealphamultiply",
    ] {
        assert_eq!(of(stem, &two), Some([-1.0, 0.5]), "{stem}");
    }
    assert_eq!(
        of(
            "mr_uvanimdiffusealphaemissive",
            &[
                ("Diffuse_U_offest_per_second", 0.0),
                ("Diffuse_V_offest_per_second", 0.082),
                ("Emissive_V_offest_per_second1", 0.5),
            ]
        ),
        Some([0.0, 0.082])
    );
    for stem in [
        "animating_traffic_cheaper",
        "outerstripeseffect",
        "scanlinetext",
        "aimi_text",
    ] {
        assert_eq!(of(stem, &[("Time_Mult", 0.2)]), Some([0.2, 0.0]), "{stem}");
    }
    assert_eq!(
        of("dc_hologramsigns", &[("TymeConstant", 1.0)]),
        Some([1.0, 0.0])
    );
    assert_eq!(
        of("dc_hologramstars", &[("TymeConstant", 0.25)]),
        Some([0.0, -0.25])
    );
    assert_eq!(
        of(
            "fc02_effects_vscroll_emissive_alpha_vertexcol",
            &[("Speed", 0.05)]
        ),
        Some([0.0, 0.05])
    );
}

#[test]
fn a_time_scaler_scroll_carries_the_program_s_v_scale() {
    let both = "fc02_effects_uscroll_vscroll_colour_emissive_alpha";
    let vertical = "fc02_effects_vscroll_colour_emissive_alpha";
    let scaled = [("TimeScaler", 0.11), ("Emissive_UV_Scale", 0.01)];
    let both = authored_rate(&material(both, &scaled));
    assert_eq!(both, Some(([0.11, 0.11], 0.01)));
    let vertical = authored_rate(&material(vertical, &scaled));
    assert_eq!(vertical, Some(([0.0, 0.11], 0.01)));
    // A family whose program does not scale ignores the uniform.
    let plain = [("Time_Mult", 0.2), ("Emissive_UV_Scale", 2.0)];
    let other = authored_rate(&material("outerstripeseffect", &plain));
    assert_eq!(other, Some(([0.2, 0.0], 1.0)));
}

#[test]
fn a_family_outside_the_table_a_missing_uniform_and_a_zero_rate_stay_still() {
    assert_eq!(of("cf_laserrail_cap", &[]), None);
    let authored = [("U_offest_per_second", 1.0), ("V_offest_per_second", 1.0)];
    assert_eq!(of("mr_uvanim_em_glow", &authored), None);
    assert_eq!(
        of("mr_uvanim_em_alpha", &[("U_offest_per_second", 1.0)]),
        None
    );
    let zero = [("U_offest_per_second", 0.0), ("V_offest_per_second", 0.0)];
    assert_eq!(of("mr_uvanim_em_alpha", &zero), None);
}
