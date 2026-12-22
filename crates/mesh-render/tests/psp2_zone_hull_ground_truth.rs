//! The Zone hull of 2048's HD-lineage circuits draws on its own programs: the paint's rim and
//! normal map, the side cells' flash and the team lettering's coverage, which the ordinary
//! HD-lineage hulls' decals share
//! (`docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`).
//!
//! **`#[ignore]`d and never run in CI**: needs the extracted 2048 package
//! (`data/extracted/vita/PCSF00007`; `just test-data`).

use crate::lowered::psp2;
use oag_mesh::mesh::slots;
use oag_mesh_render::mesh_render::encode;

const PATCH: &str = "data/extracted/vita/PCSF00007/patch-v104/PSP2/data2.psarc";
const BASE: &str = "data/extracted/vita/PCSF00007/base/PSP2/data.psarc";
const HULL: &str = "data/art/published/hdships/Zone/ship.rcsmodel";

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_zone_hull_draws_its_rim_its_side_cells_and_its_lettering() {
    let (Some(patch), Some(base)) = (oag_testdata::exact(PATCH), oag_testdata::exact(BASE)) else {
        return;
    };
    let mut archives = [patch, base]
        .map(|p| oag_assets::psarc::Archive::open(&p.display().to_string()).expect("opens"));
    let mut read = |name: &str| archives.iter_mut().find_map(|a| a.read_path(name).ok());
    let blob = read(HULL).expect("the Zone hull");
    let (model, _) = psp2::build("zone", &blob, None, &mut read).expect("builds");

    // One draw per submesh, joined to its material by its picture and its vertices' slot word.
    let of = |picture: &str| {
        let texture = model
            .textures
            .iter()
            .position(|t| {
                t.as_ref()
                    .is_some_and(|t| t.label.to_lowercase().ends_with(picture))
            })
            .unwrap_or_else(|| panic!("{picture} is bound"));
        let draw = (model.draws.iter())
            .chain(&model.transparent_draws)
            .chain(&model.alpha_tested_draws)
            .find(|d| d.texture == Some(texture))
            .expect("a draw binds it");
        let vertex = &model.vertices[model.indices[draw.range.start as usize] as usize];
        (texture, vertex)
    };
    let row = |word: u32| encode::row(&model.materials[slots::material_index(word) as usize - 1]);

    // The paint: reflection, the material's exponent 100, the rim's 0.1234, its normal map.
    let (paint, vertex) = of("zone_tp_1024.gxt");
    let entry = row(vertex.slots);
    assert_eq!(entry.tint[..2], [1.0, 100.0]);
    assert!((entry.tint[2] - 0.1234).abs() < 1e-4, "{entry:?}");
    assert_ne!(vertex.tangent, 0, "the normal map's frame");
    assert!(
        model.pad_masks[paint]
            .as_ref()
            .is_some_and(|m| m.label.to_lowercase().ends_with("zone_tp_1024_n.gxt"))
    );

    // The cells: a full shield's state (no shift), `Bloom` as the alpha, both pictures.
    let (cells, vertex) = of("cf_damage_lights.gxt");
    assert_ne!(vertex.slots & slots::MAG_WAVE, 0);
    let entry = row(vertex.slots);
    assert_eq!(
        (
            entry.tint,
            entry.offset,
            entry.scale,
            entry.rate,
            entry.program[1]
        ),
        ([0.0; 3], 0.4, 0.0, 3.0, 3.0)
    );
    for (bound, file) in [
        (&model.pad_masks[cells], "dg_flash3.gxt"),
        (&model.wave_maps[cells], "dg_flasha.gxt"),
    ] {
        assert!(
            bound
                .as_ref()
                .is_some_and(|t| t.label.to_lowercase().ends_with(file)),
            "{file}"
        );
    }

    // The lettering covers by its picture's alpha (`slots::DEFAULT`), not by its red.
    let (_, vertex) = of("team.gxt");
    assert_eq!(vertex.slots & slots::DEFAULT, slots::DEFAULT);
}

/// Every hull model that names `basicalpha` (Feisar, Icaras, Mirage and the Zone hull's wrecks), as
/// (model, picture, triangles) of the draws that material makes. Each covers by its picture's
/// alpha, in ordinary races as in Zone (`zone-hull.md`, "The lettering").
const HD_EMBLEM_DRAWS: [(&str, &str, u32); 11] = [
    ("Feisar/ship", "feisar_glass.gxt", 17),
    ("Feisar/ship_lod", "feisar_glass.gxt", 17),
    ("Feisar/ship_lod1", "feisar_glass.gxt", 17),
    ("Icaras/ship", "icarashd_grill_512.gxt", 66),
    ("Icaras/ship_lod", "icarashd_grill_512.gxt", 48),
    ("Icaras/ship_lod1", "icarashd_grill_512.gxt", 48),
    ("Mirage/ship", "mirage_hud.gxt", 80),
    (
        "Zone/Zoneship_dead/zoneship_dead_whiteshell",
        "team.gxt",
        144,
    ),
    (
        "Zone/Zoneship_dead/zoneship_dead_whiteshell",
        "zone_glass.gxt",
        162,
    ),
    ("Zone/shipwreck", "team.gxt", 68),
    ("Zone/ship", "team.gxt", 130),
];

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_hd_lineage_hull_emblems_cover_by_their_alpha() {
    let (Some(patch), Some(base)) = (oag_testdata::exact(PATCH), oag_testdata::exact(BASE)) else {
        return;
    };
    let mut archives = [patch, base]
        .map(|p| oag_assets::psarc::Archive::open(&p.display().to_string()).expect("opens"));
    let mut read = |name: &str| archives.iter_mut().find_map(|a| a.read_path(name).ok());
    for (hull, picture, triangles) in HD_EMBLEM_DRAWS {
        let path = format!("data/art/published/hdships/{hull}.rcsmodel");
        let blob = read(&path).unwrap_or_else(|| panic!("{path}"));
        let (model, _) = psp2::build(hull, &blob, None, &mut read).expect("builds");
        let draw = (model.transparent_draws.iter())
            .find(|d| {
                d.range.len() == triangles as usize * 3
                    && d.texture
                        .and_then(|t| model.textures[t].as_ref())
                        .is_some_and(|t| t.label.to_lowercase().ends_with(picture))
            })
            .unwrap_or_else(|| panic!("{hull}: {picture} of {triangles} triangles"));
        for &index in &model.indices[draw.range.start as usize..draw.range.end as usize] {
            let vertex = &model.vertices[index as usize];
            assert_eq!(
                vertex.slots & slots::DEFAULT,
                slots::DEFAULT,
                "{hull}: {picture} reads the red lane"
            );
        }
    }
}
