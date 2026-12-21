//! `paraboloidReflectionTex` is the circuit's sky, and scenery glass reads it.
//!
//! **`#[ignore]`d and never run in CI**; needs the decrypted PS3 image.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh --run-ignored all \
//!     -E 'test(/^hd_sky_reflection_ground_truth::/)'
//! ```
//!
//! The reference is a cold-boot read of the engine's 512x256 reflection target (`0xc4065380`)
//! on RPCS3 with `Write Color Buffers` on, Moa Therma, Time Trial, 2026-10-21. The ten texels
//! below are that read; `mesh::sky_paraboloid` rebuilds them from `sky.gtf` to within a few
//! bytes (mean absolute error 1.0 over the whole disc, 2.4 rms). Changing the law (the `z` sign,
//! the disc layout, a gamma step or the sky's rotation) moves them by tens.

use crate::archive_cache;

use oag_mesh::mesh;

/// `(x, y, [r, g, b])` of the original's map.
const READ: [(usize, usize, [u8; 3]); 10] = [
    (128, 40, [130, 155, 157]),
    (100, 100, [140, 184, 181]),
    (60, 120, [201, 214, 192]),
    (384, 40, [81, 83, 76]),
    (420, 110, [139, 163, 133]),
    (300, 125, [162, 175, 171]),
    (128, 200, [0, 56, 49]),
    (384, 200, [0, 56, 49]),
    (200, 60, [108, 135, 131]),
    (330, 80, [84, 124, 109]),
];

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn moas_sky_rebuilds_the_original_reflection_target() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA02.PSARC", image.display());
    let blob = archive_cache::read(&spec, "/data/environments/03_track/sky.gtf").expect("sky.gtf");
    let sky = mesh::sky_cube::build(
        "sky",
        &blob,
        0.0,
        [1.0; 3],
        0.0,
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("a cubemap");
    let map = mesh::sky_paraboloid::from_sky(&sky).expect("six faces");
    let (width, height) = mesh::sky_paraboloid::SIZE;
    assert_eq!(map.len(), (width * height * 4) as usize);
    for (x, y, want) in READ {
        let at = (y * width as usize + x) * 4;
        for channel in 0..3 {
            let got = map[at + channel];
            assert!(
                got.abs_diff(want[channel]) <= 8,
                "({x}, {y}) channel {channel}: built {got}, the original's map holds {}",
                want[channel]
            );
        }
    }
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn moas_window_glass_is_tagged_to_read_the_sky() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA02.PSARC", image.display());
    let path = "/data/environments/03_track/track.vex";
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let (model, report) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("Moa Therma builds");
    assert!(report.window_glass_bound > 0, "{}", report.describe());
    // The window mode's entries (`tint.y` and `tint.z` 0); Moa's `ds_booth_glass` reflects
    // unweighted through its normal map's alpha (`tint.z` 2) beside them.
    let weights: Vec<f32> = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .iter()
        .filter(|e| {
            e.rate == oag_mesh_render::mesh_render::encode::WINDOW_REFLECTION_RATE
                && e.tint[1] == 0.0
                && e.tint[2] == 0.0
        })
        .map(|e| e.tint[0])
        .collect();
    assert!(
        !weights.is_empty() && weights.iter().all(|&w| (w - 0.8).abs() < 1e-6),
        "the glass weight (parameter 0x5e5b1937) is 0.8 on every instance: {weights:?}"
    );
    moas_two_lane_normal_maps_are_unpacked_and_carry_their_frame(&model, &report);
    trees_draw_among_the_cutouts_and_bit_2_blends_write_depth(model);
}

/// Moa Therma's `diffuse_normal_specular` and `dc_diffusenormalspecular` (63 slots: the
/// road's surround, the pit wall, the garages) read their `_n` file two lanes wide, `x` in the
/// alpha and `y` in the green (`docs/formats/rcsmaterial.md`, "The two-lane normal map"). Each
/// binds an unpacked copy third and its chunks carry the tangent; without it the garage
/// bays, whose whole relief is in the map, drew flat and 9 grey levels too bright.
fn moas_two_lane_normal_maps_are_unpacked_and_carry_their_frame(
    model: &mesh::Model,
    report: &mesh::rcs::Report,
) {
    assert_eq!(report.hull_normal_packed, 63, "{}", report.describe());
    assert_eq!(report.hull_normal_unread, 0, "{}", report.describe());
    let garage = model
        .pad_masks
        .iter()
        .position(|t| {
            t.as_ref().is_some_and(|t| {
                t.label.starts_with("unpacked normal ") && t.label.ends_with("/ds_garage_n.gtf")
            })
        })
        .expect("the garage's normal map is bound third, unpacked");
    assert!(
        model.material_tangent[garage].carried(),
        "the garage's chunks carry no tangent"
    );
    let bumped = model
        .vertices
        .iter()
        .filter(|v| v.tangent != 0 && v.slots & mesh::slots::SECOND_IS_LIGHTMAP != 0)
        .count();
    assert!(
        bumped > 10_000,
        "{bumped} lightmapped vertices carry a tangent"
    );
}

/// Modesto Heights' `glass_texture_customr` panes (`docs/rendering/hd-track-tone.md`, "The
/// sky-reflecting families"): the picture and coverage are `Texture1`'s (`glass_dark_r`,
/// `j_tower_glass_r`), never the `j_sky.gtf` at entry 0 that no block of the family samples, and
/// each slot carries a pane entry (`tint.y` and `tint.z` 1) weighted by its own `Refbrightness` (`0xab31c2b1`).
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn modestos_glass_panes_bind_texture1_and_split_by_coverage() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA00.PSARC", image.display());
    let path = "/data/environments/modesto_heights/track.vex";
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let rcs = oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");
    let (model, report) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("Modesto Heights builds");
    assert_eq!(report.window_glass_blocked, 0, "{}", report.describe());
    let mut checked = 0;
    for (slot, material) in rcs.materials.iter().enumerate() {
        if !material
            .name
            .ends_with("/glass_texture_customr.rcsmaterial")
        {
            continue;
        }
        let Some(Some(texture)) = model.textures.get(slot) else {
            continue;
        };
        let texture1 = material
            .samplers
            .iter()
            .find(|(hash, _)| *hash == 0x3bdc_0403)
            .and_then(|(_, path)| path.as_deref())
            .expect("a pane names Texture1");
        assert!(
            texture.label.ends_with(texture1),
            "slot {slot} binds {} where its program samples {texture1}",
            texture.label
        );
        let index = (model.material_slots[slot] >> mesh::slots::MATERIAL_SHIFT) & 127;
        assert!(index > 0, "slot {slot} carries no glow-table entry");
        let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[index as usize - 1]);
        let refbrightness = material
            .parameters
            .iter()
            .find(|p| p.hash == 0xab31_c2b1)
            .map(|p| p.value[0])
            .expect("Refbrightness");
        assert_eq!(
            entry.rate,
            oag_mesh_render::mesh_render::encode::WINDOW_REFLECTION_RATE,
            "slot {slot}"
        );
        assert_eq!(entry.tint, [refbrightness, 1.0, 1.0], "slot {slot}");
        checked += 1;
    }
    assert!(checked >= 5, "only {checked} drawn pane slots");
}

/// Chenghou Project's `glass_2nduv_reflect_glow` windows (`docs/rendering/hd-track-tone.md`, "The
/// sky-reflecting families"): the picture is the window texture at `0xc29b64e4` (unit 1 of both
/// race blocks), never the glow mask at entry 0, and each slot reflects the sky unweighted
/// through `1 - a` (`tint` `[1, 0, 1]`) and adds its glow colour through `1 - mask.a`, the mask
/// bound third.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn chenghous_reflective_windows_bind_their_picture_and_reflect_through_its_alpha() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA02.PSARC", image.display());
    let path = "/data/environments/04_chenghou_project/track.vex";
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let rcs = oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");
    let (model, report) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("Chenghou Project builds");
    assert_eq!(report.window_glass_blocked, 0, "{}", report.describe());
    check_opacity_glass(&rcs, &model);
    let mut checked = 0;
    for (slot, material) in rcs.materials.iter().enumerate() {
        if !material
            .name
            .ends_with("/glass_2nduv_reflect_glow.rcsmaterial")
        {
            continue;
        }
        let Some(Some(texture)) = model.textures.get(slot) else {
            continue;
        };
        let picture = material
            .samplers
            .iter()
            .find(|(hash, _)| *hash == 0xc29b_64e4)
            .and_then(|(_, path)| path.as_deref())
            .expect("a window names its picture");
        assert!(
            texture.label.ends_with(picture),
            "slot {slot} binds {} where its program's picture is {picture}",
            texture.label
        );
        let index = (model.material_slots[slot] >> mesh::slots::MATERIAL_SHIFT) & 127;
        assert!(index > 0, "slot {slot} carries no glow-table entry");
        let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[index as usize - 1]);
        assert_eq!(
            entry.rate,
            oag_mesh_render::mesh_render::encode::WINDOW_REFLECTION_RATE,
            "slot {slot}"
        );
        assert_eq!(entry.tint, [1.0, 0.0, 1.0], "slot {slot}");
        // The glow: `offset` 1, its colour in the next entry, its mask bound third.
        assert_eq!(entry.offset, 1.0, "slot {slot}");
        let colour = material
            .parameters
            .iter()
            .find(|p| p.hash == 0xfc21_467a)
            .map(|p| p.value)
            .expect("a glow colour");
        assert_eq!(
            oag_mesh_render::mesh_render::encode::row(&model.materials[index as usize]).tint,
            [colour[0], colour[1], colour[2]],
            "slot {slot}"
        );
        let mask = material
            .samplers
            .iter()
            .find(|(hash, _)| *hash == 0x290a_5adb)
            .and_then(|(_, path)| path.as_deref())
            .expect("a window names its glow mask");
        let bound = model.pad_masks[slot]
            .as_ref()
            .expect("the mask is bound third");
        assert!(
            bound.label.ends_with(mask),
            "slot {slot} binds {}",
            bound.label
        );
        checked += 1;
    }
    assert!(checked >= 6, "only {checked} drawn window slots");
}

/// Chenghou Project's `glass_reflect_opacity` panes, the stand's window strip
/// (`docs/rendering/hd-track-tone.md`, "The sky-reflecting families"): the picture is `Texture1`,
/// the sky is added unweighted through `1 - a` (`tint` `[1, 0, 1]`) with no glow, and the pane
/// blends `SrcAlpha`/`OneMinusSrcAlpha`. Both race variants, lightmapped (558) and vertex-lit
/// (556). Dropped, the strip draws near black where the original shows the sky in it.
fn check_opacity_glass(rcs: &oag_rcs::rcsmodel::Model, model: &mesh::Model) {
    let mut checked = Vec::new();
    for (slot, material) in rcs.materials.iter().enumerate() {
        if !material
            .name
            .ends_with("/glass_reflect_opacity.rcsmaterial")
        {
            continue;
        }
        let Some(Some(texture)) = model.textures.get(slot) else {
            continue;
        };
        let picture = material
            .samplers
            .iter()
            .find(|(hash, _)| *hash == 0x3bdc_0403)
            .and_then(|(_, path)| path.as_deref())
            .expect("a pane names its picture");
        assert!(
            texture.label.ends_with(picture),
            "slot {slot} binds {} where its program's picture is {picture}",
            texture.label
        );
        assert_eq!(
            (material.src_factor, material.dst_factor),
            (0x302, 0x303),
            "slot {slot}"
        );
        let index = (model.material_slots[slot] >> mesh::slots::MATERIAL_SHIFT) & 127;
        assert!(index > 0, "slot {slot} carries no glow-table entry");
        let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[index as usize - 1]);
        assert_eq!(
            entry.rate,
            oag_mesh_render::mesh_render::encode::WINDOW_REFLECTION_RATE,
            "slot {slot}"
        );
        assert_eq!(entry.tint, [1.0, 0.0, 1.0], "slot {slot}");
        assert_eq!(entry.offset, 0.0, "slot {slot}");
        checked.push(slot);
    }
    for want in [556, 558] {
        assert!(checked.contains(&want), "slot {want} not among {checked:?}");
    }
}

/// Anulpha Pass's `mt_windows_a` (`docs/rendering/hd-track-tone.md`, "The sky-reflecting families"):
/// `dc_windows_a`'s window law, weighted by its own `0x5e5b1937` (`0.336` on slot 579).
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn anulphas_windows_reflect_the_sky_by_their_own_weight() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA02.PSARC", image.display());
    let path = "/data/environments/15_anulpha_pass/track.vex";
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let rcs = oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");
    let (model, report) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("Anulpha Pass builds");
    assert_eq!(report.window_glass_blocked, 0, "{}", report.describe());
    let mut checked = 0;
    for (slot, material) in rcs.materials.iter().enumerate() {
        if !material.name.ends_with("/mt_windows_a.rcsmaterial") {
            continue;
        }
        let index = (model.material_slots[slot] >> mesh::slots::MATERIAL_SHIFT) & 127;
        assert!(index > 0, "slot {slot} carries no glow-table entry");
        let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[index as usize - 1]);
        let weight = material
            .parameters
            .iter()
            .find(|p| p.hash == 0x5e5b_1937)
            .map(|p| p.value[0])
            .expect("a weight");
        assert_eq!(
            entry.rate,
            oag_mesh_render::mesh_render::encode::WINDOW_REFLECTION_RATE,
            "slot {slot}"
        );
        assert_eq!(entry.tint, [weight, 0.0, 0.0], "slot {slot}");
        checked += 1;
    }
    assert_eq!(checked, 3, "Anulpha names mt_windows_a in three slots");
}

/// Tech de Ra's `ds_booth_glass` (`docs/formats/rcsmaterial.md`, "`ds_booth_glass` reflects through its
/// normal map's alpha"): block #7 lights the black constant `0x7611a2d8` and adds the sky times the
/// unit-0 normal map's alpha. So the slot's picture is the constant carrying `Texture1`'s alpha texel
/// for texel, and its entry reflects unweighted through `a` (`tint` `[1, 0, 2]`). Dropped, the glass
/// draws black where the original shows the sky in it.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn tech_de_ras_booth_glass_reflects_the_sky_through_its_normal_maps_alpha() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA00.PSARC", image.display());
    let path = "/data/environments/tech_de_ra/track.vex";
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let rcs = oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");
    let (model, report) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("Tech de Ra builds");
    assert_eq!(report.window_glass_blocked, 0, "{}", report.describe());
    let mut checked = 0;
    for (slot, material) in rcs.materials.iter().enumerate() {
        if !material.name.ends_with("/ds_booth_glass.rcsmaterial") {
            continue;
        }
        let index = (model.material_slots[slot] >> mesh::slots::MATERIAL_SHIFT) & 127;
        assert!(index > 0, "slot {slot} carries no glow-table entry");
        let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[index as usize - 1]);
        assert_eq!(
            entry.rate,
            oag_mesh_render::mesh_render::encode::WINDOW_REFLECTION_RATE,
            "slot {slot}"
        );
        assert_eq!(entry.tint, [1.0, 0.0, 2.0], "slot {slot}");
        let normal_path = material
            .samplers
            .iter()
            .find(|(hash, _)| *hash == 0x3bdc_0403)
            .and_then(|(_, path)| path.clone())
            .expect("the glass names its normal map");
        let blob = archive_cache::read(&spec, &format!("/{normal_path}")).expect("the map reads");
        let normal = mesh::ModelTexture::from_gtf(&normal_path, &blob).expect("the map decodes");
        let normal = normal.to_rgba().expect("RGBA texels");
        let picture = model.textures[slot].as_ref().expect("a picture is bound");
        let texels = picture.to_rgba().expect("RGBA texels");
        assert_eq!(
            texels.len(),
            normal.len(),
            "slot {slot}: the picture is the map's size"
        );
        for (texel, map) in texels.chunks(4).zip(normal.chunks(4)) {
            assert_eq!(texel[..3], [0, 0, 0], "slot {slot}: the constant is black");
            assert_eq!(texel[3], map[3], "slot {slot}: the alpha is the map's");
        }
        checked += 1;
    }
    assert!(
        checked >= 1,
        "Tech de Ra names ds_booth_glass in a drawn slot"
    );
}

/// Metropia's lattice floor (`docs/formats/rcsmaterial.md`, "Metropia: the lattice floor"):
/// `mesh_colour_constant`'s lit block #7 is `ds_booth_glass`'s program with its own constant
/// (`0x02ab9f07`, black): the light times the constant plus the sky times the `Normal` map's alpha.
/// So every slot's entry reflects unweighted through `a` (`tint` `[1, 0, 2]`). Dropped, the wires
/// draw black where the original shows them grey.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn metropias_lattice_reflects_the_sky_through_its_normal_maps_alpha() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/DATA02.PSARC", image.display());
    let path = "/data/environments/02_track/track.vex";
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let rcs = oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");
    let (model, report) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("Metropia builds");
    assert_eq!(report.window_glass_blocked, 0, "{}", report.describe());
    let mut checked = 0;
    for (slot, material) in rcs.materials.iter().enumerate() {
        if !material.name.ends_with("/mesh_colour_constant.rcsmaterial") {
            continue;
        }
        let index = (model.material_slots[slot] >> mesh::slots::MATERIAL_SHIFT) & 127;
        assert!(index > 0, "slot {slot} carries no glow-table entry");
        let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[index as usize - 1]);
        assert_eq!(
            entry.rate,
            oag_mesh_render::mesh_render::encode::WINDOW_REFLECTION_RATE,
            "slot {slot}"
        );
        assert_eq!(entry.tint, [1.0, 0.0, 2.0], "slot {slot}");
        checked += 1;
    }
    assert!(
        checked >= 1,
        "Metropia names mesh_colour_constant in a drawn slot"
    );
}

/// The same build, honouring HD's render-state rule
/// (`oag_title::Looks::material_render_state`): every `cf_tree` draw (`0xbd`,
/// state bit 7) leaves the blended list for the cutout list, unblended, as all
/// 31 tree draws of a live Moa Therma frame are issued; the `0x3d`/`0x2d`
/// blends that frame draws with the depth mask on write depth, and the `0x39`
/// glass in front of which the crowns were cut off does not.
/// `docs/ghidra/functions/ps3-hdfury-eu/material-state.md`, "The race pass sets
/// pass bits 3, 5 and 6".
fn trees_draw_among_the_cutouts_and_bit_2_blends_write_depth(mut model: mesh::Model) {
    let state = |model: &mesh::Model, draw: &mesh::DrawCall| model.state_of(draw.texture);
    let trees_before = model
        .transparent_draws
        .iter()
        .filter(|d| state(&model, d) == 0xbd)
        .count();
    assert!(
        trees_before > 0,
        "Moa Therma's cf_tree chunks are blended in the file"
    );
    let cutouts_before = model.alpha_tested_draws.len();

    let moved = model.honour_render_state();

    assert_eq!(moved, trees_before, "every 0xbd draw moves");
    assert_eq!(model.alpha_tested_draws.len(), cutouts_before + moved);
    assert!(
        model
            .transparent_draws
            .iter()
            .all(|d| state(&model, d) & mesh::render_state::STATE_COVERAGE == 0),
        "no coverage draw stays blended"
    );
    for tree in &model.alpha_tested_draws[cutouts_before..] {
        assert_eq!(state(&model, tree), 0xbd);
        assert_eq!(tree.blend_state, None);
        assert_eq!(
            tree.alpha_test_ref,
            Some(mesh::render_state::COVERAGE_REFERENCE)
        );
    }
    let writes = |word: u32| {
        model
            .transparent_draws
            .iter()
            .filter(|d| state(&model, d) == word)
            .map(|d| d.writes_depth)
            .collect::<Vec<_>>()
    };
    for word in [0x3d, 0x2d] {
        let w = writes(word);
        assert!(!w.is_empty() && w.iter().all(|&w| w), "{word:#x}: {w:?}");
    }
    let glass = writes(0x39);
    assert!(
        !glass.is_empty() && glass.iter().all(|&w| !w),
        "0x39: {glass:?}"
    );
}
