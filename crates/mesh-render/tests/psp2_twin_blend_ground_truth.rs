//! HD's `nr_twinblend`, inherited by 2048's and Omega's circuits that re-ship it.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content; run with `just test-data`.
//!
//! Both titles ship HD's material (same four sampler hashes, same `barsUV_blendUV` vertex
//! attribute) and their programs are GXP and GCN, so the draw is HD's law, inherited
//! (`oag_mesh::mesh::rcs::psp2`, `twin_blend`). This walks every model of the three 2048
//! packages and Omega's base and patch archives that names the material and holds, per
//! circuit model, that every such material reaches the mode with its four pictures and its
//! three coordinate pairs. Remove the builder's `twin_blend::plan` call and every count here
//! reads zero.
//!
//! The same pass holds `slots::LIT_ALPHA` (`oag_mesh::mesh::rcs::psp2`, `lit_alpha`): Anulpha
//! Pass's walls, floor plates and chevrons light their albedo's alpha on both titles, read on
//! each title's own programs (`docs/rendering/hd-track-tone.md`, "2048 and Omega"), and no other
//! circuit here carries the flag; their chevrons bind the emissive mask and the wave
//! (`chevron`).

use oag_mesh_render::mesh_render::encode::Program;
use std::path::Path;

use crate::lowered::psp2;
use oag_mesh::mesh::material::Reflection;
use oag_mesh::mesh::{Model, slots};

const VITA: [&str; 3] = [
    "vita/PCSF00007/base/PSP2/data.psarc",
    "vita/PCSF00007/dlc1/PSP2/dlc1.psarc",
    "vita/PCSF00007/dlc2/PSP2/dlc2.psarc",
];
const OMEGA: [&str; 9] = [
    "ps4/omega-eu/uroot/data00.psarc",
    "ps4/omega-eu/uroot/data01.psarc",
    "ps4/omega-eu/uroot/data02.psarc",
    "ps4/omega-eu/uroot/data03.psarc",
    "ps4/omega-eu/uroot/data04.psarc",
    "ps4/omega-eu-patch/uroot/data05.psarc",
    "ps4/omega-eu-patch/uroot/data07.psarc",
    "ps4/omega-eu-patch/uroot/data08.psarc",
    "ps4/omega-eu-patch/uroot/data09.psarc",
];

/// `(model path, nr_twinblend materials)` per package, the census of the sweep in
/// `docs/formats/rcsmaterial.md`.
const VITA_CENSUS: &[(&str, &str, usize)] = &[
    (VITA[0], "DLC1/environments/Anulpha_Pass/track.rcsmodel", 1),
    (
        VITA[0],
        "DLC1/environments/Anulpha_Pass/track_reversed.rcsmodel",
        1,
    ),
    (
        VITA[0],
        "DLC1/environments/Chenghou_Project/track.rcsmodel",
        2,
    ),
    (
        VITA[0],
        "DLC1/environments/Chenghou_Project/track_reversed.rcsmodel",
        2,
    ),
    (VITA[1], "DLC1/environments/Anulpha_Pass/track.rcsmodel", 1),
    (
        VITA[1],
        "DLC1/environments/Anulpha_Pass/track_reversed.rcsmodel",
        1,
    ),
    (
        VITA[1],
        "DLC1/environments/Chenghou_Project/track.rcsmodel",
        2,
    ),
    (
        VITA[1],
        "DLC1/environments/Chenghou_Project/track_reversed.rcsmodel",
        2,
    ),
    (VITA[1], "DLC1/environments/Metropia/track.rcsmodel", 1),
    (
        VITA[1],
        "DLC1/environments/Metropia/track_reversed.rcsmodel",
        1,
    ),
    (VITA[1], "DLC1/environments/Sebenco_Climb/track.rcsmodel", 2),
    (
        VITA[1],
        "DLC1/environments/Sebenco_Climb/track_reversed.rcsmodel",
        2,
    ),
    (VITA[2], "DLC1/environments/tech_de_ra/track.rcsmodel", 1),
    (
        VITA[2],
        "DLC1/environments/tech_de_ra/track_reversed.rcsmodel",
        1,
    ),
];
const OMEGA_CENSUS: &[(&str, usize)] = &[
    ("Data/environments/15_anulpha_pass/track.final.rcsmodel", 1),
    (
        "Data/environments/15_anulpha_pass/track_reversed.final.rcsmodel",
        1,
    ),
    (
        "Data/environments/04_chenghou_project/track.final.rcsmodel",
        2,
    ),
    (
        "Data/environments/04_chenghou_project/track_reversed.final.rcsmodel",
        2,
    ),
    ("Data/environments/02_metropia/track.final.rcsmodel", 1),
    (
        "Data/environments/02_metropia/track_reversed.final.rcsmodel",
        1,
    ),
    ("Data/environments/tech_de_ra/track.final.rcsmodel", 1),
    (
        "Data/environments/tech_de_ra/track_reversed.final.rcsmodel",
        1,
    ),
    ("Data/environments/10_sebenco_climb/track.final.rcsmodel", 2),
    (
        "Data/environments/10_sebenco_climb/track_reversed.final.rcsmodel",
        2,
    ),
];

fn root() -> Option<std::path::PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    if root.join("vita").exists() && root.join("ps4").exists() {
        return Some(root);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is incomplete",
        root.display()
    );
    println!("skipping: 2048 or Omega not extracted");
    None
}

/// What one model's twin-blend draws look like: the distinct bound slots with their pictures.
struct Found {
    slots: usize,
    labels: Vec<[String; 4]>,
    pairs_differ: bool,
    unlit: bool,
}

fn found(model: &Model) -> Found {
    let label = |slots: &oag_mesh::mesh::TextureSlots, i: usize| {
        slots
            .get(i)
            .and_then(Option::as_ref)
            .map_or_else(String::new, |t| t.label.to_ascii_lowercase())
    };
    let mut out = Found {
        slots: 0,
        labels: Vec::new(),
        pairs_differ: false,
        unlit: true,
    };
    let mut seen = Vec::new();
    for draw in model
        .draws
        .iter()
        .chain(&model.transparent_draws)
        .chain(&model.alpha_tested_draws)
    {
        let Some(texture) = draw.texture else {
            continue;
        };
        let range = draw.range.start as usize..draw.range.end as usize;
        let vertices: Vec<_> = model.indices[range]
            .iter()
            .map(|&i| model.vertices[i as usize])
            .collect();
        let twin = vertices.iter().any(|v| {
            let index = slots::material_index(v.slots) as usize;
            index != 0
                && oag_mesh_render::mesh_render::encode::row(&model.materials[index - 1]).program[0]
                    == Program::TwinBlend.lane()
        });
        if !twin || seen.contains(&texture) {
            continue;
        }
        seen.push(texture);
        out.slots += 1;
        out.unlit &= vertices.iter().all(|v| {
            v.slots & (slots::NO_AMBIENT | slots::NO_SUN) == (slots::NO_AMBIENT | slots::NO_SUN)
                && v.slots & (slots::ADD_SECOND | slots::SECOND_IS_LIGHTMAP) == 0
        });
        out.pairs_differ |= vertices.iter().any(|v| v.lightmap_texcoord != v.texcoord)
            && vertices.iter().any(|v| v.texcoord2 != v.lightmap_texcoord);
        let rate = oag_mesh_render::mesh_render::encode::rows(&model.materials)
            [slots::material_index(vertices[0].slots) as usize - 1]
            .tint[0];
        assert_eq!(rate, psp2::TWIN_BLEND_RATE);
        out.labels.push([
            label(&model.textures, texture),
            label(&model.lightmaps, texture),
            label(&model.pad_masks, texture),
            label(&model.wave_maps, texture),
        ]);
    }
    out
}

fn check(name: &str, expected: usize, model: &Model, report: &psp2::Report) {
    let f = found(model);
    assert_eq!(
        report.twin_blend_materials,
        expected,
        "{name}: {}",
        report.describe()
    );
    assert_eq!(report.twin_blend_unread, 0, "{name}: {}", report.describe());
    assert!(
        f.slots >= expected,
        "{name}: only {} twin-blend slot(s) drawn",
        f.slots
    );
    assert!(
        f.unlit,
        "{name}: a twin-blend vertex is lit or keeps the additive second"
    );
    // A circuit may author the three pairs identical on some of its slots (HD's Chenghou does);
    // Tech de Ra authors them apart on both titles, and a dropped pair read would show there.
    assert!(
        f.pairs_differ || !name.contains("tech_de_ra"),
        "{name}: the wipe's and the bars' pairs equal the picture's"
    );
    for [first, second, wipe, bars] in &f.labels {
        assert!(
            !first.is_empty() && !second.is_empty(),
            "{name}: pictures {first} {second}"
        );
        assert!(wipe.contains("animscaledballs"), "{name}: wipe is {wipe}");
        assert!(bars.contains("glowbars_noisy"), "{name}: bars are {bars}");
    }
}

/// The vertices some alpha-tested draw of `model` indexes.
fn alpha_tested_vertices(model: &Model) -> std::collections::BTreeSet<u32> {
    vertices_of(model, &model.alpha_tested_draws)
}

fn vertices_of(
    model: &Model,
    draws: &[oag_mesh::mesh::DrawCall],
) -> std::collections::BTreeSet<u32> {
    draws
        .iter()
        .flat_map(|draw| model.indices[draw.range.start as usize..draw.range.end as usize].iter())
        .copied()
        .collect()
}

/// Which texture channel is the alpha (`slots::alpha_channel`, `mesh::rcs::psp2`): Omega reads the
/// diffuse map's alpha lane on every vertex its builder leaves to the generic path, Vita only on
/// the alpha-lit ones (their programs are read to take `T.www`), on the alpha tests whose own
/// programs `kill` on that alpha (`gxp::alpha_kill`), on the blends whose programs output it
/// (`gxp::output_alpha`), on the ship materials, whose programs take it as the gloss (Sol 2's
/// taxis and one moving part of Chenghou carry one), and on the reflective windows, whose programs
/// weigh the sky by it (`docs/formats/2048-material-params.md`, "The reflective windows").
fn check_alpha_lane(name: &str, model: &Model, omega: bool) {
    let lane = slots::alpha_channel(3);
    let on = |v: &oag_mesh::mesh::GpuVertex| v.slots & lane == lane;
    let total = model.vertices.len();
    let carried = model.vertices.iter().filter(|v| on(v)).count();
    if omega {
        assert!(
            carried * 100 >= total * 95,
            "{name}: {carried} of {total} vertices read the alpha lane"
        );
    } else {
        let tested = alpha_tested_vertices(model);
        let blended = vertices_of(model, &model.transparent_draws);
        let ship = |v: &oag_mesh::mesh::GpuVertex| {
            let entry = slots::material_index(v.slots) as usize;
            entry != 0
                && (oag_mesh_render::mesh_render::encode::row(&model.materials[entry - 1]).program
                    [0]
                    - Program::VitaShipPaint.lane())
                .abs()
                    < 0.1
        };
        let window = |v: &oag_mesh::mesh::GpuVertex| {
            (slots::material_index(v.slots) as usize)
                .checked_sub(1)
                .is_some_and(|row| {
                    matches!(
                        model.materials[row].reflection,
                        Reflection::Window { .. } | Reflection::FresnelWindow { .. }
                    )
                })
        };
        let lit = model
            .vertices
            .iter()
            .filter(|v| v.slots & slots::LIT_ALPHA != 0)
            .count();
        assert!(
            model.vertices.iter().enumerate().all(|(i, v)| {
                !on(v)
                    || v.slots & slots::LIT_ALPHA != 0
                    || tested.contains(&(i as u32))
                    || blended.contains(&(i as u32))
                    || ship(v)
                    || window(v)
            }),
            "{name}: {carried} vertices read the alpha lane, {lit} are alpha-lit, and one is neither lit, tested, blended, a ship material nor a window"
        );
        assert!(
            model
                .vertices
                .iter()
                .filter(|v| v.slots & slots::LIT_ALPHA != 0)
                .all(on),
            "{name}: an alpha-lit vertex does not read the alpha lane"
        );
    }
}

/// Anulpha Pass's models flag their alpha-lit submeshes, every other circuit flags none.
fn check_lit_alpha(name: &str, model: &Model, report: &psp2::Report) {
    let flagged = model
        .vertices
        .iter()
        .filter(|v| v.slots & slots::LIT_ALPHA != 0)
        .count();
    if name.to_ascii_lowercase().contains("anulpha_pass") {
        assert!(
            report.lit_alpha_submeshes >= 10 && flagged > 0,
            "{name}: {} alpha-lit submesh(es), {flagged} vertices",
            report.lit_alpha_submeshes
        );
        // The centre lane's glow entry, and its `Uvset1` coordinate: Omega's lane vertices
        // vary across the picture rather than sampling one texel.
        let lane: Vec<[f32; 2]> = model
            .vertices
            .iter()
            .filter(|v| {
                let index = slots::material_index(v.slots) as usize;
                index != 0
                    && oag_mesh_render::mesh_render::encode::row(&model.materials[index - 1])
                        .program
                        == centre_chevron_program()
            })
            .map(|v| v.texcoord)
            .collect();
        assert!(!lane.is_empty(), "{name}: no centre-lane vertex");
        assert!(
            lane.iter().any(|t| *t != lane[0]),
            "{name}: the centre lane's coordinate is constant"
        );
        // The chevrons bind their emissive mask and wave (`psp2`'s `chevron`).
        assert!(
            report.chevron_materials >= 2 && report.chevron_unread == 0,
            "{name}: {} chevron material(s), {} unread",
            report.chevron_materials,
            report.chevron_unread
        );
    } else {
        assert_eq!(
            (
                report.lit_alpha_submeshes,
                flagged,
                report.chevron_materials
            ),
            (0, 0, 0),
            "{name}: alpha-lit off Anulpha Pass"
        );
    }
}

fn open(root: &Path, names: &[&str]) -> Vec<oag_assets::psarc::Archive> {
    names
        .iter()
        .filter_map(|a| oag_assets::psarc::Archive::open_file(&root.join(a)).ok())
        .collect()
}

/// Builds `path` out of `archives[index]`, every texture resolved through all of them.
fn build(
    archives: &mut [oag_assets::psarc::Archive],
    index: usize,
    path: &str,
) -> (Model, psp2::Report) {
    let blob = archives[index].read_path(path).expect("the model");
    psp2::build(path, &blob, None, &mut |p| {
        archives.iter_mut().find_map(|a| a.read_path(p).ok())
    })
    .expect("builds")
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and data/extracted/ps4/omega-eu"]
fn every_2048_and_omega_circuit_that_ships_nr_twinblend_draws_it_by_hds_law() {
    let Some(root) = root() else { return };
    let mut vita = open(&root, &VITA);
    let mut omega = open(&root, &OMEGA);
    assert_eq!((vita.len(), omega.len()), (VITA.len(), OMEGA.len()));
    for (package, path, expected) in VITA_CENSUS {
        let index = VITA.iter().position(|v| v == package).expect("listed");
        let full = format!("data/art/published/{path}");
        let (model, report) = build(&mut vita, index, &full);
        check(&format!("{package} {path}"), *expected, &model, &report);
        check_lit_alpha(path, &model, &report);
        check_alpha_lane(path, &model, false);
    }
    for (path, expected) in OMEGA_CENSUS {
        let index = (0..omega.len())
            .find(|&i| omega[i].contains(path))
            .unwrap_or_else(|| panic!("{path} is in no archive"));
        let (model, report) = build(&mut omega, index, path);
        check(path, *expected, &model, &report);
        check_lit_alpha(path, &model, &report);
        check_alpha_lane(path, &model, true);
    }
}

/// A canopy's cut-out is its picture's alpha, not its red lane (`gxp::alpha_kill`): every vertex of
/// a Queens Mall draw whose picture is a tree reads the alpha lane. Dropping
/// `vita_alpha_lane_slots` from the build leaves them on the red lane, which discards every texel
/// of a green canopy.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn queens_malls_tree_canopies_read_the_alpha_lane() {
    let Some(root) = root() else { return };
    let mut vita = open(&root, &VITA);
    let (model, _) = build(
        &mut vita,
        0,
        "data/art/published/environments/mall/track.rcsmodel",
    );
    let lane = slots::alpha_channel(3);
    let mut canopies = 0;
    for draw in &model.alpha_tested_draws {
        let label = draw
            .texture
            .and_then(|t| model.textures.get(t))
            .and_then(Option::as_ref)
            .map_or("", |t| t.label.as_str());
        if !label.contains("ol_tree") && !label.contains("ol_conifer") {
            continue;
        }
        canopies += 1;
        for &i in &model.indices[draw.range.start as usize..draw.range.end as usize] {
            let slots = model.vertices[i as usize].slots;
            assert_eq!(
                slots & lane,
                lane,
                "{label}: a canopy vertex reads the red lane"
            );
        }
    }
    assert!(canopies >= 5, "{canopies} canopy draw(s)");
    // The lane follows the programs, not the state word: the crowd's avatars are the shared
    // `fc06_lambert_alpha`, whose programs `kill` on the picture's alpha, and Mall's own
    // `2fences_h` hangs on the circuit's local copy of the same name, which holds no `kill`.
    let lane_of = |label: &str| -> Vec<u32> {
        model
            .alpha_tested_draws
            .iter()
            .filter(|draw| {
                draw.texture
                    .and_then(|t| model.textures.get(t))
                    .and_then(Option::as_ref)
                    .is_some_and(|t| t.label.contains(label))
            })
            .flat_map(|draw| {
                model.indices[draw.range.start as usize..draw.range.end as usize]
                    .iter()
                    .map(|&i| model.vertices[i as usize].slots & lane)
            })
            .collect()
    };
    let (crowd, fence) = (lane_of("crowd_avatars_22x4"), lane_of("2fences_h"));
    let (crowd_on, fence_on) = (
        crowd.iter().filter(|&&l| l == lane).count(),
        fence.iter().filter(|&&l| l == lane).count(),
    );
    assert!(
        !crowd.is_empty() && crowd_on == crowd.len(),
        "{crowd_on} of {} crowd vertices read the alpha lane",
        crowd.len()
    );
    assert!(
        !fence.is_empty() && fence_on == 0,
        "{fence_on} of {} fence vertices read the alpha lane",
        fence.len()
    );
}

/// A canopy's picture is added again outside the light, scaled by the material's scalar
/// `Constant1` (`fc06_lambert_scalar_emissive_alpha`, every permutation ends `D^2 * Constant1 +
/// light * D^2`): a glow entry of `Program::PictureAdd` whose tint is that scalar on every channel.
/// Queens Mall's `ol_treef` canopies author 1.0. Dropping the family from `emissive_add::kind_of`
/// leaves them lit lamberts without the add.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn queens_malls_canopies_add_their_own_square_by_constant1() {
    let Some(root) = root() else { return };
    let mut vita = open(&root, &VITA);
    let (model, _) = build(
        &mut vita,
        0,
        "data/art/published/environments/mall/track.rcsmodel",
    );
    let mut tints = std::collections::BTreeSet::new();
    for draw in &model.alpha_tested_draws {
        let label = draw
            .texture
            .and_then(|t| model.textures.get(t))
            .and_then(Option::as_ref)
            .map_or("", |t| t.label.as_str());
        if !label.contains("ol_treef") {
            continue;
        }
        let first = model.indices[draw.range.start as usize] as usize;
        let slot = slots::material_index(model.vertices[first].slots) as usize;
        assert_ne!(slot, 0, "{label}: no glow entry");
        let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[slot - 1]);
        assert_eq!(entry.program[0], Program::PictureAdd.lane(), "{label}");
        assert!(
            entry.tint[0] == entry.tint[1] && entry.tint[1] == entry.tint[2],
            "{entry:?}"
        );
        tints.insert(entry.tint[0].to_bits());
    }
    assert_eq!(
        tints,
        [1.0f32.to_bits()].into(),
        "the ol_treef canopies author Constant1 = 1"
    );
}

/// The alpha lane of the vertices of each blended draw whose picture's label holds `label`, one
/// `bool` a vertex.
fn blended_on_lane(model: &Model, label: &str) -> Vec<bool> {
    let lane = slots::alpha_channel(3);
    model
        .transparent_draws
        .iter()
        .filter(|draw| {
            draw.texture
                .and_then(|t| model.textures.get(t))
                .and_then(Option::as_ref)
                .is_some_and(|t| t.label.contains(label))
        })
        .flat_map(|draw| {
            model.indices[draw.range.start as usize..draw.range.end as usize]
                .iter()
                .map(|&i| model.vertices[i as usize].slots & lane == lane)
        })
        .collect()
}

/// Rockway Stadium's graffiti is a blend whose programs output the picture's alpha
/// (`gxp::output_alpha`): on the red lane its pink ground is solid and its black paint is gone.
/// Dropping the blended arm of `vita_alpha_lane_slots` turns every one of these back.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn rockways_graffiti_covers_by_its_own_alpha() {
    let Some(root) = root() else { return };
    let mut vita = open(&root, &VITA);
    let (model, _) = build(
        &mut vita,
        0,
        "data/art/published/environments/arena/track.rcsmodel",
    );
    for n in 1..=4 {
        let on = blended_on_lane(&model, &format!("graffiti0{n}_d"));
        assert!(
            !on.is_empty() && on.iter().all(|&o| o),
            "graffiti0{n}_d: {} of {} vertices read the alpha lane",
            on.iter().filter(|&&o| o).count(),
            on.len()
        );
    }
}

/// Park's team flags are blended quads whose programs `smp` the flipbook sheet and output that
/// texel's alpha (`gxp::output_alpha`, the dependent form): on the red lane each flag is a flat
/// translucent panel. Dropping the flipbook arm of `vita_alpha_lane_slots` turns this red. Omega's
/// builder gives its own flag quads (alpha-tested, on one shared `flags.gnf`) the lane itself.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and data/extracted/ps4/omega-eu"]
fn parks_flags_cover_by_their_own_alpha() {
    let Some(root) = root() else { return };
    let mut vita = open(&root, &VITA);
    for path in [
        "data/art/published/environments/park/track.rcsmodel",
        "data/art/published/environments/park/trackZone.rcsmodel",
    ] {
        let (model, _) = build(&mut vita, 0, path);
        for team in ["feisar", "auricom", "qirex", "pirhana"] {
            let on = blended_on_lane(&model, &format!("flag{team}"));
            assert!(
                !on.is_empty() && on.iter().all(|&o| o),
                "{path} flag{team}: {} of {} vertices read the alpha lane",
                on.iter().filter(|&&o| o).count(),
                on.len()
            );
        }
    }
    let mut omega = open(&root, &OMEGA);
    let path = "Data/environments2048/park/track.final.rcsmodel";
    let index = (0..omega.len())
        .find(|&i| omega[i].contains(path))
        .expect("an archive holds Omega's Park");
    let (model, _) = build(&mut omega, index, path);
    let lane = slots::alpha_channel(3);
    let on: Vec<bool> = model
        .alpha_tested_draws
        .iter()
        .filter(|draw| {
            draw.texture
                .and_then(|t| model.textures.get(t))
                .and_then(Option::as_ref)
                .is_some_and(|t| t.label.ends_with("flags/flags.gnf"))
        })
        .flat_map(|draw| &model.indices[draw.range.start as usize..draw.range.end as usize])
        .map(|&i| model.vertices[i as usize].slots & lane == lane)
        .collect();
    assert!(
        !on.is_empty() && on.iter().all(|&o| o),
        "Omega flags: {} of {} vertices read the alpha lane",
        on.iter().filter(|&&o| o).count(),
        on.len()
    );
}

/// A picture authored solid on our chosen alpha-over keeps the red lane: the equation the
/// original blends it with is unread. Modesto Heights' `mr_battleship` hangs on a
/// `fc06_lambert_alpha` whose programs output its alpha, 255 on every texel.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_solid_picture_on_the_chosen_equation_keeps_the_red_lane() {
    let Some(root) = root() else { return };
    let mut vita = open(&root, &VITA);
    let index = (0..vita.len())
        .find(|&i| vita[i].contains(MODESTO))
        .expect("a package holds Modesto Heights");
    let (model, _) = build(&mut vita, index, MODESTO);
    let on = blended_on_lane(&model, "mr_battleship");
    assert!(
        !on.is_empty() && on.iter().all(|&o| !o),
        "{} of {} vertices read the alpha lane",
        on.iter().filter(|&&o| o).count(),
        on.len()
    );
}

const MODESTO: &str = "data/art/published/DLC1/environments/modesto_heights/track.rcsmodel";

/// The program lanes of a chevron entry on the centre lane's combine.
fn centre_chevron_program() -> [f32; 2] {
    use oag_mesh::mesh::material::{ChevronCombine, Material, Surface};
    use oag_mesh_render::mesh_render::encode;
    encode::row(&Material::of(Surface::Chevron {
        colour: [0.0; 3],
        row: 0.0,
        scale: 0.0,
        combine: ChevronCombine::Centre,
    }))
    .program
}
