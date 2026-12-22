use oag_rcs::rcsmodel::psp2::material::Param;

use super::*;

fn material(stem: &str, samplers: &[&str], params: &[(&str, f32)]) -> Material {
    Material {
        name: format!("x/materials/{stem}.rcsmaterial"),
        technique: None,
        textures: Vec::new(),
        lightmap: None,
        params: params
            .iter()
            .map(|&(name, value)| Param {
                hash: name_hash(name),
                bits: vec![value.to_bits()],
            })
            .collect(),
        samplers: samplers
            .iter()
            .map(|name| (name_hash(name), format!("{name}.gxt")))
            .collect(),
        state: None,
    }
}

fn glow(rate: [f32; 2], weight: GlowWeight) -> Surface {
    Surface::CapScroll {
        rate,
        weight,
        tint: [1.0; 3],
    }
}

#[test]
fn the_rail_blimp_and_landing_lamps_move_their_second_picture_at_the_clock() {
    for stem in [
        "cf_laserrail_cap",
        "cf_blimplights_anim",
        "jd_landinglights",
    ] {
        let m = material(stem, &["Texture1", "Texture2"], &[]);
        let r = of(&m).expect("admitted");
        assert_eq!(
            r.surface,
            glow([0.0, 1.0], GlowWeight::DiffuseAlpha),
            "{stem}"
        );
        assert_eq!(
            (r.base, r.moving, r.swapped),
            ("Texture1.gxt", "Texture2.gxt", false)
        );
    }
}

#[test]
fn the_offset_lamps_the_second_emissive_and_the_gradient_take_their_authored_uniform_and_axis() {
    let lamps = material(
        "cf_offset_animated_lights",
        &["Texture1", "Texture2"],
        &[("loops_per_sec", 0.25)],
    );
    assert_eq!(
        of(&lamps).unwrap().surface,
        glow([0.0, 0.25], GlowWeight::DiffuseAlpha)
    );
    let second = material(
        "mr_2nduvanimdiffuseemissive",
        &["DiffuseTexture", "EmissiveTexture"],
        &[("U_offest_per_second1", 0.2)],
    );
    assert_eq!(
        of(&second).unwrap().surface,
        glow([0.2, 0.0], GlowWeight::BothAlphas)
    );
    let gradient = material(
        "animlights",
        &["Texture1", "TextureGradient"],
        &[("Speed", 1.5)],
    );
    let r = of(&gradient).unwrap();
    assert_eq!(
        r.surface,
        Surface::EmissiveAdd {
            kind: AddKind::GradientCell,
            tint: [1.0; 3],
            scroll: 1.5
        }
    );
    assert!(r.alpha_out, "the program writes the base picture's alpha");
    assert!(
        of(&material(
            "animlights",
            &["Texture1", "TextureGradient"],
            &[]
        ))
        .is_none()
    );
}

#[test]
fn the_two_pair_signs_move_the_first_picture_a_fifth_a_second_and_light_the_second() {
    for stem in ["cf_chenghou_sign_2uv", "sign_emissive_glow2uv"] {
        let m = material(stem, &["Texture1", "Texture2"], &[]);
        let r = of(&m).unwrap();
        assert_eq!(
            r.surface,
            glow([0.0, 0.2], GlowWeight::VertexColour),
            "{stem}"
        );
        assert_eq!(
            (r.base, r.moving, r.swapped),
            ("Texture2.gxt", "Texture1.gxt", true)
        );
    }
}
