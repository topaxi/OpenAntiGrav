//! 2048's two clocked material families whose programs are read: the 5 by 5 flipbook
//! (`fc07_lambert_alpha_uvanim_5x5colume`, `frameRate`) and the scanline sheet that scrolls
//! (`fc02_effects_uscroll_scanlines_emissive`, `TimeScaler`).
//!
//! **The disc-backed tests are `#[ignore]`d and never run in CI.** They need game content; run
//! with `just test-data`. The law test needs none.
//!
//! The flipbook's program (`docs/formats/2048-material-params.md`, "The flipbook") takes
//! `n = frameRate * time`, `floor(n, 0.2 n)` and samples `(uv + that) * 0.2`. The scanline
//! sheet's vertex program adds `-time * TimeScaler` to the first coordinate pair's `v`, and its
//! fragment is `fog(D^2 * E^2)`: the video screens' scrolling program. Drop the flipbook's
//! track from `glow::plan` or the family from `emissive_add::kind_of` and the disc tests go red;
//! change the stepping and the law test does.

use std::path::Path;

use oag_mesh::mesh::material::{AddKind, GlowWeight, Lighting, Surface, WaveCombine};
use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::{AnimTrack, ModelTexture, Texels, UploadedTexture, slots};

const ARCHIVE: &str = "vita/PCSF00007/base/PSP2/data.psarc";
const DLC1: &str = "vita/PCSF00007/dlc1/PSP2/dlc1.psarc";
const DLC2: &str = "vita/PCSF00007/dlc2/PSP2/dlc2.psarc";

fn open(name: &str) -> Option<oag_assets::psarc::Archive> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted")
        .join(name);
    match oag_assets::psarc::Archive::open_file(&path) {
        Ok(archive) => Some(archive),
        Err(_) => {
            assert!(
                std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
                "OAG_REQUIRE_GAME_DATA is set but {} is missing",
                path.display()
            );
            println!("skipping: 2048 is not extracted");
            None
        }
    }
}

/// Every draw of the built model, whichever list the transparency routing put it in.
/// Per vertex, whether a draw whose look `keep` admits wrote it: the role bits a vertex's draw
/// carries travel on its look, not on the vertex.
fn look_mask(model: &oag_mesh::mesh::Model, keep: impl Fn(&Surface) -> bool) -> Vec<bool> {
    let mut mask = vec![false; model.vertices.len()];
    for draw in all_draws(model) {
        let admitted = draw
            .look
            .index
            .checked_sub(1)
            .and_then(|at| model.looks.get(usize::from(at)))
            .is_some_and(|m| keep(&m.surface));
        if admitted {
            for at in draw.look.vertices.clone() {
                mask[at as usize] = true;
            }
        }
    }
    mask
}

fn all_draws(model: &oag_mesh::mesh::Model) -> impl Iterator<Item = &oag_mesh::mesh::DrawCall> {
    model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
}

type Built = (oag_mesh::mesh::Model, oag_rcs::rcsmodel::psp2::Model);

fn build(entry: &str) -> Option<Built> {
    build_from(ARCHIVE, entry)
}

fn build_from(name: &str, entry: &str) -> Option<Built> {
    let mut archive = open(name)?;
    let mut base = open(ARCHIVE)?;
    let blob = archive.read_path(entry).expect("the model ships");
    let decoded = oag_rcs::rcsmodel::psp2::parse(&blob).expect("parses");
    let (model, _) = psp2::build(entry, &blob, None, &mut |p| {
        archive.read_path(p).or_else(|_| base.read_path(p)).ok()
    })
    .expect("builds");
    Some((model, decoded))
}

fn stem_is(material: &oag_rcs::rcsmodel::psp2::material::Material, stem: &str) -> bool {
    material
        .name
        .to_ascii_lowercase()
        .ends_with(&format!("/{stem}.rcsmaterial"))
}

/// The flipbook's `(scale, offset)` at a frame rate of 8 a second.
fn flipbook(seconds: f32) -> ([f32; 2], [f32; 2]) {
    AnimTrack::Flipbook { frame_rate: 8.0 }.sample(seconds)
}

#[test]
fn the_flipbook_steps_a_column_a_frame_and_a_row_every_five_and_wraps_at_twenty_five() {
    // `(uv + floor(n, 0.2 n)) * 0.2`, the sampler wrapping: frame 0 is the first cell.
    assert_eq!(flipbook(0.0), ([0.2; 2], [0.0, 0.0]));
    // Held between frames: 0.124 s at 8 a second is still frame 0.
    assert_eq!(flipbook(0.124).1, [0.0, 0.0]);
    // Frame 1 is the next column, same row.
    assert_eq!(flipbook(0.125).1, [0.2, 0.0]);
    assert_eq!(flipbook(0.5).1, [0.8, 0.0]);
    // Frame 5 wraps the column back and takes the next row.
    assert_eq!(flipbook(0.625).1, [0.0, 0.2]);
    assert_eq!(flipbook(0.75).1, [0.2, 0.2]);
    // Frame 24 is the last cell; frame 25 is the first again.
    assert_eq!(flipbook(3.0).1, [0.8, 0.8]);
    assert_eq!(flipbook(3.125).1, [0.0, 0.0]);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn parks_zone_model_steps_every_flipbook_submesh_at_its_authored_frame_rate() {
    let Some((model, decoded)) = build("data/art/published/environments/park/trackZone.rcsmodel")
    else {
        return;
    };
    let rates: std::collections::BTreeSet<u32> = decoded
        .materials
        .iter()
        .filter(|m| stem_is(m, "fc07_lambert_alpha_uvanim_5x5colume"))
        .map(|m| {
            m.param(oag_rcs::rcsmaterial::name_hash("frameRate"))
                .expect("authors frameRate")[0]
                .to_bits()
        })
        .collect();
    assert!(!rates.is_empty());
    let mut stepped = 0usize;
    let mut played: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    for vertex in &model.vertices {
        let Some(track) = (vertex.anim as usize).checked_sub(1) else {
            continue;
        };
        if let Some(AnimTrack::Flipbook { frame_rate }) = model.anim_tracks.get(track) {
            played.insert(frame_rate.to_bits());
            stepped += 1;
        }
    }
    assert!(stepped > 100, "{stepped} flipbook vertices");
    assert_eq!(played, rates);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn cathedrals_scanline_sheets_scroll_at_their_authored_time_scaler() {
    let Some((model, decoded)) = build("data/art/published/environments/cathedral/track.rcsmodel")
    else {
        return;
    };
    let rates: std::collections::BTreeSet<u32> = decoded
        .materials
        .iter()
        .filter(|m| stem_is(m, "fc02_effects_uscroll_scanlines_emissive"))
        .map(|m| {
            m.param(oag_rcs::rcsmaterial::name_hash("TimeScaler"))
                .expect("authors TimeScaler")[0]
                .to_bits()
        })
        .collect();
    assert!(!rates.is_empty());
    let mut played: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    let mut carried = 0usize;
    for vertex in &model.vertices {
        let index = slots::material_index(vertex.slots) as usize;
        let Some(entry) = index.checked_sub(1).map(|i| &model.materials[i]) else {
            continue;
        };
        if let Surface::EmissiveAdd {
            kind: AddKind::ScreenCell,
            scroll,
            ..
        } = entry.surface
            && scroll != 0.0
        {
            played.insert(scroll.to_bits());
            carried += 1;
        }
    }
    assert!(carried > 50, "{carried} scanline vertices");
    assert!(
        rates.is_superset(&played) && !played.is_empty(),
        "{played:?} vs {rates:?}"
    );
}

/// The vertex clocks' wiring: per family, the track its program's law gives, from the values the
/// material authors (read here by name, not through the mesh crate's table).
struct Family {
    stem: &'static str,
    law: LawOf,
}

/// `(u, v)` rate per second and the `v` scale, read from the material.
type LawOf = fn(&dyn Fn(&str) -> f32) -> ([f32; 2], f32);

fn check_families(archive: &str, entry: &str, families: &[Family]) {
    let Some((model, decoded)) = build_from(archive, entry) else {
        return;
    };
    for family in families {
        let wanted: Vec<_> = decoded
            .materials
            .iter()
            .enumerate()
            .filter(|(_, m)| stem_is(m, family.stem))
            .collect();
        assert!(!wanted.is_empty(), "{} is not on {entry}", family.stem);
        for (index, material) in wanted {
            let vertices: usize = decoded
                .submeshes
                .iter()
                .filter(|s| s.material == Some(index))
                .map(|s| s.positions.len())
                .sum();
            let read = |name: &str| {
                material
                    .param(oag_rcs::rcsmaterial::name_hash(name))
                    .unwrap_or_else(|| panic!("{} authors {name}", family.stem))[0]
            };
            let (rate, v_scale) = (family.law)(&read);
            let want = if v_scale == 1.0 {
                format!("{:?}", AnimTrack::Scroll(rate))
            } else {
                format!("{:?}", AnimTrack::ScaledScroll { v_scale, rate })
            };
            let carried = model
                .vertices
                .iter()
                .filter_map(|v| model.anim_tracks.get((v.anim as usize).checked_sub(1)?))
                .filter(|t| format!("{t:?}") == want)
                .count();
            assert!(
                carried >= vertices && vertices > 0,
                "{}: {carried} vertices carry {want}, the material draws {vertices}",
                family.stem
            );
        }
    }
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn altimas_zone_laser_strips_scroll_one_tile_a_second_in_v() {
    check_families(
        ARCHIVE,
        "data/art/published/environments/altima/trackZone.rcsmodel",
        &[
            Family {
                stem: "fc01_effects_vscroll_emissive_alpha",
                law: |_| ([0.0, 1.0], 1.0),
            },
            Family {
                stem: "fc01_effects_vscroll_emissive_alpha_glow",
                law: |_| ([0.0, 1.0], 1.0),
            },
        ],
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn moa_thermas_signs_and_strips_play_the_clocks_their_programs_add() {
    check_families(
        DLC1,
        "data/art/published/DLC1/environments/Moa_Therma/track.rcsmodel",
        &[
            Family {
                stem: "mr_uvanim_em_alpha",
                law: |p| ([p("U_offest_per_second"), p("V_offest_per_second")], 1.0),
            },
            Family {
                stem: "mr_uvanimdiffusealphaemissive",
                law: |p| {
                    let u = p("Diffuse_U_offest_per_second");
                    ([u, p("Diffuse_V_offest_per_second")], 1.0)
                },
            },
            Family {
                stem: "dc_hologramsigns",
                law: |p| ([p("TymeConstant"), 0.0], 1.0),
            },
            Family {
                stem: "dc_hologramstars",
                law: |p| ([0.0, -p("TymeConstant")], 1.0),
            },
            Family {
                stem: "fc01_emissive_simple_uscroll",
                law: |_| ([1.0, 0.0], 1.0),
            },
        ],
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn talons_junctions_traffic_and_stripes_run_in_u_at_time_mult() {
    let time_mult: LawOf = |p| ([p("Time_Mult"), 0.0], 1.0);
    check_families(
        DLC2,
        "data/art/published/DLC1/environments/talons_junction/track.rcsmodel",
        &[
            Family {
                stem: "animating_traffic_cheaper",
                law: time_mult,
            },
            Family {
                stem: "outerstripeseffect",
                law: time_mult,
            },
            Family {
                stem: "scanlinetext",
                law: time_mult,
            },
            Family {
                stem: "cf_startbeam_glow",
                law: |_| ([0.0, 1.0], 1.0),
            },
        ],
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn amphiseums_arrows_keep_their_v_scale_while_both_axes_run_at_time_scaler() {
    check_families(
        DLC2,
        "data/art/published/DLC1/environments/amphiseum/track.rcsmodel",
        &[Family {
            stem: "fc02_effects_uscroll_vscroll_colour_emissive_alpha",
            law: |p| {
                let t = p("TimeScaler");
                ([t, t], p("Emissive_UV_Scale"))
            },
        }],
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn altimas_arrows_and_banner_scroll_at_their_scale() {
    check_families(
        ARCHIVE,
        "data/art/published/environments/altima/track.rcsmodel",
        &[
            Family {
                stem: "fc02_effects_uscroll_vscroll_colour_emissive_alpha",
                law: |p| {
                    let t = p("TimeScaler");
                    ([t, t], p("Emissive_UV_Scale"))
                },
            },
            Family {
                stem: "fc02_effects_vscroll_colour_emissive_alpha",
                law: |p| ([0.0, p("TimeScaler")], p("Emissive_UV_Scale")),
            },
        ],
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_remaining_clocked_families_scroll_where_they_ship() {
    check_families(
        DLC2,
        "data/art/published/DLC1/environments/tech_de_ra/track.rcsmodel",
        &[
            Family {
                stem: "aimi_text",
                law: |p| ([p("Time_Mult"), 0.0], 1.0),
            },
            Family {
                stem: "fc02_effects_vscroll_emissive_alpha_vertexcol",
                law: |p| ([0.0, p("Speed")], 1.0),
            },
        ],
    );
    check_families(
        DLC1,
        "data/art/published/DLC1/environments/Sebenco_Climb/track.rcsmodel",
        &[Family {
            stem: "jd_uvanim_emissivealphamultiply",
            law: |p| ([p("U_offest_per_second"), p("V_offest_per_second")], 1.0),
        }],
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn arenas_zone_model_tags_both_pixelated_variants_with_their_colour_slot() {
    let Some((model, _)) = build("data/art/published/environments/arena/trackZone.rcsmodel") else {
        return;
    };
    // `zonefc09_pixelated` reads `Zone_Colour1` and `_pixelatedracification` `Zone_Colour7`:
    // `ZONE_PIXEL_ALPHA + k`.
    let tags: std::collections::BTreeSet<u32> = model
        .vertices
        .iter()
        // Below the cube field's tag (22).
        .filter(|v| v.colour[3] > 11.5 && v.colour[3] < 21.5)
        .map(|v| v.colour[3] as u32)
        .collect();
    assert_eq!(tags, std::collections::BTreeSet::from([13, 19]));
}

/// The cube field (`zonefc07_cube_animation_1`) takes the program's tag with `VertexColour1.r`
/// as its ramp coordinate, and Tower's blinking nodes draw through the clip: collapsed at some
/// times and not at others.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn towers_zone_model_tags_its_cubes_and_blinks_them() {
    let Some(mut archive) = open(ARCHIVE) else {
        return;
    };
    let stem = "data/art/published/environments/tower/trackZone";
    let read = |archive: &mut oag_assets::psarc::Archive, ext: &str| {
        archive.read_path(&format!("{stem}.{ext}")).expect("ships")
    };
    let blob = read(&mut archive, "rcsmodel");
    let skeleton = read(&mut archive, "rcsskeleton");
    let clip = read(&mut archive, "rcsanimclip");
    let animation = psp2::Animation::parse(&skeleton, Some(&clip)).expect("the rig parses");
    let decoded = oag_rcs::rcsmodel::psp2::parse(&blob).expect("parses");
    let frozen = psp2::placement::plan(&decoded.scene, Some(&animation)).frozen;
    assert_eq!(
        frozen, 0,
        "a node past the table would stand still and never blink"
    );
    let (model, _) = psp2::build(stem, &blob, Some(&animation), &mut |p| {
        archive.read_path(p).ok()
    })
    .expect("builds");
    let cubes: Vec<_> = model
        .vertices
        .iter()
        .filter(|v| v.colour[3] == 22.0)
        .collect();
    assert!(cubes.iter().all(|v| (0.0..=1.0).contains(&v.colour[0])));
    let ramp: std::collections::BTreeSet<u32> = cubes
        .iter()
        .map(|v| (v.colour[0] * 255.0).round() as u32)
        .collect();
    assert!(
        ramp.contains(&0) && ramp.contains(&254) && ramp.len() > 10,
        "{ramp:?}"
    );
    let slots: std::collections::BTreeSet<usize> = cubes
        .iter()
        .filter_map(|v| (v.xform as usize).checked_sub(1))
        .collect();
    let hidden: Vec<Vec<bool>> = (0..400)
        .map(|i| {
            let world = model.sample_anim_nodes(i as f32 / 30.0);
            slots.iter().map(|&s| world[s] == [0.0; 16]).collect()
        })
        .collect();
    let blinking = (0..slots.len())
        .filter(|&i| hidden.iter().any(|t| t[i]) && hidden.iter().any(|t| !t[i]))
        .count();
    println!(
        "{} cube vertices, {} nodes, {blinking} blinking",
        cubes.len(),
        slots.len()
    );
    assert_eq!(blinking, 100);
}

/// Every vertex of a `stem` submesh carries the magstrip role and an entry with `combine`, and
/// the draws carrying the role hold the emissive picture and the wave on the third and fourth
/// bindings.
fn check_magstrip(archive: &str, entry: &str, stem: &str, combine: WaveCombine) {
    let Some((model, decoded)) = build_from(archive, entry) else {
        return;
    };
    let wanted: usize = decoded
        .submeshes
        .iter()
        .filter(|s| {
            let material = s.material.and_then(|i| decoded.materials.get(i));
            material.is_some_and(|m| stem_is(m, stem))
        })
        .map(|s| s.positions.len())
        .sum();
    let wave = look_mask(&model, |s| matches!(s, Surface::MagWave { .. }));
    let carried = model
        .vertices
        .iter()
        .zip(&wave)
        .filter(|(v, w)| {
            **w && matches!(
                    slots::material_index(v.slots).checked_sub(1).map(|i| &model.materials[i as usize].surface),
                    Some(Surface::MagWave { combine: c, .. }) if *c == combine
                )
        })
        .count();
    assert!(wanted > 0, "{stem} is not on {entry}");
    assert!(
        carried >= wanted,
        "{stem}: {carried} of {wanted} vertices carry the wave"
    );
    let mut checked = 0;
    for draw in all_draws(&model) {
        let Some(&first) =
            model.indices[draw.range.start as usize..draw.range.end as usize].first()
        else {
            continue;
        };
        if !wave[first as usize] {
            continue;
        }
        checked += 1;
        let at = draw.texture.expect("a diffuse is bound");
        assert!(model.pad_masks[at].is_some(), "{stem}: no emissive");
        assert!(model.wave_maps[at].is_some(), "{stem}: no wave");
    }
    assert!(checked > 0, "{stem}: no draw carries the wave");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn moa_thermas_magstrip_dodges_with_the_squared_wave() {
    check_magstrip(
        DLC1,
        "data/art/published/DLC1/environments/Moa_Therma/track.rcsmodel",
        "mageffect08",
        WaveCombine::Squared,
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn talons_junctions_floor_magstrip_dodges_as_the_plain_one_does() {
    check_magstrip(
        DLC2,
        "data/art/published/DLC1/environments/talons_junction/track.rcsmodel",
        "mageffect08_floor",
        WaveCombine::Squared,
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn ubermalls_modded_magstrip_adds_the_tinted_wave() {
    check_magstrip(
        DLC1,
        "data/art/published/DLC1/environments/Ubermall/track.rcsmodel",
        "mageffect_modded",
        WaveCombine::SquaredAdd,
    );
}

/// Every `stem` submesh's vertices carry a scrolling-glow entry at the material's authored rate,
/// and their draws bind the colour picture third and, where `hexagon`, the hexagon fourth.
fn check_scroller(stem: &str, hexagon: bool) {
    let Some((model, decoded)) = build_from(
        DLC2,
        "data/art/published/DLC1/environments/talons_junction/track.rcsmodel",
    ) else {
        return;
    };
    let rates: Vec<[u32; 2]> = decoded
        .materials
        .iter()
        .filter(|m| stem_is(m, stem))
        .map(|m| {
            ["U_offest_per_second", "V_offest_per_second"].map(|n| {
                m.param(oag_rcs::rcsmaterial::name_hash(n))
                    .expect("authors a rate")[0]
                    .to_bits()
            })
        })
        .collect();
    let wanted: usize = decoded
        .submeshes
        .iter()
        .filter(|s| {
            let material = s.material.and_then(|i| decoded.materials.get(i));
            material.is_some_and(|m| stem_is(m, stem))
        })
        .map(|s| s.positions.len())
        .sum();
    assert!(wanted > 0, "{stem} is not on Talon's Junction");
    let scrolls = |slots_word: u32| {
        let index = slots::material_index(slots_word).checked_sub(1)?;
        match model.materials[index as usize].surface {
            Surface::ScrollerGlow {
                rate, hexagon: h, ..
            } if h == hexagon => Some(rate.map(f32::to_bits)),
            _ => None,
        }
    };
    let carried = model
        .vertices
        .iter()
        .filter(|v| scrolls(v.slots).is_some_and(|r| rates.contains(&r)))
        .count();
    assert!(
        carried >= wanted,
        "{stem}: {carried} of {wanted} vertices scroll"
    );
    let mut checked = 0;
    for draw in all_draws(&model) {
        let Some(&first) =
            model.indices[draw.range.start as usize..draw.range.end as usize].first()
        else {
            continue;
        };
        if scrolls(model.vertices[first as usize].slots).is_none() {
            continue;
        }
        checked += 1;
        let at = draw.texture.expect("the multiply picture is bound");
        assert!(model.pad_masks[at].is_some(), "{stem}: no colour picture");
        assert_eq!(
            model.wave_maps.get(at).is_some_and(Option::is_some),
            hexagon
        );
    }
    assert!(checked > 0, "{stem}: no draw scrolls");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn talons_junctions_v3_glow_scrolls_its_colour_under_the_hexagons() {
    check_scroller("scroller_glow_v3", true);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn talons_junctions_v4_glow_scrolls_its_colour() {
    check_scroller("scroller_glow_v4", false);
}

/// Every `stem` submesh's vertices carry HD's billboard role, its two entries at the material's
/// authored rates, and the two coordinate pairs `(u, w v)` and `k (u, v)`; its draws bind the
/// smoke second and the cell tile third.
fn check_billboard(entry: &str, stem: &str) {
    let Some((model, decoded)) = build_from(DLC2, entry) else {
        return;
    };
    let read = |m: &oag_rcs::rcsmodel::psp2::material::Material, n: &str| {
        m.param(oag_rcs::rcsmaterial::name_hash(n))
            .unwrap_or_else(|| panic!("{stem} authors {n}"))[0]
    };
    let wanted: Vec<_> = decoded
        .materials
        .iter()
        .filter(|m| stem_is(m, stem))
        .map(|m| {
            (
                read(m, "SmokeScale").to_bits(),
                read(m, "ScanlineScale").to_bits(),
                (-read(m, "ScanlineRate")).to_bits(),
            )
        })
        .collect();
    let total: usize = decoded
        .submeshes
        .iter()
        .filter(|s| {
            let material = s.material.and_then(|i| decoded.materials.get(i));
            material.is_some_and(|m| stem_is(m, stem))
        })
        .map(|s| s.positions.len())
        .sum();
    assert!(total > 0, "{stem} is not on {entry}");
    let entries = |slots_word: u32| {
        let at = slots::material_index(slots_word).checked_sub(1)? as usize;
        match (
            model.materials.get(at)?.surface,
            model.materials.get(at + 1)?.surface,
        ) {
            (
                Surface::HoloRates {
                    rates,
                    single_pair: true,
                },
                Surface::HoloLayer {
                    scan_scale,
                    layer_v,
                    ..
                },
            ) => Some((scan_scale, layer_v, rates[1])),
            _ => None,
        }
    };
    let billboard = look_mask(&model, |s| *s == Surface::HoloBillboard);
    let mut carried = 0;
    for (v, _) in model.vertices.iter().zip(&billboard).filter(|(_, b)| **b) {
        let Some((k, w, scroll)) = entries(v.slots) else {
            continue;
        };
        if !wanted.contains(&(k.to_bits(), w.to_bits(), scroll.to_bits())) {
            continue;
        }
        let [u, t] = v.texcoord;
        assert_eq!(v.lightmap_texcoord, [u, w * t]);
        assert_eq!(v.texcoord2, [k * u, k * t]);
        carried += 1;
    }
    assert!(
        carried >= total,
        "{stem}: {carried} of {total} vertices carry the billboard"
    );
    let mut checked = 0;
    for draw in all_draws(&model) {
        let Some(&first) =
            model.indices[draw.range.start as usize..draw.range.end as usize].first()
        else {
            continue;
        };
        if !billboard[first as usize] {
            continue;
        }
        checked += 1;
        let at = draw.texture.expect("the advert is bound");
        assert!(model.pad_masks[at].is_some(), "{stem}: no cell tile");
        assert!(model.lightmaps[at].is_some(), "{stem}: no smoke");
    }
    assert!(checked > 0, "{stem}: no draw carries the billboard");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn talons_junctions_billboards_run_hds_scanline_program() {
    check_billboard(
        "data/art/published/DLC1/environments/talons_junction/track.rcsmodel",
        "scanlinebillboard",
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn tech_de_ras_boosted_and_desaturated_billboards_bind() {
    let track = "data/art/published/DLC1/environments/tech_de_ra/track.rcsmodel";
    check_billboard(track, "scanlinebillboard_alphaboost");
    check_billboard(track, "scanlinebillboard_desaturate");
}

/// Every `stem` submesh's vertices take their draw's coverage from the picture's alpha
/// (`slots::DEFAULT`), not its red.
fn check_alpha_lane(entry: &str, stem: &str) {
    let Some((model, decoded)) = build_from(ARCHIVE, entry) else {
        return;
    };
    let wanted: Vec<usize> = (0..decoded.submeshes.len())
        .filter(|&i| {
            let m = decoded.submeshes[i]
                .material
                .and_then(|m| decoded.materials.get(m));
            m.is_some_and(|m| stem_is(m, stem))
        })
        .collect();
    assert!(!wanted.is_empty(), "{stem} is not on {entry}");
    let total: usize = wanted
        .iter()
        .map(|&i| decoded.submeshes[i].positions.len())
        .sum();
    // Vertices are pushed in submesh order, one per position.
    let mut at = 0;
    let mut covered = 0;
    for (i, submesh) in decoded.submeshes.iter().enumerate() {
        let n = submesh.positions.len();
        if wanted.contains(&i) {
            covered += model.vertices[at..at + n]
                .iter()
                .filter(|v| v.slots & slots::DEFAULT != 0)
                .count();
        }
        at += n;
    }
    assert_eq!(at, model.vertices.len(), "one vertex per position");
    assert_eq!(covered, total, "{stem}: coverage by alpha");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_crowd_cuts_out_by_its_own_alpha() {
    check_alpha_lane(
        "data/art/published/environments/altima/track.rcsmodel",
        "fc08_effects_crowd",
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_sampled_weapon_rings_and_glow_tube_cover_by_their_own_alpha() {
    check_alpha_lane(
        "data/Weapons2048/hd_bomb_sphere_bloomring.rcsmodel",
        "hd_bombfire_bloomring",
    );
    check_alpha_lane(
        "data/Weapons2048/hd_leachbeam_bloomring.rcsmodel",
        "hd_leachbeam_bloomring",
    );
    check_alpha_lane(
        "data/Weapons2048/hd_missile_explosion.rcsmodel",
        "hd_missile_explosion_lightrays_glow",
    );
    check_alpha_lane(
        "data/art/published/DLC1/environments/Anulpha_Pass/track.rcsmodel",
        "cf_glow_tube",
    );
}

/// Every `fc08_Effects_Crowd` vertex carries HD's bustle entry at the material's own two
/// parameters, and its draw binds the noise third.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn altimas_crowd_bustles_on_the_clock() {
    let Some((model, decoded)) = build("data/art/published/environments/altima/track.rcsmodel")
    else {
        return;
    };
    let read = |m: &oag_rcs::rcsmodel::psp2::material::Material, n: &str| {
        m.param(oag_rcs::rcsmaterial::name_hash(n))
            .expect("authored")[0]
            .to_bits()
    };
    let wanted: Vec<_> = decoded
        .materials
        .iter()
        .filter(|m| stem_is(m, "fc08_effects_crowd"))
        .map(|m| (read(m, "lodScale"), read(m, "noiseScale")))
        .collect();
    assert!(!wanted.is_empty());
    let mut checked = 0;
    for draw in all_draws(&model) {
        let Some(&first) =
            model.indices[draw.range.start as usize..draw.range.end as usize].first()
        else {
            continue;
        };
        let index = slots::material_index(model.vertices[first as usize].slots);
        let Some(entry) = index.checked_sub(1).map(|i| &model.materials[i as usize]) else {
            continue;
        };
        let Surface::CrowdBustle {
            uv_scale, strength, ..
        } = entry.surface
        else {
            continue;
        };
        assert!(wanted.contains(&(uv_scale.to_bits(), strength.to_bits())));
        let at = draw.texture.expect("the sheet is bound");
        assert!(model.pad_masks[at].is_some(), "no noise");
        checked += 1;
    }
    assert!(checked > 0, "no draw bustles");
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn chenghous_sign_and_anulphas_glow_play_their_vertex_clocks() {
    check_families(
        DLC1,
        "data/art/published/DLC1/environments/Chenghou_Project/track.rcsmodel",
        &[Family {
            stem: "cf_chenghou_sign",
            law: |_| ([0.0, 0.2], 1.0),
        }],
    );
    check_families(
        DLC1,
        "data/art/published/DLC1/environments/Anulpha_Pass/track.rcsmodel",
        &[Family {
            stem: "mr_uvanim_em_glow",
            law: |p| ([p("U_offest_per_second"), p("V_offest_per_second")], 1.0),
        }],
    );
}

/// The surface a material's own parameters give.
type SurfaceOf = fn(&dyn Fn(&str) -> f32) -> Surface;

/// What one second-pair material must build: its glow-table surface, and whether the moving
/// picture takes the attribute's first pair.
struct PairLaw {
    stem: &'static str,
    surface: SurfaceOf,
    swapped: bool,
}

/// Every vertex of the stem's submeshes carries its surface, and its second coordinate pair is one
/// the file's packed attribute holds.
fn check_pairs(archive: &str, entry: &str, laws: &[PairLaw]) {
    let Some((model, decoded)) = build_from(archive, entry) else {
        return;
    };
    for law in laws {
        let index = decoded
            .materials
            .iter()
            .position(|m| stem_is(m, law.stem))
            .unwrap_or_else(|| panic!("{} is not on {entry}", law.stem));
        let material = &decoded.materials[index];
        let read = |name: &str| {
            material
                .param(oag_rcs::rcsmaterial::name_hash(name))
                .unwrap_or_else(|| panic!("{} authors {name}", law.stem))[0]
        };
        let want = (law.surface)(&read);
        let second: std::collections::HashSet<[u32; 2]> = decoded
            .submeshes
            .iter()
            .filter(|s| s.material == Some(index))
            .flat_map(|s| &s.packed_texcoords)
            .map(|p| {
                let pair = if law.swapped {
                    [p[0], p[1]]
                } else {
                    [p[2], p[3]]
                };
                pair.map(f32::to_bits)
            })
            .collect();
        assert!(!second.is_empty(), "{}", law.stem);
        let carried: Vec<_> = model
            .vertices
            .iter()
            .filter(|v| {
                (slots::material_index(v.slots) as usize)
                    .checked_sub(1)
                    .is_some_and(|i| model.materials[i].surface == want)
                    && second.contains(&v.texcoord2.map(f32::to_bits))
            })
            .collect();
        let drawn: usize = decoded
            .submeshes
            .iter()
            .filter(|s| s.material == Some(index))
            .map(|s| s.positions.len())
            .sum();
        assert!(
            carried.len() >= drawn && drawn > 0,
            "{}: {} of {drawn} vertices carry {want:?}",
            law.stem,
            carried.len()
        );
    }
}

fn cap(rate: [f32; 2], weight: GlowWeight) -> Surface {
    Surface::CapScroll {
        rate,
        weight,
        tint: [1.0; 3],
    }
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_second_pair_lamps_and_signs_move_at_their_programs_rates() {
    check_pairs(
        DLC1,
        "data/art/published/DLC1/environments/Sebenco_Climb/track.rcsmodel",
        &[
            PairLaw {
                stem: "cf_laserrail_cap",
                surface: |_| cap([0.0, 1.0], GlowWeight::DiffuseAlpha),
                swapped: false,
            },
            PairLaw {
                stem: "cf_chenghou_sign_2uv",
                surface: |_| cap([0.0, 0.2], GlowWeight::VertexColour),
                swapped: true,
            },
        ],
    );
    check_pairs(
        DLC1,
        "data/art/published/DLC1/environments/Chenghou_Project/track.rcsmodel",
        &[
            PairLaw {
                stem: "jd_landinglights",
                surface: |_| cap([0.0, 1.0], GlowWeight::DiffuseAlpha),
                swapped: false,
            },
            PairLaw {
                stem: "cf_offset_animated_lights",
                surface: |p| cap([0.0, p("loops_per_sec")], GlowWeight::DiffuseAlpha),
                swapped: false,
            },
        ],
    );
    check_pairs(
        DLC1,
        "data/art/published/DLC1/environments/Metropia/track.rcsmodel",
        &[PairLaw {
            stem: "cf_blimplights_anim",
            surface: |_| cap([0.0, 1.0], GlowWeight::DiffuseAlpha),
            swapped: false,
        }],
    );
    check_pairs(
        DLC1,
        "data/art/published/DLC1/environments/Ubermall/track.rcsmodel",
        &[PairLaw {
            stem: "mr_2nduvanimdiffuseemissive",
            surface: |p| cap([p("U_offest_per_second1"), 0.0], GlowWeight::BothAlphas),
            swapped: false,
        }],
    );
    check_pairs(
        DLC2,
        "data/art/published/DLC1/environments/amphiseum/track.rcsmodel",
        &[PairLaw {
            stem: "animlights",
            surface: |p| Surface::EmissiveAdd {
                kind: AddKind::GradientCell,
                tint: [1.0; 3],
                scroll: p("Speed"),
            },
            swapped: false,
        }],
    );
    check_pairs(
        DLC2,
        "data/art/published/DLC1/environments/modesto_heights/track.rcsmodel",
        &[PairLaw {
            stem: "sign_emissive_glow2uv",
            surface: |_| cap([0.0, 0.2], GlowWeight::VertexColour),
            swapped: true,
        }],
    );
}

/// The two-pair signs carry their `VertexColour1` in the colour lane, where it interpolates as
/// the program's varying does.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_two_pair_signs_carry_their_authored_vertex_colours() {
    let Some((model, decoded)) = build_from(
        DLC1,
        "data/art/published/DLC1/environments/Sebenco_Climb/track.rcsmodel",
    ) else {
        return;
    };
    let authored: std::collections::BTreeSet<[u8; 3]> = decoded
        .materials
        .iter()
        .enumerate()
        .filter(|(_, m)| stem_is(m, "cf_chenghou_sign_2uv"))
        .flat_map(|(index, _)| {
            decoded
                .submeshes
                .iter()
                .filter(move |s| s.material == Some(index))
        })
        .flat_map(|s| &s.vita_vertex_colour1)
        .map(|&[r, g, b, _]| [r, g, b])
        .collect();
    let drawn: std::collections::BTreeSet<[u8; 3]> = model
        .vertices
        .iter()
        .filter(|v| {
            (slots::material_index(v.slots) as usize)
                .checked_sub(1)
                .is_some_and(|i| {
                    matches!(
                        model.materials[i].surface,
                        Surface::CapScroll {
                            weight: GlowWeight::VertexColour,
                            ..
                        }
                    )
                })
        })
        .map(|v| [0, 1, 2].map(|c| (v.colour[c] * 255.0).round() as u8))
        .collect();
    assert_eq!(authored.len(), 3, "{authored:?}");
    assert_eq!(drawn, authored);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn ubermalls_waterfall_moves_its_three_pictures_at_their_authored_rates() {
    let entry = "data/art/published/DLC1/environments/Ubermall/track.rcsmodel";
    let Some((model, decoded)) = build_from(DLC1, entry) else {
        return;
    };
    check_families(
        DLC1,
        entry,
        &[Family {
            stem: "mr_waterfall",
            law: |p| {
                let u = p("Diffuse_U_offest_per_second");
                ([u, p("Diffuse_V_offest_per_second")], 1.0)
            },
        }],
    );
    let index = decoded
        .materials
        .iter()
        .position(|m| stem_is(m, "mr_waterfall"))
        .expect("Ubermall has one");
    let material = &decoded.materials[index];
    let read = |name: &str| {
        material
            .param(oag_rcs::rcsmaterial::name_hash(name))
            .expect("authors it")[0]
    };
    let want = Surface::Waterfall {
        emissive: [
            read("Emissive_U_offest_per_second1"),
            read("Emissive_V_offest_per_second1"),
        ],
        alpha: [
            read("Alpha_U_offest_per_second2"),
            read("Alpha_V_offest_per_second2"),
        ],
    };
    let carried = model
        .vertices
        .iter()
        .filter(|v| {
            (slots::material_index(v.slots) as usize)
                .checked_sub(1)
                .is_some_and(|i| model.materials[i].surface == want)
        })
        .count();
    let drawn: usize = decoded
        .submeshes
        .iter()
        .filter(|s| s.material == Some(index))
        .map(|s| s.positions.len())
        .sum();
    assert!(
        carried >= drawn && drawn > 0,
        "{carried} of {drawn} carry {want:?}"
    );
    for submesh in decoded
        .submeshes
        .iter()
        .filter(|s| s.material == Some(index))
    {
        assert_eq!(submesh.uv4_texcoords.len(), submesh.positions.len());
        assert_eq!(submesh.packed_texcoords.len(), submesh.positions.len());
    }
}

/// Chenghou's two-pair sign carries `NOVAColor` light: the colour lane keeps it, and each
/// triangle's one `VertexColour1` rides the flat specular lane.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_two_pair_sign_with_nova_light_keeps_it_and_packs_its_tint() {
    let Some((model, decoded)) = build_from(
        DLC1,
        "data/art/published/DLC1/environments/Chenghou_Project/track.rcsmodel",
    ) else {
        return;
    };
    let index = decoded
        .materials
        .iter()
        .position(|m| stem_is(m, "cf_chenghou_sign_2uv"))
        .expect("Chenghou has one");
    let authored: std::collections::BTreeSet<u32> = decoded
        .submeshes
        .iter()
        .filter(|s| s.material == Some(index) && !s.colours.is_empty())
        .flat_map(|s| &s.vita_vertex_colour1)
        .map(|&[r, g, b, _]| u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
        .collect();
    let tinted = |v: &&oag_mesh::mesh::GpuVertex| {
        v.sun_mask >= 2.0
            && (slots::material_index(v.slots) as usize)
                .checked_sub(1)
                .is_some_and(|i| {
                    matches!(
                        model.materials[i].surface,
                        Surface::CapScroll {
                            weight: GlowWeight::VertexColour,
                            ..
                        }
                    )
                })
    };
    let packed: std::collections::BTreeSet<u32> = model
        .vertices
        .iter()
        .filter(tinted)
        .map(|v| v.specular_exponent as u32)
        .collect();
    assert_eq!(authored.len(), 1, "one colour, so a flat lane is exact");
    assert_eq!(packed, authored);
    let light: std::collections::BTreeSet<u32> = model
        .vertices
        .iter()
        .filter(tinted)
        .map(|v| v.colour[2].to_bits())
        .collect();
    assert!(light.len() > 1, "the baked light varies: {}", light.len());
}

/// Vineta K's light blocks: `emissivetx` at the second pair, offset by `loops_per_sec1 * time1`
/// and tinted by `GlowTint`, weighed by the diffuse alpha. The clock is authored, so it does not
/// move. The base package's reversed track authors a fraction of a tile, the only offset that
/// shows (`docs/formats/2048-material-params.md`, "The offset light blocks").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn vineta_ks_light_blocks_add_their_tinted_glow_at_the_authored_offset() {
    let entry = "data/art/published/DLC1/environments/Vineta_K/track_reversed.rcsmodel";
    let Some((model, decoded)) = build_from(ARCHIVE, entry) else {
        return;
    };
    let index = decoded
        .materials
        .iter()
        .position(|m| stem_is(m, "2uv_offset_lights"))
        .expect("Vineta K has them");
    let material = &decoded.materials[index];
    let read = |name: &str| {
        material
            .param(oag_rcs::rcsmaterial::name_hash(name))
            .expect("authors it")
    };
    let offset = read("loops_per_sec1")[0] * read("time1")[0];
    assert!(
        offset.fract().abs() > 0.1,
        "{offset}: a whole tile shows nothing"
    );
    let tint = read("GlowTint");
    let want = Surface::CapScroll {
        rate: [0.0, 0.0],
        weight: GlowWeight::DiffuseAlpha,
        tint: [tint[0], tint[1], tint[2]],
    };
    let submeshes = || {
        decoded
            .submeshes
            .iter()
            .filter(|s| s.material == Some(index))
    };
    let second: std::collections::HashSet<[u32; 2]> = submeshes()
        .flat_map(|s| &s.packed_texcoords)
        .map(|p| [p[2], p[3] + offset].map(f32::to_bits))
        .collect();
    let drawn: usize = submeshes().map(|s| s.positions.len()).sum();
    let carried = model
        .vertices
        .iter()
        .filter(|v| {
            (slots::material_index(v.slots) as usize)
                .checked_sub(1)
                .is_some_and(|i| model.materials[i].surface == want)
                && second.contains(&v.texcoord2.map(f32::to_bits))
        })
        .count();
    assert!(
        drawn > 1000 && carried >= drawn,
        "{carried} of {drawn} carry {want:?}"
    );
}

/// Chenghou's one-pair sign: `fog(VertexColour1 * T1^2)`, no light term, on a `NOVAColor`
/// submesh too (`docs/formats/2048-material-params.md`, "The one-pair sign").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn chenghous_one_pair_sign_is_unlit_and_tinted_by_its_vertex_colour() {
    let Some((model, decoded)) = build_from(
        DLC1,
        "data/art/published/DLC1/environments/Chenghou_Project/track.rcsmodel",
    ) else {
        return;
    };
    let index = decoded
        .materials
        .iter()
        .position(|m| stem_is(m, "cf_chenghou_sign"))
        .expect("Chenghou has one");
    let submeshes = || {
        decoded
            .submeshes
            .iter()
            .filter(|s| s.material == Some(index))
    };
    assert!(
        submeshes().any(|s| !s.colours.is_empty()),
        "the sign carries NOVAColor, which its programs ignore"
    );
    let authored: std::collections::BTreeSet<[u8; 3]> = submeshes()
        .flat_map(|s| &s.vita_vertex_colour1)
        .map(|&[r, g, b, _]| [r, g, b])
        .collect();
    let drawn_vertices: usize = submeshes().map(|s| s.positions.len()).sum();
    let carried: Vec<_> = model
        .vertices
        .iter()
        .filter(|v| {
            (slots::material_index(v.slots) as usize)
                .checked_sub(1)
                .is_some_and(|i| {
                    matches!(
                        model.materials[i].surface,
                        Surface::VitaTintedEmissive {
                            per_vertex: true,
                            ..
                        }
                    )
                })
        })
        .collect();
    assert!(
        drawn_vertices > 0 && carried.len() >= drawn_vertices,
        "{} of {drawn_vertices}",
        carried.len()
    );
    assert!(
        carried.iter().all(|v| v.sun_mask < 2.0),
        "no baked light: the colour lane is the tint"
    );
    let looks: Vec<_> = all_draws(&model)
        .filter(|d| {
            d.look.vertices.clone().any(|i| {
                carried
                    .iter()
                    .any(|v| std::ptr::eq(*v, &model.vertices[i as usize]))
            })
        })
        .map(|d| model.looks[usize::from(d.look.index) - 1].lighting)
        .collect();
    assert!(
        !looks.is_empty() && looks.iter().all(|l| *l == Lighting::UNLIT),
        "no ambient, no sun: {looks:?}"
    );
    let tints: std::collections::BTreeSet<[u8; 3]> = carried
        .iter()
        .map(|v| [0, 1, 2].map(|c| (v.colour[c] * 255.0).round() as u8))
        .collect();
    assert_eq!(tints, authored);
    assert_ne!(
        authored,
        [[255; 3]].into(),
        "a white tint would prove nothing"
    );
}

/// The DLC copy of Vineta K's falls taps its foam and spray at HD's two rates, on the pictures its
/// own programs sample.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_dlc_vineta_k_falls_move_at_their_own_rates() {
    let Some((model, decoded)) = build_from(
        DLC1,
        "data/art/published/DLC1/environments/Vineta_K/track.rcsmodel",
    ) else {
        return;
    };
    let want = Surface::TwoScroll {
        first: [0.0, 1.0],
        second: [0.0, 0.45166],
        sum: false,
    };
    let falls = decoded
        .materials
        .iter()
        .position(|m| stem_is(m, "cf_waterfall"))
        .expect("the falls are on the circuit");
    let drawn: usize = decoded
        .submeshes
        .iter()
        .filter(|s| s.material == Some(falls))
        .map(|s| s.positions.len())
        .sum();
    let mut carried = 0;
    for draw in model
        .draws
        .iter()
        .chain(&model.alpha_tested_draws)
        .chain(&model.transparent_draws)
    {
        let vertex = &model.vertices[model.indices[draw.range.start as usize] as usize];
        let entry = slots::material_index(vertex.slots)
            .checked_sub(1)
            .and_then(|i| model.materials.get(i as usize));
        if entry.is_none_or(|e| e.surface != want) {
            continue;
        }
        let label = |maps: &[Option<std::sync::Arc<oag_mesh::mesh::ModelTexture>>]| {
            draw.texture
                .and_then(|t| maps.get(t)?.as_ref().map(|t| t.label.clone()))
                .unwrap_or_default()
        };
        assert!(label(&model.textures).contains("and_waterfoam_blend"));
        assert!(label(&model.pad_masks).contains("martin_waterfallspray_alphablend"));
        carried += draw.look.vertices.len();
    }
    assert!(
        drawn > 0 && carried >= drawn,
        "{carried} of {drawn} vertices"
    );
}

/// An uploader that keeps each texture's channel peaks in place of its texels, the way a race
/// load hands every picture to the GPU as it is decoded.
struct Peaks;

impl oag_mesh::mesh::texture_offer::TextureUploader for Peaks {
    fn upload(&mut self, mut texture: ModelTexture) -> ModelTexture {
        let Some(rgba) = texture.to_rgba() else {
            return texture;
        };
        let peak: [u8; 3] = rgba.as_chunks::<4>().0.iter().fold([0; 3], |m, p| {
            [m[0].max(p[0]), m[1].max(p[1]), m[2].max(p[2])]
        });
        texture.texels = Texels::Uploaded {
            handle: UploadedTexture::new(peak),
            gpu_bytes: 0,
            block_compressed: false,
            dropped_levels: 0,
        };
        texture
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The tinted streaks bind their picture times `GlowTint`: in 2048's squared store the baked
/// byte is the raw one times `sqrt(tint)`, so no channel can pass `255 sqrt(tint)`.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn anulphas_tinted_streaks_bind_their_picture_times_glow_tint() {
    let entry = "data/art/published/DLC1/environments/Anulpha_Pass/track.rcsmodel";
    oag_mesh::mesh::texture_offer::install(Box::new(Peaks));
    let built = build_from(DLC1, entry);
    oag_mesh::mesh::texture_offer::remove();
    let Some((model, decoded)) = built else {
        return;
    };
    let tints: Vec<[f32; 3]> = decoded
        .materials
        .iter()
        .filter(|m| {
            stem_is(m, "cf_uvanim_emssive_glowtint")
                || stem_is(m, "cf_uvanim_emssive_glowtint_alpha")
        })
        .filter_map(|m| m.param(oag_rcs::rcsmaterial::name_hash("GlowTint")))
        .map(|v| [v[0], v[1], v[2]])
        .filter(|t| *t != [1.0; 3])
        .collect();
    assert!(!tints.is_empty(), "Anulpha Pass authors tinted streaks");
    let peaks: Vec<[u8; 3]> = model
        .textures
        .iter()
        .flatten()
        .filter(|t| t.label.starts_with("picture tint "))
        .map(|t| match &t.texels {
            Texels::Uploaded { handle, .. } => *handle.get::<[u8; 3]>().expect("ours"),
            _ => panic!("{} was not handed to the uploader", t.label),
        })
        .collect();
    assert!(!peaks.is_empty(), "no draw binds a tinted picture");
    for peak in peaks {
        assert!(
            tints.iter().any(|t| peak
                .iter()
                .zip(t)
                .all(|(&c, t)| f32::from(c) <= 255.0 * t.max(0.0).sqrt() + 1.0)),
            "{peak:?} passes every authored tint {tints:?}"
        );
    }
}
