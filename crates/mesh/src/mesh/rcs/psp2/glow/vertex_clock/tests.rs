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
    authored_rate(&material(stem, params))
}

#[test]
fn the_zone_laser_scrolls_one_tile_a_second_in_v() {
    for stem in [
        "fc01_Effects_VScroll_Emissive_Alpha",
        "fc01_Effects_VScroll_Emissive_Alpha_glow",
    ] {
        assert_eq!(of(stem, &[]), Some([0.0, 1.0]), "{stem}");
    }
}

#[test]
fn a_uniform_clock_takes_the_material_s_own_rates() {
    let two = [("U_offest_per_second", -1.0), ("V_offest_per_second", 0.5)];
    assert_eq!(of("mr_uvanim_em_alpha", &two), Some([-1.0, 0.5]));
    let banner = "fc02_effects_vscroll_colour_emissive_alpha";
    let unit = [("TimeScaler", 0.11), ("Emissive_UV_Scale", 1.0)];
    assert_eq!(of(banner, &unit), Some([0.0, 0.11]));
    let scaled = [("TimeScaler", 0.11), ("Emissive_UV_Scale", 2.0)];
    assert_eq!(of(banner, &scaled), None);
}

#[test]
fn a_family_outside_the_table_a_missing_uniform_and_a_zero_rate_stay_still() {
    assert_eq!(of("cf_startbeam_glow", &[]), None);
    assert_eq!(
        of("mr_uvanim_em_alpha", &[("U_offest_per_second", 1.0)]),
        None
    );
    let zero = [("U_offest_per_second", 0.0), ("V_offest_per_second", 0.0)];
    assert_eq!(of("mr_uvanim_em_alpha", &zero), None);
}
