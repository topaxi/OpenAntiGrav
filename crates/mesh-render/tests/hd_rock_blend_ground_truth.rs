//! Wipeout HD's Tech De Ra rock, from the material record to the vertex.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. Run with `just test-data`, or only this file:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh-render --run-ignored all \
//!     -E 'test(/^hd_rock_blend_ground_truth::/)'
//! ```
//!
//! The programs are on `docs/formats/rcsmaterial.md`, "Tech De Ra's rock is a vertex-weighted
//! blend": `tech_de_ra_rocks` mixes a sand and a rock picture by `VertexColour1.x`, and
//! `tech_de_ra_rock_floor` multiplies its picture by `VertexColour1.rgb` and takes its baked
//! light from the other colour set. The same pass holds the circuit's clouds, heat haze and
//! `lambert_spec` family (same page, "Tech De Ra's clouds are an overlay" and the two after it).

use crate::archive_cache;
use oag_mesh_render::mesh_render::encode::{Emissive, Program, row};

use std::collections::BTreeSet;

use oag_mesh::mesh::{self, slots};

fn build(track: &str) -> Option<(mesh::Model, mesh::rcs::Report)> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let spec = format!("{}:PS3_GAME/USRDIR/DATA00.PSARC", image.display());
    let data = archive_cache::read(&spec, track)?;
    let geometry = mesh::rcs::sibling_geometry(&spec, track, &data)?;
    Some(
        mesh::rcs::build_scene(
            track,
            &data,
            &geometry,
            &mut |name| archive_cache::read(&spec, name),
            oag_display::scene_store::SceneStore::default(),
        )
        .expect("the scene builds"),
    )
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn tech_de_ras_rock_is_a_weighted_blend_and_its_floor_is_tinted() {
    let forward = "/data/environments/tech_de_ra/track.vex";
    check(forward, Some(&BTreeSet::from([343])));
    check("/data/environments/tech_de_ra/track_reversed.vex", None);
}

fn label(slots: &mesh::TextureSlots, slot: usize) -> Option<String> {
    slots
        .get(slot)
        .and_then(Option::as_ref)
        .map(|t| t.label.to_ascii_lowercase())
}

/// Each `(slot, row, specular exponent)` drawn by `program`.
fn drawn(model: &mesh::Model, program: Program) -> Vec<(usize, Emissive, f32)> {
    [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ]
    .into_iter()
    .flatten()
    .filter_map(|draw| {
        let v = &model.vertices[*model.indices.get(draw.range.start as usize)? as usize];
        let index = (slots::material_index(v.slots) as usize).checked_sub(1)?;
        let row = row(&model.materials[index]);
        (row.program[0] == program.lane()).then_some((draw.texture?, row, v.specular_exponent))
    })
    .collect()
}

fn close(got: &[f32], want: &[f32]) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4)
}

/// `tech_de_ra_cloud_effect` binds both clouds and its mask with the record's tint and rates, and
/// the two `emissive_alpha_heathaze_*` materials their noise as a shift, never as a second picture.
/// Dropping either family from `rcs::layered_ground` fails this.
fn clouds_and_haze(model: &mesh::Model, report: &mesh::rcs::Report) {
    assert_eq!(report.layered_ground_unread, 0, "{}", report.describe());
    let clouds = drawn(model, Program::CloudOverlay);
    assert!(!clouds.is_empty(), "no cloud overlay");
    for (slot, row, _) in clouds {
        assert!(close(&row.tint, &[0.511, 0.366_105, 0.220_241]), "{row:?}");
        assert!(
            close(
                &[row.scale, row.program[1], row.offset],
                &[0.05, 0.02, 0.06]
            ),
            "{row:?}"
        );
        for (what, slots) in [
            ("cloud_01", &model.textures),
            ("cloud_02", &model.pad_masks),
            ("cloud_mask_02", &model.lightmaps),
        ] {
            let bound = label(slots, slot).unwrap_or_default();
            assert!(bound.contains(what), "slot {slot}: {bound} for {what}");
        }
    }
    let hazes = drawn(model, Program::HeatHaze);
    for (what, gain, values) in [
        ("rocks_01_matte", 1.4, [0.5, 2.0, 0.46]),
        ("rocks_01_matte", 1.45636, [0.15, 2.5, 0.3]),
        ("palms_alpha", 1.0, [1.0, 1.1, 0.85]),
    ] {
        assert!(
            hazes.iter().any(|(slot, row, _)| {
                close(&row.tint, &[gain; 3])
                    && close(&[row.offset, row.scale, row.program[1]], &values)
                    && label(&model.textures, *slot).is_some_and(|l| l.contains(what))
                    && label(&model.pad_masks, *slot).is_some_and(|l| l.contains("fractal_noise"))
            }),
            "no {what} haze at gain {gain}"
        );
    }
}

/// `lambert_spec_mult` and its reflecting siblings take the record's specular colour and exponent,
/// and the rail towers their own picture, not the emissive map listed before it. Dropping
/// `rcs::spec_mult`, its exponents or its picture fails this.
fn spec_family(model: &mesh::Model, report: &mesh::rcs::Report) {
    // The 24 coloured `lambert_spec_mult` slots, the three reflecting and the four glowing ones.
    assert_eq!(
        (report.spec_mult_bound, report.spec_mult_unread),
        (31, 0),
        "bound, unread"
    );
    let family = drawn(model, Program::SpecMult);
    assert!(
        family
            .iter()
            .any(|(_, row, exponent)| close(&row.tint, &[0.12074; 3]) && *exponent == 100.0),
        "no pipe at 0.12074 and 100"
    );
    let pistons: Vec<_> = family
        .iter()
        .filter(|(_, row, _)| row.offset == 0.5)
        .collect();
    assert!(!pistons.is_empty(), "no reflecting piston");
    assert!(
        pistons
            .iter()
            .all(|(.., exponent)| [50.0, 60.0].contains(exponent)),
        "{pistons:?}"
    );
    let towers: Vec<_> = family
        .iter()
        .filter(|(_, row, _)| row.scale > 0.0)
        .collect();
    assert!(!towers.is_empty(), "no emissive tower");
    for (slot, row, exponent) in towers {
        assert!(
            close(&row.tint, &[1.0; 3]) && close(&[row.offset, row.scale], &[1.0, 1.0]),
            "{row:?}"
        );
        assert_eq!(*exponent, 100.0, "slot {slot}");
        let picture = label(&model.textures, *slot).unwrap_or_default();
        let glow = label(&model.pad_masks, *slot).unwrap_or_default();
        assert!(picture.contains("colour_spec"), "slot {slot}: {picture}");
        assert!(glow.contains("emissive"), "slot {slot}: {glow}");
    }
}

/// The claims over one direction; `vertex_lit_slots` pins the forward circuit's slot numbers.
fn check(track: &str, vertex_lit_slots: Option<&BTreeSet<usize>>) {
    let Some((model, report)) = build(track) else {
        return;
    };
    assert!(
        report.rock_blend_bound > 0 && report.rock_blend_unread == 0,
        "{} bound, {} unread",
        report.rock_blend_bound,
        report.rock_blend_unread
    );
    clouds_and_haze(&model, &report);
    spec_family(&model, &report);
    let (mut blend, mut floor) = (BTreeSet::new(), BTreeSet::new());
    let (mut weights, mut floor_tints) = (Vec::new(), BTreeSet::new());
    let (mut floor_light, mut floor_own) = (false, false);
    let (mut vertex_lit, mut weight_as_light) = (BTreeSet::new(), true);
    for draw in &model.draws {
        let Some(slot) = draw.texture else { continue };
        for &i in &model.indices[draw.range.start as usize..draw.range.end as usize] {
            let v = &model.vertices[i as usize];
            let index = slots::material_index(v.slots) as usize;
            if index == 0 {
                continue;
            }
            let entry = row(&model.materials[index - 1]);
            if entry.program[0] != Program::RockBlend.lane() {
                continue;
            }
            assert_eq!(entry.scale < 0.5, entry.offset > 0.0, "slot {slot}");
            if entry.scale < 0.5 {
                blend.insert((slot, index - 1));
                weights.push(v.texcoord2[0]);
                // The weight is not a light: a lightmapped chunk carries no vertex light, and a
                // vertex-lit one its own baked light, not the grey weight.
                if v.colour[..3] != [0.0; 3] {
                    vertex_lit.insert(slot);
                    weight_as_light &= v.colour[..3] == [v.texcoord2[0]; 3];
                }
                assert_ne!(v.tangent, 0, "slot {slot}: a rock vertex with no tangent");
            } else {
                floor.insert((slot, index - 1));
                floor_light |= v.colour[..3] != [0.0; 3];
                // The baked light is not the tint: that would be the first colour set.
                floor_own |= v.colour[..2] != v.texcoord2;
                floor_tints.insert(v.texcoord2.map(f32::to_bits));
            }
        }
    }
    // The range with no lightmap (slot 343 forward) takes its baked light from the other colour set.
    assert!(!vertex_lit.is_empty(), "{track}: no vertex-lit rock");
    if let Some(slots) = vertex_lit_slots {
        assert_eq!(&vertex_lit, slots, "vertex-lit rock slots");
    }
    assert!(!weight_as_light, "the weight drawn as baked light");
    assert!(
        !blend.is_empty() && !floor.is_empty(),
        "{blend:?} {floor:?}"
    );
    assert!(
        weights.iter().any(|w| *w < 0.2) && weights.iter().any(|w| *w > 0.8),
        "the weight does not reach the vertices"
    );
    assert!(
        floor_light && floor_own,
        "the floor's baked light is missing"
    );
    assert!(floor_tints.len() > 1, "the floor's tint does not vary");
    for &(slot, first) in &blend {
        let [lead, rock, specular] = [0, 1, 2].map(|i| row(&model.materials[first + i]));
        assert!(
            (lead.tint[0] - 0.70586).abs() < 1e-4,
            "sand {:?}",
            lead.tint
        );
        assert!(
            (lead.offset - 30.0).abs() < 1e-4,
            "exponent {}",
            lead.offset
        );
        assert!(
            (rock.tint[0] - 0.88542).abs() < 1e-4,
            "rock {:?}",
            rock.tint
        );
        assert!((specular.tint[0] - 2.0).abs() < 1e-4, "{:?}", specular.tint);
        for (what, slots) in [
            ("sand", &model.textures),
            ("normal", &model.pad_masks),
            ("rock", &model.fifth_maps),
        ] {
            assert!(label(slots, slot).is_some(), "slot {slot}: no {what}");
        }
    }
    // Each floor material authors its own tint.
    let tints: BTreeSet<[u32; 3]> = floor
        .iter()
        .map(|&(_, first)| row(&model.materials[first]).tint.map(f32::to_bits))
        .collect();
    let authored: BTreeSet<[u32; 3]> = [[0.5734, 0.699, 0.46833], [0.63468; 3], [1.0; 3]]
        .map(|t: [f32; 3]| t.map(f32::to_bits))
        .into();
    let near = |a: &[u32; 3], b: &[u32; 3]| {
        (0..3).all(|c| (f32::from_bits(a[c]) - f32::from_bits(b[c])).abs() < 1e-4)
    };
    assert!(
        authored.iter().all(|a| tints.iter().any(|t| near(a, t))) && tints.len() == 3,
        "floor tints {:?}",
        tints
            .iter()
            .map(|t| t.map(f32::from_bits))
            .collect::<Vec<_>>()
    );
}
