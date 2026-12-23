//! `lambert_spec_mult` multiplies its picture by parameter `0x6d0178af`.
//!
//! **`#[ignore]`d and never run in CI**; needs the decrypted PS3 image.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh --run-ignored all \
//!     -E 'test(/^hd_picture_tint_ground_truth::/)'
//! ```
//!
//! Tech de Ra's hexagon panels behind the stand glass are authored
//! `(0.078, 0.1296, 0.26)` times `whitehexagon_colour_spec`; ignoring the tint drew
//! them `(124, 133, 160)` against the original's `(55, 62, 87)`. Dropping
//! `picture_tint` from `skin::skin` fails this.

use crate::archive_cache;

use oag_mesh::mesh;

const TINT: u32 = 0x6d01_78af;

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_tinted_lambert_spec_mult_binds_the_product_and_a_white_one_its_own_picture() {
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

    let (mut tinted, mut plain) = (0, 0);
    for (slot, material) in rcs.materials.iter().enumerate() {
        if !material.name.ends_with("/lambert_spec_mult.rcsmaterial") {
            continue;
        }
        let Some(value) = material.parameters.iter().find(|p| p.hash == TINT) else {
            continue;
        };
        let Some(texture) = model.textures[slot].as_ref() else {
            continue;
        };
        let is_baked = texture.label.starts_with("picture tint");
        if value.value[..3] == [1.0; 3] {
            assert!(
                !is_baked,
                "slot {slot} is (1, 1, 1) and binds {}",
                texture.label
            );
            plain += 1;
        } else {
            assert!(
                is_baked,
                "slot {slot} is tinted {:?} and binds {}",
                value.value, texture.label
            );
            tinted += 1;
        }
    }
    assert!(tinted > 0 && plain > 0, "tinted {tinted}, plain {plain}");
    assert!(report.picture_tinted >= tinted, "{}", report.describe());
}

/// `cf_uvanim_emssive_glowtint` and `_alpha`: the picture times the record's `0xe8bcd7f5`
/// (`docs/formats/rcsmaterial.md`, "The em and glowtint scrolls, checked"). Vineta K's slot 11
/// is white and keeps its own picture. Dropping the families from `picture_tint` fails this.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn anulphas_glowtint_streaks_bind_their_tinted_picture() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let specs: Vec<String> = [0, 2]
        .map(|n| format!("{}:PS3_GAME/USRDIR/DATA0{n}.PSARC", image.display()))
        .to_vec();
    for (circuit, tinted, plain) in [
        (
            "15_anulpha_pass",
            &[14, 70, 71, 83, 84, 283, 578, 584][..],
            &[][..],
        ),
        ("01_vineta_k", &[][..], &[11][..]),
    ] {
        let path = format!("/data/environments/{circuit}/track.vex");
        let (spec, data) = specs
            .iter()
            .find_map(|s| Some((s, archive_cache::read(s, &path)?)))
            .expect("the .vex reads");
        let geometry = mesh::rcs::sibling_geometry(spec, &path, &data).expect("a sibling model");
        let (model, _) = mesh::rcs::build_scene(
            &path,
            &data,
            &geometry,
            &mut |name| archive_cache::read(spec, name),
            oag_display::scene_store::SceneStore::default(),
        )
        .expect("the circuit builds");
        let baked = |slot: usize| {
            model.textures[slot]
                .as_ref()
                .unwrap_or_else(|| panic!("{circuit}: slot {slot} paints"))
                .label
                .starts_with("picture tint")
        };
        for &slot in tinted {
            assert!(baked(slot), "{circuit}: slot {slot} is tinted");
        }
        for &slot in plain {
            assert!(!baked(slot), "{circuit}: slot {slot} is white");
        }
    }
}
