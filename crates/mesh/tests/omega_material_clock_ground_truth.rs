//! Omega's materials whose pixel program moves a picture with the engine `time`, built from the
//! circuits that ship them (`docs/formats/2048-material-params.md`, the "Omega:" paragraphs).
//!
//! **The disc-backed tests are `#[ignore]`d and never run in CI.** They need game content; run
//! with `just test-data`. Drop a family's arm from `psp2::fragment_clock::reads` and its tests go
//! red.
//!
//! One test a circuit, each over both directions where both ship the family.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use oag_assets::psarc::Archive;
use oag_mesh::mesh::material::{Surface, WaveCombine};
use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::{DrawCall, Model, ModelTexture, slots};
use oag_rcs::rcsmaterial::name_hash;
use oag_rcs::rcsmodel::psp2::material::Material;

const ARCHIVES: [&str; 9] = [
    "ps4/omega-eu-patch/uroot/data09.psarc",
    "ps4/omega-eu-patch/uroot/data08.psarc",
    "ps4/omega-eu-patch/uroot/data07.psarc",
    "ps4/omega-eu-patch/uroot/data05.psarc",
    "ps4/omega-eu/uroot/data00.psarc",
    "ps4/omega-eu/uroot/data01.psarc",
    "ps4/omega-eu/uroot/data02.psarc",
    "ps4/omega-eu/uroot/data03.psarc",
    "ps4/omega-eu/uroot/data04.psarc",
];

/// The sampler the material's normal map sits under.
const NORMAL_SAMPLER: u32 = 0xd9d6_922d;

fn open() -> Option<Vec<Archive>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let archives: Vec<Archive> = ARCHIVES
        .iter()
        .filter_map(|a| Archive::open_file(&root.join(a)).ok())
        .collect();
    if archives.len() == ARCHIVES.len() {
        return Some(archives);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but Omega is not extracted"
    );
    println!("skipping: Omega not extracted");
    None
}

struct Built {
    model: Model,
    decoded: oag_rcs::rcsmodel::psp2::Model,
}

fn build(circuit: &str, direction: &str) -> Option<Built> {
    build_entry(&format!(
        "data/environments/{circuit}/{direction}.final.rcsmodel"
    ))
}

fn build_entry(entry: &str) -> Option<Built> {
    let mut archives = open()?;
    let mut read = |p: &str| archives.iter_mut().find_map(|a| a.read_path(p).ok());
    let blob = read(entry).expect("the circuit ships");
    let decoded = oag_rcs::rcsmodel::psp2::parse(&blob).expect("parses");
    let (model, _) = psp2::build(entry, &blob, None, &mut read).expect("builds");
    Some(Built { model, decoded })
}

fn stem(material: &Material) -> String {
    material
        .name
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .trim_end_matches(".rcsmaterial")
        .to_ascii_lowercase()
}

fn draws(model: &Model) -> impl Iterator<Item = &DrawCall> {
    model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
}

/// The draw's surface, off the look its vertices are drawn with.
fn surface<'m>(model: &'m Model, draw: &DrawCall) -> Option<&'m Surface> {
    let at = draw.look.index.checked_sub(1)?;
    model.looks.get(usize::from(at)).map(|m| &m.surface)
}

fn label(maps: &[Option<Arc<ModelTexture>>], at: usize) -> Option<&str> {
    maps.get(at)?.as_ref().map(|t| t.label.as_str())
}

/// Every submesh vertex of the `stem` materials, by stem.
fn wanted(built: &Built, stem_name: &str) -> usize {
    built
        .decoded
        .submeshes
        .iter()
        .filter(|s| {
            s.material
                .and_then(|m| built.decoded.materials.get(m))
                .is_some_and(|m| stem(m) == stem_name)
        })
        .map(|s| s.positions.len())
        .sum()
}

/// Every `mageffect08` and `mageffect_modded` submesh draws Omega's dodge with its own mask, wave,
/// tint and scale fifth and sixth, the normal map (where the material authors one) still third. `floors` names, per stem, the
/// divisor floor its compile holds.
fn check_magstrips(built: &Built, floors: &[(&str, f32)]) {
    let materials: Vec<&Material> = built
        .decoded
        .materials
        .iter()
        .filter(|m| floors.iter().any(|(s, _)| stem(m) == *s))
        .collect();
    assert!(!materials.is_empty());
    let mut carried: BTreeMap<&str, usize> = BTreeMap::new();
    for draw in draws(&built.model) {
        let Some(&Surface::MagWave {
            colour,
            floor,
            scale,
            combine,
            ..
        }) = surface(&built.model, draw)
        else {
            continue;
        };
        assert_eq!(combine, WaveCombine::Gcn);
        let at = draw.texture.expect("a diffuse is bound");
        let fifth = label(&built.model.fifth_maps, at).expect("a mask fifth");
        let sixth = label(&built.model.sixth_maps, at).expect("a wave sixth");
        // `mageffect_modded` authors no normal map, and nothing else may take the third.
        let third = label(&built.model.pad_masks, at);
        let material = materials
            .iter()
            .find(|m| {
                m.sampler(name_hash("Emiss_Mask")) == Some(fifth)
                    && m.sampler(name_hash("Wave")) == Some(sixth)
                    && m.sampler(NORMAL_SAMPLER) == third
                    && m.param(name_hash("Colour")) == Some(colour.to_vec())
                    && m.param(name_hash("UVScale")) == Some(vec![scale])
            })
            .unwrap_or_else(|| panic!("no material binds {fifth} and {sixth} over {third:?}"));
        let (name, expected) = floors
            .iter()
            .find(|(s, _)| stem(material) == *s)
            .expect("one of the asked stems");
        assert_eq!(floor, *expected, "{name}");
        let vertices = draw.look.vertices.clone();
        let entry = slots::material_index(built.model.vertices[vertices.start as usize].slots);
        assert_eq!(
            built.model.materials[entry as usize - 1].surface,
            *surface(&built.model, draw).expect("a look"),
            "the vertex names the draw's own row"
        );
        *carried.entry(name).or_default() += vertices.len();
    }
    for (name, _) in floors {
        assert_eq!(
            carried.get(name).copied().unwrap_or(0),
            wanted(built, name),
            "{name}: every vertex carries the wave"
        );
    }
}

fn magstrips(circuit: &str, directions: &[&str], floors: &[(&str, f32)]) {
    for direction in directions {
        let Some(built) = build(circuit, direction) else {
            return;
        };
        check_magstrips(&built, floors);
    }
}

const BOTH: [&str; 2] = ["track", "track_reversed"];

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn moa_thermas_magstrips_dodge_by_their_own_programs() {
    magstrips("03_moa_therma", &BOTH, &[("mageffect08", 0.75)]);
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn metropias_magstrips_dodge_by_their_own_programs() {
    magstrips("02_metropia", &BOTH, &[("mageffect08", 0.75)]);
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn chenghous_magstrips_dodge_without_the_floor_and_its_modded_strip_with_it() {
    magstrips(
        "04_chenghou_project",
        &["track_reversed"],
        &[("mageffect08", 0.0), ("mageffect_modded", 0.75)],
    );
    magstrips(
        "04_chenghou_project",
        &["track"],
        &[("mageffect_modded", 0.75)],
    );
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn ubermalls_modded_magstrips_dodge_as_the_plain_ones_do() {
    magstrips("05_ubermall", &BOTH, &[("mageffect_modded", 0.75)]);
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn amphiseums_and_modestos_reversed_magstrips_dodge_by_their_own_programs() {
    magstrips("amphiseum", &["track_reversed"], &[("mageffect08", 0.75)]);
    magstrips(
        "modesto_heights",
        &["track_reversed"],
        &[("mageffect08", 0.75)],
    );
}

/// Every `stem` submesh carries the scrolling-glow entry at its material's rates, streak and
/// hexagon tiling, `Multiply` drawn and `BaseColour` third (the hexagons fourth on `_v3`).
fn check_scroller(built: &Built, stem_name: &str, hexagon: bool) {
    let materials: Vec<&Material> = built
        .decoded
        .materials
        .iter()
        .filter(|m| stem(m) == stem_name)
        .collect();
    assert!(!materials.is_empty(), "{stem_name}");
    let value =
        |m: &Material, name: &str| m.param(name_hash(name)).and_then(|v| v.first().copied());
    let mut carried = 0;
    for draw in draws(&built.model) {
        let Some(&Surface::ScrollerGlow {
            rate,
            streak,
            tile,
            hexagon: h,
        }) = surface(&built.model, draw)
        else {
            continue;
        };
        if h != hexagon {
            continue;
        }
        let at = draw.texture.expect("a picture is bound");
        let drawn = label(&built.model.textures, at).expect("the drawn picture");
        let third = label(&built.model.pad_masks, at).expect("the colour picture third");
        let fourth =
            hexagon.then(|| label(&built.model.wave_maps, at).expect("the hexagons fourth"));
        materials
            .iter()
            .find(|m| {
                m.sampler(name_hash("Multiply")) == Some(drawn)
                    && m.sampler(name_hash("BaseColour")) == Some(third)
                    && (!hexagon || m.sampler(name_hash("Hexagon")) == fourth)
                    && value(m, "U_offest_per_second") == Some(rate[0])
                    && value(m, "V_offest_per_second") == Some(rate[1])
                    && value(m, "Streak") == Some(streak)
                    && (!hexagon
                        || (value(m, "UTileValue") == Some(tile[0])
                            && value(m, "VTileValue") == Some(tile[1])))
            })
            .unwrap_or_else(|| panic!("no material binds {drawn} and {third}"));
        carried += draw.look.vertices.len();
    }
    assert_eq!(carried, wanted(built, stem_name), "{stem_name}");
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn talons_junctions_glows_scroll_their_colour_both_ways_round() {
    for direction in BOTH {
        let Some(built) = build("talons_junction", direction) else {
            return;
        };
        check_scroller(&built, "scroller_glow_v3", true);
        check_scroller(&built, "scroller_glow_v4", false);
    }
}

/// Every crowd submesh (`fc08_Effects_Crowd`, `NR_crowd_bustle`, `_normal`) carries the bustle at
/// its material's `lodScale` and `noiseScale`, its own sheet drawn and its own noise third, or
/// fifth where the third holds its normal map. Returns how many read it fifth.
fn check_crowds(built: &Built) -> usize {
    let crowds: Vec<&Material> = built
        .decoded
        .materials
        .iter()
        .filter(|m| {
            matches!(
                stem(m).as_str(),
                "fc08_effects_crowd" | "nr_crowd_bustle" | "nr_crowd_bustle_normal"
            )
        })
        .collect();
    assert!(!crowds.is_empty());
    let sampler = |m: &Material, names: [&str; 2]| {
        names
            .iter()
            .find_map(|n| m.sampler(name_hash(n)).map(str::to_string))
    };
    let value =
        |m: &Material, name: &str| m.param(name_hash(name)).and_then(|v| v.first().copied());
    let (mut carried, mut fifth_noise) = (0, 0);
    for draw in draws(&built.model) {
        let Some(&Surface::CrowdBustle {
            uv_scale,
            rate,
            strength,
            noise_fifth,
        }) = surface(&built.model, draw)
        else {
            continue;
        };
        assert_eq!(rate, 0.05);
        let at = draw.texture.expect("a sheet is bound");
        let drawn = label(&built.model.textures, at).expect("the sheet");
        let third = label(&built.model.pad_masks, at);
        let noise = if noise_fifth {
            label(&built.model.fifth_maps, at)
        } else {
            third
        }
        .expect("the noise");
        let found = crowds.iter().find(|m| {
            sampler(m, ["DiffuseTexture", "DiffuseMap"]).as_deref() == Some(drawn)
                && sampler(m, ["throngNoiseTexture", "throngNoiseMap"]).as_deref() == Some(noise)
                && (!noise_fifth || m.sampler(NORMAL_SAMPLER) == third)
                && value(m, "lodScale") == Some(uv_scale)
                && value(m, "noiseScale") == Some(strength)
        });
        assert!(found.is_some(), "no material binds {drawn} and {noise}");
        carried += draw.look.vertices.len();
        fifth_noise += usize::from(noise_fifth);
    }
    let wanted: usize = [
        "fc08_effects_crowd",
        "nr_crowd_bustle",
        "nr_crowd_bustle_normal",
    ]
    .iter()
    .map(|s| wanted(built, s))
    .sum();
    assert_eq!(carried, wanted, "every crowd vertex bustles");
    fifth_noise
}

/// Each HD circuit's crowds, both directions; returns how many draws read their noise fifth.
fn crowds_of(circuits: &[&str]) -> Option<usize> {
    let mut fifth = 0;
    for circuit in circuits {
        for direction in BOTH {
            fifth += check_crowds(&build(circuit, direction)?);
        }
    }
    Some(fifth)
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn the_hd_circuits_crowds_bustle_on_the_clock() {
    crowds_of(&[
        "01_vineta_k",
        "04_chenghou_project",
        "10_sebenco_climb",
        "15_anulpha_pass",
    ]);
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn the_hd_circuits_normal_mapped_crowds_read_their_noise_fifth() {
    let Some(fifth) = crowds_of(&[
        "amphiseum",
        "modesto_heights",
        "talons_junction",
        "tech_de_ra",
    ]) else {
        return;
    };
    assert!(fifth > 0, "a normal-mapped crowd reads its noise fifth");
}

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu and omega-eu-patch"]
fn the_2048_circuits_crowds_bustle_on_the_clock() {
    for circuit in ["altima", "bridge", "park", "sol"] {
        let Some(built) = build_entry(&format!(
            "data/environments2048/{circuit}/track.final.rcsmodel"
        )) else {
            return;
        };
        check_crowds(&built);
    }
}

/// Every draw on a `TwoScroll` or `GradientCell` entry whose first picture is `picture`, with that
/// entry and the label of what it binds third.
fn scrolled<'m>(built: &'m Built, picture: &str) -> Vec<(&'m Surface, String)> {
    let model = &built.model;
    draws(model)
        .filter_map(|draw| {
            let at = draw.texture?;
            if !label(&model.textures, at)?.contains(picture) {
                return None;
            }
            // The vertices name the glow-table entry; the look keeps only the role bits.
            let vertex = &model.vertices[model.indices[draw.range.start as usize] as usize];
            let entry = slots::material_index(vertex.slots).checked_sub(1)?;
            let surface = &model.materials.get(entry as usize)?.surface;
            Some((surface, label(&model.pad_masks, at)?.to_string()))
        })
        .filter(|(s, _)| matches!(s, Surface::TwoScroll { .. } | Surface::EmissiveAdd { .. }))
        .collect()
}

/// Amphiseum's strips and second hologram and Vineta K's falls, at the rates their materials
/// author, on the pictures their own programs sample.
#[test]
#[ignore = "needs Omega extracted"]
fn omegas_strips_hologram_and_falls_move_at_their_own_rates() {
    let Some(amphiseum) = build("amphiseum", "track") else {
        return;
    };
    let vineta = build("01_vineta_k", "track").expect("Omega is extracted");
    let strips = scrolled(&amphiseum, "dc_lightspage");
    assert!(!strips.is_empty(), "no animlights draw");
    for (surface, gradient) in strips {
        assert!(
            matches!(
                surface,
                Surface::EmissiveAdd {
                    kind: oag_mesh::mesh::material::AddKind::GradientCell,
                    scroll,
                    ..
                } if *scroll == 1.5
            ),
            "{surface:?}"
        );
        assert!(gradient.contains("dc_gradient_d"), "{gradient}");
    }
    // The gradient is read at the file's second packed pair, `Uv2`.
    let second: std::collections::HashSet<[u32; 2]> = amphiseum
        .decoded
        .submeshes
        .iter()
        .filter(|s| {
            s.material
                .and_then(|m| amphiseum.decoded.materials.get(m))
                .is_some_and(|m| stem(m) == "animlights")
        })
        .flat_map(|s| &s.packed_texcoords)
        .map(|p| [p[2], p[3]].map(f32::to_bits))
        .collect();
    let on_the_entry = amphiseum
        .model
        .vertices
        .iter()
        .filter(|v| {
            slots::material_index(v.slots)
                .checked_sub(1)
                .and_then(|i| amphiseum.model.materials.get(i as usize))
                .is_some_and(|m| {
                    matches!(
                        m.surface,
                        Surface::EmissiveAdd {
                            kind: oag_mesh::mesh::material::AddKind::GradientCell,
                            ..
                        }
                    )
                })
        })
        .collect::<Vec<_>>();
    assert!(!on_the_entry.is_empty());
    assert!(
        on_the_entry
            .iter()
            .all(|v| second.contains(&v.texcoord2.map(f32::to_bits))),
        "a strip vertex reads its gradient off another set"
    );
    for (picture, built, rates, sum, third) in [
        (
            "advert_a",
            &amphiseum,
            ([0.5, 0.0], [0.0, 4.54]),
            true,
            "dc_gradient_horizontal",
        ),
        (
            "and_waterfoam_blend",
            &vineta,
            ([0.0, 1.0], [0.0, 0.45166]),
            false,
            "martin_waterfallspray_alphablend",
        ),
    ] {
        let found: Vec<_> = scrolled(built, picture)
            .into_iter()
            .filter(|(s, _)| matches!(s, Surface::TwoScroll { .. }))
            .collect();
        assert!(
            !found.is_empty(),
            "no {picture} draw on two scrolled pictures"
        );
        for (surface, bound) in found {
            assert_eq!(
                *surface,
                Surface::TwoScroll {
                    first: rates.0,
                    second: rates.1,
                    sum,
                },
                "{picture}"
            );
            assert!(bound.contains(third), "{picture} third {bound}");
        }
    }
}
