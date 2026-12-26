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
//! light from the other colour set.

use crate::archive_cache;
use oag_mesh_render::mesh_render::encode::{Program, row};

use std::collections::BTreeSet;

use oag_mesh::mesh::{self, slots};

const TRACK: &str = "/data/environments/tech_de_ra/track.vex";

fn build() -> Option<(mesh::Model, mesh::rcs::Report)> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let spec = format!("{}:PS3_GAME/USRDIR/DATA00.PSARC", image.display());
    let data = archive_cache::read(&spec, TRACK)?;
    let geometry = mesh::rcs::sibling_geometry(&spec, TRACK, &data)?;
    Some(
        mesh::rcs::build_scene(
            TRACK,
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
    let Some((model, report)) = build() else {
        return;
    };
    assert!(
        report.rock_blend_bound > 0 && report.rock_blend_unread == 0,
        "{} bound, {} unread",
        report.rock_blend_bound,
        report.rock_blend_unread
    );
    let label = |slots: &mesh::TextureSlots, slot: usize| {
        slots
            .get(slot)
            .and_then(Option::as_ref)
            .map(|t| t.label.to_ascii_lowercase())
    };
    let (mut blend, mut floor) = (BTreeSet::new(), BTreeSet::new());
    let (mut weights, mut floor_tints) = (Vec::new(), BTreeSet::new());
    let (mut floor_light, mut floor_own) = (false, false);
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
                // The weight is not a light: these chunks carry no vertex light at all.
                assert_eq!(
                    v.colour[..3],
                    [0.0; 3],
                    "slot {slot}: the weight drawn as baked light"
                );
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
