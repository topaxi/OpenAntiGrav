//! A ship hull's own normal map no longer glows; a real circuit glow is
//! untouched.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! just test-data
//! # or only this file:
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh --run-ignored all \
//!     -E 'test(/^hd_hull_glow_role_ground_truth::/)'
//! ```
//!
//! # What this pins
//!
//! `mesh::rcs::emissive::emissive` used to treat any material whose fragment
//! program structurally accumulates unit 1 (`Program::accumulates(1)`) as a
//! glow, whatever texture `Pick::aux` actually loaded there. On a ship hull
//! that texture is routinely the ship's own normal map -
//! `docs/rendering/hd-ship-materials.md`, Finding 1 - and adding a raw,
//! blue-dominant tangent-space normal at full weight is what gave `feisar_c1`
//! its blue-purple cast. Fixed by reading the role of the sampler `Pick::aux`
//! actually resolved to, refusing the accumulate only where that role is a
//! disc-measured normal or specular map.
//!
//! Two things have to hold at once, on the *same* hull and the *same*
//! circuits, or the fix either does nothing or repeats the regression two
//! earlier attempts hit (`hd-ship-materials.md`, "two fixes tried and both
//! failed"):
//!
//! 1. **The hull's own normal-map accumulate is gone.**
//!    `diffuse_with_specular_from_alpha_n_vcol` no longer carries
//!    `ADD_SECOND`, and the load report counts the refusal.
//! 2. **A material this project cannot settle a role for is left exactly as
//!    it drew before.** `carbonfibre`'s own second texture is a plain diffuse
//!    (`carbon.gtf`), not a normal map - `CLAUDE.md`'s rule against inventing
//!    a role from a name means this one is *not* touched, and the load report
//!    counts it as unresolved rather than silently dropping it too.
//! 3. **A real, working circuit glow still glows.** `scroller_glow_v3`,
//!    `tunnel_fx_noalpha` and `mageffect08` are three of the ten families the
//!    first (`aux_traced`) attempt regressed; all three still carry
//!    `ADD_SECOND` on Talon's Junction after this fix.

use crate::archive_cache;
use oag_mesh_render::mesh_render::encode::Program;

use std::path::{Path, PathBuf};

use oag_mesh::mesh;

/// The decrypted PS3 image.
const PS3_IMAGE: &str = "hdfury-ps3-eu-dec.iso";

fn image() -> Option<PathBuf> {
    oag_testdata::image(PS3_IMAGE)
}

fn build_ship(image: &Path, archive: &str, path: &str) -> Option<(mesh::Model, mesh::rcs::Report)> {
    let spec = format!("{}:PS3_GAME/USRDIR/{archive}", image.display());
    let data = archive_cache::read(&spec, path)?;
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data)?;
    mesh::rcs::build(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
        |c| c.mesh,
    )
    .ok()
}

fn build_circuit(
    image: &Path,
    archive: &str,
    path: &str,
) -> Option<(mesh::Model, oag_rcs::rcsmodel::Model, mesh::rcs::Report)> {
    let spec = format!("{}:PS3_GAME/USRDIR/{archive}", image.display());
    let data = archive_cache::read(&spec, path)?;
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data)?;
    let geometry_model = oag_rcs::rcsmodel::Model::parse(&geometry).ok()?;
    let (model, report) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
    )
    .ok()?;
    Some((model, geometry_model, report))
}

/// Which material slots of `geometry_model` carry `ADD_SECOND` in `model`,
/// keyed by the material's own leaf file name (several slots can share a
/// name across different chunks of the same shader).
fn add_second_families(
    model: &mesh::Model,
    geometry_model: &oag_rcs::rcsmodel::Model,
) -> std::collections::BTreeSet<String> {
    model
        .material_slots
        .iter()
        .enumerate()
        .filter(|(_, packed)| **packed & mesh::slots::ADD_SECOND != 0)
        .filter_map(|(slot, _)| geometry_model.materials.get(slot))
        .map(|m| {
            m.name
                .rsplit('/')
                .next()
                .unwrap_or(&m.name)
                .trim_end_matches(".rcsmaterial")
                .to_string()
        })
        .collect()
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_ship_hulls_own_normal_map_no_longer_glows_but_an_unsettled_role_still_does() {
    let Some(image) = image() else { return };
    let Some((model, report)) =
        build_ship(&image, "DATA06.PSARC", "/data/ships/feisar_c1/ship.vex")
    else {
        panic!("feisar_c1 should build");
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA06.PSARC", image.display());
    let path = "/data/ships/feisar_c1/ship.vex";
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let geometry_model = oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");

    let families = add_second_families(&model, &geometry_model);
    println!("feisar_c1 ADD_SECOND families: {families:?}");
    println!(
        "feisar_c1: {} excluded as a known normal/specular map, {} left unresolved (kept as before)",
        report.emissive_surface_map_excluded, report.emissive_role_unresolved
    );

    assert!(
        !families.contains("diffuse_with_specular_from_alpha_n_vcol"),
        "feisar_c1's hull paint still glows its own normal map: {families:?}"
    );
    assert!(
        report.emissive_surface_map_excluded > 0,
        "feisar_c1 should refuse at least one normal-map accumulate"
    );

    // carbonfibre's own second texture (`carbon.gtf`) is a plain diffuse, not
    // a normal map - this project has no disc-measured role for it, so
    // CLAUDE.md's rule against inventing one means it is left exactly as it
    // drew before this fix: still `ADD_SECOND`, still counted as unresolved
    // rather than silently dropped too.
    assert!(
        families.contains("carbonfibre"),
        "carbonfibre should be left on the pre-existing path: {families:?}"
    );
    assert!(
        report.emissive_role_unresolved > 0,
        "carbonfibre's own second texture has no settled role and should be counted, not guessed at"
    );
}

/// Detonator's hull paints its panels and body from the picture and the light, never from a
/// glow: `detonator_ship_dg_iridescent`'s second texture is `detonator_stripe.gtf`, a ramp its
/// program reads at one scalar, and `detonator_ship_rich_iridescent` has no second texture (the
/// ordinal fallback lands on its one picture). Both used to carry `ADD_SECOND`, which laid the
/// pale texture over the dark gunmetal paint (`detonator-talons-mines-ahead`, hull panels
/// `(109, 97, 98)` against the original's `(60, 44, 44)`).
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn detonators_hull_paints_no_glow_from_its_ramp_or_its_own_picture() {
    let Some(image) = image() else { return };
    let path = "/data/ships/detonator/ship.vex";
    let Some((model, report)) = build_ship(&image, "DATA00.PSARC", path) else {
        panic!("Detonator's hull should build");
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA00.PSARC", image.display());
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let geometry_model = oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");

    let families = add_second_families(&model, &geometry_model);
    println!("Detonator ADD_SECOND families: {families:?}");
    for family in [
        "detonator_ship_dg_iridescent",
        "detonator_ship_rich_iridescent",
    ] {
        assert!(
            !families.contains(family),
            "{family} still glows its second binding over its paint: {families:?}"
        );
    }
    assert!(
        report.emissive_lookup_excluded >= 2,
        "both materials should be refused as a ramp or as the picture itself, got {}",
        report.emissive_lookup_excluded
    );

    // The ramp is not dropped: `dg_iridescent` carries its overlay, `Colour` `0.10948`, and the
    // body (no ramp) carries none.
    let overlays: Vec<_> = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .into_iter()
        .filter(|entry| {
            (entry.rate - oag_mesh_render::mesh_render::encode::HULL_OVERLAY_RATE).abs()
                < f32::EPSILON
        })
        .collect();
    assert_eq!(overlays.len(), 1, "one overlay entry: {overlays:?}");
    assert!(
        (overlays[0].tint[0] - 0.10948).abs() < 1.0e-5,
        "the panel's own Colour: {overlays:?}"
    );
    assert_eq!(report.hull_overlay_bound, 1);
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn talons_junctions_real_glows_still_glow_after_the_role_fix() {
    let Some(image) = image() else { return };
    let Some((model, geometry_model, _report)) = build_circuit(
        &image,
        "DATA00.PSARC",
        "/data/environments/talons_junction/track.vex",
    ) else {
        panic!("Talon's Junction should build");
    };
    let families = add_second_families(&model, &geometry_model);
    println!("Talon's Junction ADD_SECOND families: {families:?}");

    // Three of the ten families the first (`aux_traced`) attempt regressed -
    // `docs/rendering/hd-ship-materials.md`, "two fixes tried and both
    // failed". `tunnel_fx_noalpha` is the one that would have been dropped by
    // resolving hardware unit 1 independently of `Pick::aux`: it declares its
    // *specular* map at unit 1 and its own emissive texture at unit 2, and
    // `Pick::aux` (no lightmap, an untraced alpha lane) resolves to the
    // emissive one.
    for family in ["scroller_glow_v3", "tunnel_fx_noalpha", "mageffect08"] {
        assert!(
            families.contains(family),
            "{family} should still glow on Talon's Junction: {families:?}"
        );
    }
    lightmapped_tunnel_slots_bind_their_window_lights_third(&model, &geometry_model);
}

/// A lightmapped `tunnel_fx_noalpha` slot (the lightmap holds the second binding) binds its
/// `EmissiveTexture` third and names a [`mesh::Program::LightmappedAdd`] entry. Slot 26 is
/// the right wall of every HD Detonator pair (`docs/rendering/hd-zone-recolour.md`, "Window lights
/// on a plain chunk").
fn lightmapped_tunnel_slots_bind_their_window_lights_third(
    model: &mesh::Model,
    geometry_model: &oag_rcs::rcsmodel::Model,
) {
    let mut bound = Vec::new();
    for (slot, material) in geometry_model.materials.iter().enumerate() {
        if !material.name.ends_with("/tunnel_fx_noalpha.rcsmaterial") {
            continue;
        }
        let word = model.material_slots[slot];
        if word & mesh::slots::SECOND_IS_LIGHTMAP == 0 {
            continue;
        }
        let entry = mesh::slots::material_index(word)
            .checked_sub(1)
            .and_then(|i| {
                model
                    .materials
                    .get(i as usize)
                    .map(oag_mesh_render::mesh_render::encode::row)
            });
        assert_eq!(
            entry.map(|e| e.program[0]),
            Some(Program::LightmappedAdd.lane()),
            "lightmapped tunnel slot {slot} names no window-light entry"
        );
        // `EmissiveTexture`, `0xb1f2a176`: each slot names its own picture under it.
        let emissive = material
            .samplers
            .iter()
            .find(|(hash, _)| *hash == 0xb1f2_a176)
            .and_then(|(_, path)| path.clone())
            .expect("a tunnel slot names its emissive");
        let third = model.pad_masks.get(slot).and_then(Option::as_ref);
        assert_eq!(
            third.map(|t| t.label.as_str()),
            Some(emissive.as_str()),
            "lightmapped tunnel slot {slot} does not bind its emissive third"
        );
        bound.push(slot);
    }
    println!("Talon's Junction lightmapped tunnel slots with window lights: {bound:?}");
    assert!(bound.contains(&26), "slot 26 is not among {bound:?}");
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn tech_de_ras_mountains_no_longer_glow_their_own_normal_map() {
    let Some(image) = image() else { return };
    let Some((model, geometry_model, report)) = build_circuit(
        &image,
        "DATA00.PSARC",
        "/data/environments/tech_de_ra/track.vex",
    ) else {
        panic!("Tech De Ra should build");
    };
    let families = add_second_families(&model, &geometry_model);
    println!("Tech De Ra ADD_SECOND families: {families:?}");
    println!(
        "Tech De Ra: {} excluded as a known normal/specular map, {} left unresolved (kept as before)",
        report.emissive_surface_map_excluded, report.emissive_role_unresolved
    );

    // The same Finding-1 shape on circuit scenery: `tech_de_ra_rocks`' slot
    // 343 - the 58-chunk mountain range - is the one rock slot with no
    // lightmap path, so `Pick::aux` landed on `rocks_01_normal_alpha.gtf` and
    // the mountains drew cyan/purple. The hash (`0x0cddca48`) binds that one
    // normal map and nothing else disc-wide - `emissive.rs`,
    // `CIRCUIT_SURFACE_MAP_SAMPLERS`.
    assert!(
        !families.contains("tech_de_ra_rocks"),
        "Tech De Ra's rocks still glow their own normal map: {families:?}"
    );
    assert!(
        report.emissive_surface_map_excluded > 0,
        "Tech De Ra should refuse at least one normal-map accumulate"
    );

    // A named glow on the same circuit is untouched: `EmissiveTexture` on
    // the rail's scrolling emissive.
    assert!(
        families.contains("lambert_spec_mult_emissive_scroll"),
        "lambert_spec_mult_emissive_scroll should still glow on Tech De Ra: {families:?}"
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn zone_1s_floor_and_pads_no_longer_glow_their_normal_maps() {
    let Some(image) = image() else { return };
    let Some((model, geometry_model, report)) = build_circuit(
        &image,
        "DATA00.PSARC",
        "/data/environments/zone_1/track.vex",
    ) else {
        panic!("Zone 1 should build");
    };
    let families = add_second_families(&model, &geometry_model);
    println!("Zone 1 ADD_SECOND families: {families:?}");

    // The Zone tracks ship no lightmaps, so every `Pick::aux` there is the
    // material's own entry 1 - `tracknormal.gtf` under the floor's
    // `tracktexture_with_normal` (a 1x1 black diffuse, the Zone look being
    // the unread Zone shader's) and the pads' `_ne` normal map under
    // `weapon_pads`. Both were drawn as a lavender glow; both hashes bind a
    // picture under *other* families, which is why the table is keyed on
    // (family, hash) rather than hash alone.
    for family in ["tracktexture_with_normal", "weapon_pads"] {
        assert!(
            !families.contains(family),
            "{family} still glows its own normal map on Zone 1: {families:?}"
        );
    }
    assert!(
        report.emissive_surface_map_excluded >= 2,
        "Zone 1 should refuse the floor's and the pads' accumulates, got {}",
        report.emissive_surface_map_excluded
    );
}

/// `nitro_body_new` and `nitro_perspex_new` declare their diffuse under this
/// name hash at unit 0.
const NITRO_DIFFUSE: u32 = 0x1b2a_3d71;

/// Teams that ship an `_n1` (Fury Nitro) hull: all twelve.
const NITRO_TEAMS: [&str; 12] = [
    "ag_systems",
    "assegai",
    "auricom",
    "egx",
    "feisar",
    "goteki",
    "harimau",
    "icaras",
    "mirage",
    "piranha",
    "qirex",
    "triakis",
];

/// The nitro hull's two lit materials take their picture from the sampler
/// their own program declares at unit 0 (the ship's diffuse), not from the
/// first entry of the model's list: `nitro_body_new` lists `iridescence.gtf`
/// (a view-angle ramp, sampled at `-dot(V, N)`) first and `nitro_perspex_new`
/// lists `holographic_02_rich_glow.gtf` (read one channel wide at `TC5`)
/// first. Binding either as the picture painted every nitro hull in green and
/// purple patches. Neither accumulates a second texture: the entry their unit
/// 1 declares is a normal map.
///
/// Pinned over all twelve hulls, with a `_c1` hull as the control that
/// shares none of it.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn every_nitro_hull_paints_its_diffuse_and_adds_no_second() {
    let Some(image) = image() else { return };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA06.PSARC", image.display());
    let mut checked = 0;
    for team in NITRO_TEAMS {
        let path = format!("/data/ships/{team}_n1/ship.vex");
        let Some((model, _)) = build_ship(&image, "DATA06.PSARC", &path) else {
            panic!("{path} should build");
        };
        let data = archive_cache::read(&spec, &path).expect("the .vex reads");
        let geometry =
            mesh::rcs::sibling_geometry(&spec, &path, &data).expect("a sibling .rcsmodel");
        let geometry_model =
            oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");
        for (slot, material) in geometry_model.materials.iter().enumerate() {
            let leaf = material.name.rsplit('/').next().unwrap_or(&material.name);
            if !matches!(
                leaf,
                "nitro_body_new.rcsmaterial" | "nitro_perspex_new.rcsmaterial"
            ) {
                continue;
            }
            let packed = model.material_slots[slot];
            assert_eq!(
                packed & mesh::slots::ADD_SECOND,
                0,
                "{team}_n1 {leaf} still adds a second texture"
            );
            let label = model
                .textures
                .get(slot)
                .and_then(Option::as_ref)
                .map(|t| t.label.clone())
                .unwrap_or_default();
            let diffuse = material
                .samplers
                .iter()
                .find(|(hash, _)| *hash == NITRO_DIFFUSE)
                .and_then(|(_, path)| path.clone())
                .expect("the nitro program's unit 0 sampler names a file");
            assert_eq!(
                label, diffuse,
                "{team}_n1 {leaf} paints {label:?}, not its unit 0 diffuse"
            );
            checked += 1;
        }
    }
    assert!(
        checked >= 12,
        "expected at least one nitro slot per team, saw {checked}"
    );
}
