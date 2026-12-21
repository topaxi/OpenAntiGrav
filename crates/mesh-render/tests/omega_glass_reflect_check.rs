//! Chenghou Project's `glass_reflect_opacity` panes draw through
//! `mesh::rcs::psp2::glass_reflect_opacity`, and its sky carries `skyCube.gnf` for them to reflect.
//!
//! A check over the Chenghou build `omega_transparency_ground_truth` already pays for. Drop the
//! builder's `glass_reflect_opacity::plan` call (or its `role`) and it fails.

use oag_mesh::mesh::{Model, slots};
use oag_mesh_render::mesh_render::encode::{Program, WINDOW_REFLECTION_RATE};
use oag_rcs::rcsmodel::psp2;

/// The vertices of every submesh whose material file is `stem`.
fn vertices_of(decoded: &psp2::Model, stem: &str) -> usize {
    decoded
        .submeshes
        .iter()
        .filter(|s| {
            s.material
                .and_then(|m| decoded.materials.get(m))
                .is_some_and(|m| {
                    m.name
                        .to_ascii_lowercase()
                        .ends_with(&format!("/{stem}.rcsmaterial"))
                })
        })
        .map(|s| s.positions.len())
        .sum()
}

pub(crate) fn check(
    decoded: &psp2::Model,
    model: &Model,
    report: &oag_mesh::mesh::rcs::psp2::Report,
) {
    let census = &report.glass_reflect_opacity;
    assert_eq!(census.unread, 0, "{}", report.describe());
    assert_eq!(census.fresnel, 3, "two _fresnel_n and one _fresnel_nocull");
    assert!(census.bound > census.fresnel, "{}", report.describe());

    // The entry each vertex names, sorted into the pane law's three shapes.
    let mut plain = 0usize;
    let mut fresnel_n = 0usize;
    let mut nocull = 0usize;
    for vertex in &model.vertices {
        let entry = ((vertex.slots >> slots::MATERIAL_SHIFT) & slots::MATERIAL_MASK) as usize;
        let Some(row) = entry.checked_sub(1).and_then(|e| {
            model
                .materials
                .get(e)
                .map(oag_mesh_render::mesh_render::encode::row)
        }) else {
            continue;
        };
        if row.rate != WINDOW_REFLECTION_RATE {
            continue;
        }
        assert_eq!(
            [row.tint[1], row.tint[2]],
            [0.0, 1.0],
            "the reflection is weighted by one minus the picture's alpha"
        );
        if row.program[0] != Program::OmegaGlassFresnel.lane() {
            assert_eq!(row.tint[0], 1.0, "the plain pane reflects at full weight");
            plain += 1;
            continue;
        }
        let numbers = oag_mesh_render::mesh_render::encode::row(&model.materials[entry]);
        let lobe = oag_mesh_render::mesh_render::encode::row(&model.materials[entry + 1]);
        if row.tint[0] == 1.0 {
            assert!((numbers.tint[0] - 0.3).abs() < 1e-5, "ReflectivityMin");
            assert!(
                (numbers.tint[1] - 7.235_294).abs() < 1e-4,
                "ReflectivityScale"
            );
            assert!(
                (numbers.tint[2] - 2.147_058_7).abs() < 1e-5,
                "ReflectivityPower"
            );
            assert!(
                (numbers.offset - 2.0 * 0.102_941_18).abs() < 1e-5,
                "2 * Blur"
            );
            assert_eq!(lobe.tint[0], 0.0, "no lobe of its own");
            assert_ne!(vertex.tangent, 0, "the mapped normal needs its frame");
            fresnel_n += 1;
        } else {
            assert_eq!(row.tint[0], 2.0, "ReflectivityStrength");
            assert!((numbers.offset - 0.3).abs() < 1e-5, "2 * Blur");
            assert!((lobe.tint[0] - 5.588_235).abs() < 1e-4, "SpecStrength");
            assert!((lobe.tint[1] - 68.235_29).abs() < 1e-3, "SpecPower");
            assert_ne!(vertex.tangent, 0, "the mapped normal needs its frame");
            nocull += 1;
        }
    }
    let expect_plain = vertices_of(decoded, "glass_reflect_opacity")
        + vertices_of(decoded, "glass_reflect_opacity_castshipshadows");
    assert_eq!(
        plain, expect_plain,
        "every plain pane vertex names its entry"
    );
    assert_eq!(
        fresnel_n,
        vertices_of(decoded, "glass_reflect_opacity_fresnel_n")
    );
    assert_eq!(
        nocull,
        vertices_of(decoded, "glass_reflect_opacity_fresnel_nocull")
    );
    assert!(plain > 0 && fresnel_n > 0 && nocull > 0);
}
