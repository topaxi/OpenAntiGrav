//! What the circuits' road and glass read off the disc, from the material record to the vertex
//! (`hd-track-surface`, 2026-10-21).
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//! Run with `just test-data`, or only this file:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh --run-ignored all \
//!     -E 'test(/^hd_track_surface_ground_truth::/)'
//! ```
//!
//! The laws are on `docs/formats/rcsmaterial.md`, "The track's road and the lightmapped glass".

use crate::archive_cache;

use oag_mesh::mesh::{self, slots};

fn build(archive: &str, path: &str) -> Option<mesh::Model> {
    let image = oag_testdata::image("hdfury-ps3-eu-dec.iso")?;
    let spec = format!("{}:PS3_GAME/USRDIR/{archive}", image.display());
    let data = archive_cache::read(&spec, path)?;
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data)?;
    Some(
        mesh::rcs::build_scene(
            path,
            &data,
            &geometry,
            &mut |name| archive_cache::read(&spec, name),
            oag_display::scene_store::SceneStore::default(),
        )
        .map(crate::lowered::pair)
        .expect("the scene builds")
        .0,
    )
}

/// Tech de Ra's glass has two live fragment programs (`0x76fac0`, the vertex-colour light, and
/// `0x7704c0`, the baked atlas's): the second declares `lightmap` beside the grid, the ramp and the
/// probe, and used to draw as an ordinary lightmapped surface with the ramp as its picture (a blown
/// white stripe). It is the same combine, with the grid bound third.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn tech_de_ras_lightmapped_glass_is_the_sheen_with_its_grid_bound_third() {
    let Some(model) = build("DATA00.PSARC", "/data/environments/tech_de_ra/track.vex") else {
        return;
    };
    let lightmapped: Vec<usize> = model
        .material_slots
        .iter()
        .enumerate()
        .filter(|(_, w)| {
            **w & slots::FACING_RAMP_SHEEN != 0 && **w & slots::SECOND_IS_LIGHTMAP != 0
        })
        .map(|(slot, _)| slot)
        .collect();
    assert!(
        !lightmapped.is_empty(),
        "no glass material is the lightmapped variant of the sheen"
    );
    for slot in &lightmapped {
        assert!(
            model.pad_masks.get(*slot).is_some_and(Option::is_some),
            "slot {slot}: the sheen's grid is not bound third"
        );
    }
    let unlit_by_atlas = model
        .material_slots
        .iter()
        .filter(|w| **w & slots::FACING_RAMP_SHEEN != 0 && **w & slots::SECOND_IS_LIGHTMAP == 0)
        .count();
    assert!(
        unlit_by_atlas > 0,
        "the variant with no atlas (slots 436, 449, 463) stopped being a sheen"
    );
}

/// Every glass-sheen slot carries the block's own `c` (`ADD H4.xyz, H2, {0x512f8e65}`, 0.26562 on
/// `etched_glass_tech`) as its glow entry's `offset`. Tech de Ra's road (slot 449, with 436 and 463)
/// ran with `c = 0` until 2026-10-21: `emissive` claimed the slot as an additive glow (the program's
/// unit 1 accumulates, but that unit is the reflection probe inside the sheen's own combine) and
/// `glass_sheen::bias` leaves a slot that already has an entry alone. Checked on every circuit the
/// census names (`hd_glass_sheen_census`): Talon's Junction, Tech de Ra, Modesto Heights, The Amphiseum.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn every_glass_sheen_slot_carries_its_c_and_reflection_weight() {
    // Each material's own `0x512f8e65`, read off its record: Modesto Heights' `etched_glass`
    // authors 0, The Amphiseum's `etched_glass_amph` 0.22916. All nine author weight 1
    // (`0x5e5b1937`), and only The Amphiseum's program leaves the reflection ungated by the grid.
    for (track, c, gated) in [
        ("/data/environments/talons_junction/track.vex", 0.26562, 1.0),
        ("/data/environments/tech_de_ra/track.vex", 0.26562, 1.0),
        ("/data/environments/modesto_heights/track.vex", 0.0, 1.0),
        ("/data/environments/amphiseum/track.vex", 0.22916, 0.0),
    ] {
        let Some(model) = build("DATA00.PSARC", track) else {
            return;
        };
        let sheen: Vec<usize> = model
            .material_slots
            .iter()
            .enumerate()
            .filter(|(_, w)| **w & slots::FACING_RAMP_SHEEN != 0)
            .map(|(slot, _)| slot)
            .collect();
        assert!(!sheen.is_empty(), "{track}: no glass-sheen slot");
        for slot in sheen {
            let word = model.material_slots[slot];
            let index = slots::material_index(word) as usize;
            assert!(
                index > 0,
                "{track} slot {slot}: no glow entry carries its c"
            );
            let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[index - 1]);
            assert!(
                (entry.offset - c).abs() < 1e-4 && entry.tint == [1.0, gated, 0.0],
                "{track} slot {slot}: entry {entry:?} is not the sheen's c ({c}) with weight 1, \
                 gate {gated}"
            );
            assert!(
                word & slots::ADD_SECOND == 0,
                "{track} slot {slot}: the sheen is still claimed as an additive glow"
            );
        }
    }
}

/// A circuit's road and walls read a tangent-space normal map on unit 1 (`ds_floor_n_rh`,
/// `ds_wall_n`) whose frame the vertex program derives from the chunk's `tangent` attribute. They
/// are world-pass chunks, which passed no tangent to the vertex until this lane.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn modesto_heights_road_carries_its_authored_tangent() {
    let Some(model) = build(
        "DATA00.PSARC",
        "/data/environments/modesto_heights/track.vex",
    ) else {
        return;
    };
    assert!(
        model.material_tangent.iter().any(|marked| marked.carried()),
        "no circuit material reads a normal map"
    );
    let with_tangent = model.vertices.iter().filter(|v| v.tangent != 0).count();
    assert!(
        with_tangent > 10_000,
        "only {with_tangent} vertices carry a tangent: the road's chunks are not read for one"
    );
}

/// The two-picture surfaces under the glass floors (`docs/formats/rcsmaterial.md`, "What shows
/// through the glass floors"): Talon's cloud plate keeps its second coordinate set for the mask,
/// its traffic binds its headlights and specular map, and The Amphiseum's grass has its smoke map bound third.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_surfaces_under_the_glass_floors_carry_their_own_law() {
    use oag_mesh::mesh::material::Surface;
    let surfaces = |model: &mesh::Model, slot: usize| {
        let word = model.material_slots[slot];
        let index = slots::material_index(word) as usize;
        assert!(index > 0, "slot {slot}: no entry");
        model.materials[index - 1].surface
    };
    let Some(talons) = build(
        "DATA00.PSARC",
        "/data/environments/talons_junction/track.vex",
    ) else {
        return;
    };
    for slot in [398, 437] {
        assert!(
            matches!(surfaces(&talons, slot), Surface::CloudPlate { rate, .. } if rate == 0.08),
            "Talon's slot {slot} is not the cloud plate"
        );
        let word = talons.material_slots[slot];
        let mask: Vec<[f32; 2]> = talons
            .vertices
            .iter()
            .filter(|v| v.slots == word)
            .map(|v| v.texcoord2)
            .collect();
        assert!(
            mask.iter().any(|uv| *uv != [0.0, 0.0]),
            "Talon's slot {slot}: the mask's coordinates are not routed"
        );
    }
    for (slot, intensity) in [(399, 0.3), (400, 1.0), (401, 0.647_86)] {
        assert!(
            matches!(
                surfaces(&talons, slot),
                Surface::Traffic { intensity: k, .. } if (k - intensity).abs() < 1e-4
            ),
            "Talon's slot {slot} is not the traffic at {intensity}"
        );
        assert!(
            talons.pad_masks.get(slot).is_some_and(Option::is_some)
                && talons.wave_maps.get(slot).is_some_and(Option::is_some),
            "Talon's slot {slot}: headlights third and specular map fourth"
        );
    }
    let Some(amphiseum) = build("DATA00.PSARC", "/data/environments/amphiseum/track.vex") else {
        return;
    };
    assert!(matches!(
        surfaces(&amphiseum, 96),
        Surface::GrassGround { .. }
    ));
    assert!(
        amphiseum.pad_masks.get(96).is_some_and(Option::is_some),
        "the grass's smoke map is not bound third"
    );
}
