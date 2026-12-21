//! Wipeout 2048's hulls multiply the baked occlusion colour into their light, read off the hull
//! materials' own programs.
//!
//! **`#[ignore]`d and never run in CI.** It needs the extracted 2048 package
//! (`data/extracted/vita/PCSF00007`); run with `just test-data`.
//!
//! The raced craft (`ships/feisar2048/3/ship.rcsmodel`) carries `VertexColour1` as a grey occlusion
//! bake on its `2048_ship_tech`, `2048_ship_paint_shiny_final` and `2048_ship_plastic` submeshes,
//! and the lit pixel programs of those files multiply it into `Diffuse_Texture^2` and the
//! specular (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`). Remove
//! `hull_colour::VITA_FAMILIES` from `psp2::build` and every colour is white again, no vertex
//! carries the factor marker and the census names no material.

use oag_mesh::mesh::rcs::psp2;
use oag_mesh_render::mesh_render::encode::Program;

const PACKAGE: &str = "data/extracted/vita/PCSF00007/base/PSP2/data.psarc";

const TEAMS: [&str; 5] = [
    "ag_systems2048",
    "auricom2048",
    "feisar2048",
    "piranha2048",
    "qirex2048",
];

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_raced_2048_craft_draws_its_hull_through_the_baked_occlusion_colour() {
    let Some(package) = oag_testdata::exact(PACKAGE) else {
        return;
    };
    let mut archive =
        oag_assets::psarc::Archive::open(&package.display().to_string()).expect("opens");
    let blob = archive
        .read_path("data/art/published/ships/feisar2048/3/ship.rcsmodel")
        .expect("the raced craft");
    let (model, report) = psp2::build("feisar2048", &blob, None, &mut |_| None).expect("builds");
    let census = &report.hull_colour;
    println!("{}", report.describe());
    for family in [
        "2048_ship_paint_shiny_final",
        "2048_ship_tech",
        "2048_ship_plastic",
    ] {
        assert!(
            census
                .submeshes
                .keys()
                .any(|m| m.to_ascii_lowercase().contains(family)),
            "{family} is not in {census:?}"
        );
    }

    let marked: Vec<_> = model.vertices.iter().filter(|v| v.sun_mask < 0.0).collect();
    assert!(marked.len() > 10_000, "{} marked vertices", marked.len());
    assert!(
        marked
            .iter()
            .all(|v| v.sun_mask == oag_mesh::mesh::factor_sun_mask(1.0) && v.colour[3] == 1.0)
    );
    // A byte over 255, never an sRGB decode: the bake runs mid-grey on this hull
    // (submesh means 0.43 to 0.84).
    let mean = marked.iter().map(|v| v.colour[0]).sum::<f32>() / marked.len() as f32;
    assert!((0.3..0.8).contains(&mean), "mean {mean}");
    assert!(
        marked
            .iter()
            .all(|v| v.colour[..3].iter().all(|c| (0.0..=1.0).contains(c)))
    );
    let white = marked.iter().filter(|v| v.colour[..3] == [1.0; 3]).count();
    assert!(
        white * 10 < marked.len(),
        "{white} of {} are white",
        marked.len()
    );
}

/// Every craft of the base package that carries the colour on an admitted family draws it, and
/// the materials that carry it and are not admitted are named (their programs were not read).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn every_2048_craft_with_the_colour_on_a_read_family_draws_it() {
    let Some(package) = oag_testdata::exact(PACKAGE) else {
        return;
    };
    let mut archive =
        oag_assets::psarc::Archive::open(&package.display().to_string()).expect("opens");
    let mut seen = 0;
    let mut unread = std::collections::BTreeSet::new();
    for team in TEAMS {
        for n in 1..=4 {
            let path = format!("data/art/published/ships/{team}/{n}/ship.rcsmodel");
            let Ok(blob) = archive.read_path(&path) else {
                continue;
            };
            seen += 1;
            let file = oag_rcs::rcsmodel::psp2::parse(&blob).expect("parses");
            let carrying: std::collections::BTreeSet<String> = file
                .submeshes
                .iter()
                .filter(|s| !s.vita_vertex_colour1.is_empty())
                .filter_map(|s| s.material.and_then(|m| file.materials.get(m)))
                .map(oag_rcs::rcsmodel::psp2::lighting_only::family)
                .collect();
            let (model, _) = psp2::build("hull", &blob, None, &mut |_| None).expect("builds");
            let admitted = carrying
                .iter()
                .any(|f| psp2::HULL_COLOUR_VITA_FAMILIES.contains(&f.as_str()));
            let marked = model.vertices.iter().any(|v| v.sun_mask < 0.0);
            assert_eq!(admitted, marked, "{path}: {carrying:?}");
            unread.extend(
                carrying
                    .into_iter()
                    .filter(|f| !psp2::HULL_COLOUR_VITA_FAMILIES.contains(&f.as_str())),
            );
        }
    }
    assert!(seen > 0);
    println!("carry the colour and are not admitted: {unread:?}");
}

/// Tech and plastic take their lobe's exponent from the material's own `SpecScale` (parameter
/// `0x4232e459`), the paint takes the circuit's: the raced craft's matte rows carry 5 and 10, the
/// paint row none (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "Tech and plastic take
/// their own exponent").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_raced_2048_craft_gives_tech_and_plastic_their_own_specular_exponent() {
    let Some(package) = oag_testdata::exact(PACKAGE) else {
        return;
    };
    let mut archive =
        oag_assets::psarc::Archive::open(&package.display().to_string()).expect("opens");
    let blob = archive
        .read_path("data/art/published/ships/feisar2048/3/ship.rcsmodel")
        .expect("the raced craft");
    let (model, _) = psp2::build("feisar2048", &blob, None, &mut |_| None).expect("builds");
    let rows: Vec<[f32; 3]> = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .iter()
        .filter(|e| (e.program[0] - Program::VitaShipPaint.lane()).abs() < 0.1)
        .map(|e| e.tint)
        .collect();
    assert!(rows.contains(&[1.0, 0.0, 0.0]), "paint row: {rows:?}");
    assert!(rows.contains(&[0.0, 5.0, 0.0]), "tech row: {rows:?}");
    assert!(rows.contains(&[0.0, 10.0, 0.0]), "plastic row: {rows:?}");
    assert_eq!(rows.len(), 3, "{rows:?}");
}

/// `2048_ship_lights` is an unlit emissive whose vertex program adds `time * Speed_multiplier` to
/// the picture's `v`: the raced craft's lights vertices ride a scroll track and take neither
/// ambient nor sun (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The ship lights
/// scroll").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_raced_2048_craft_scrolls_its_unlit_ship_lights() {
    let Some(package) = oag_testdata::exact(PACKAGE) else {
        return;
    };
    let mut archive =
        oag_assets::psarc::Archive::open(&package.display().to_string()).expect("opens");
    let blob = archive
        .read_path("data/art/published/ships/feisar2048/3/ship.rcsmodel")
        .expect("the raced craft");
    let (model, _) = psp2::build("feisar2048", &blob, None, &mut |_| None).expect("builds");
    let unlit = oag_mesh::mesh::slots::NO_SUN | oag_mesh::mesh::slots::NO_AMBIENT;
    let lights = model
        .vertices
        .iter()
        .filter(|v| v.anim != 0 && v.slots & unlit == unlit)
        .count();
    assert!(lights > 100, "{lights} scrolling unlit vertices");
}

/// The hull the race draws for a 2048 team's HD-lineage craft carries the HD ship materials, whose
/// programs take the occlusion colour, read the gloss off the picture's alpha, and on the painted
/// parts the material's own exponent, the normal map and the reflection
/// (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The HD-lineage hull").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_hd_lineage_hull_draws_its_own_programs() {
    use oag_mesh::mesh::slots;
    let Some(package) = oag_testdata::exact(PACKAGE) else {
        return;
    };
    let mut archive =
        oag_assets::psarc::Archive::open(&package.display().to_string()).expect("opens");
    let blob = archive
        .read_path("data/art/published/hdships/Feisar/ship.rcsmodel")
        .expect("the HD-lineage craft");
    let (model, report) =
        psp2::build("feisar", &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
    for family in ["diffuse_with_specular_from_alpha_n_vcol", "diffuse_vcol"] {
        assert!(
            report
                .hull_colour
                .submeshes
                .keys()
                .any(|m| m.to_ascii_lowercase().contains(family)),
            "{family} is not in {:?}",
            report.hull_colour
        );
    }
    let row = |tint: [f32; 3]| {
        let at = oag_mesh_render::mesh_render::encode::rows(&model.materials)
            .iter()
            .position(|e| {
                (e.program[0] - Program::VitaShipPaint.lane()).abs() < 0.1 && e.tint == tint
            })
            .unwrap_or_else(|| {
                panic!(
                    "no hull row {tint:?} in {:?}",
                    oag_mesh_render::mesh_render::encode::rows(&model.materials)
                )
            });
        let packed = u32::try_from(at + 1).unwrap();
        model
            .vertices
            .iter()
            .filter(|v| slots::material_index(v.slots) == packed)
            .collect::<Vec<_>>()
    };
    let paint = row([1.0, 235.0, 0.0]);
    let dull = row([0.0, 0.0, 0.0]);
    assert!(
        paint.len() > 4_000 && dull.len() > 20_000,
        "{} paint, {} dull",
        paint.len(),
        dull.len()
    );
    assert!(
        paint.iter().chain(&dull).all(|v| v.sun_mask < 0.0),
        "the occlusion colour is a factor"
    );
    assert!(
        paint
            .iter()
            .all(|v| v.slots & slots::alpha_channel(3) == slots::alpha_channel(3)),
        "the gloss is the picture's alpha lane, not its red"
    );
    assert!(
        paint.iter().all(|v| v.tangent != 0) && dull.iter().all(|v| v.tangent == 0),
        "the paint alone has a normal map"
    );
}

/// `2048_ship_paint_matt` and `detonator_diffuse_vcol` race on `diffuse_vcol`'s own programs, so a
/// chunk of either file takes the dull row and the occlusion colour
/// (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The HD-lineage hull").
#[test]
#[ignore = "needs extracted 2048 packages"]
fn the_matt_paint_and_the_detonator_hull_are_the_dull_program() {
    use oag_mesh::mesh::slots;
    let Some(package) = oag_testdata::exact(PACKAGE) else {
        return;
    };
    let mut archive =
        oag_assets::psarc::Archive::open(&package.display().to_string()).expect("opens");
    for (craft, file) in [
        ("Feisar/ship_lod", "2048_ship_paint_matt"),
        ("Feisar_n1/ship", "detonator_diffuse_vcol"),
    ] {
        let path = format!("data/art/published/hdships/{craft}.rcsmodel");
        let blob = archive.read_path(&path).expect("the craft");
        let (model, report) =
            psp2::build(craft, &blob, None, &mut |p| archive.read_path(p).ok()).expect("builds");
        assert!(
            report
                .hull_colour
                .submeshes
                .keys()
                .any(|m| m.to_ascii_lowercase().contains(file)),
            "{craft}: {file} is not in {:?}",
            report.hull_colour
        );
        let dull = oag_mesh_render::mesh_render::encode::rows(&model.materials)
            .iter()
            .position(|e| {
                (e.program[0] - Program::VitaShipPaint.lane()).abs() < 0.1 && e.tint == [0.0; 3]
            })
            .unwrap_or_else(|| {
                panic!(
                    "{craft}: no dull row in {:?}",
                    oag_mesh_render::mesh_render::encode::rows(&model.materials)
                )
            });
        let packed = u32::try_from(dull + 1).unwrap();
        let count = model
            .vertices
            .iter()
            .filter(|v| slots::material_index(v.slots) == packed && v.sun_mask < 0.0)
            .count();
        assert!(count > 1_000, "{craft}: {count} dull vertices");
    }
}
