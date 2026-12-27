//! Every HD material that patches its exponent's `MUL` draws the value the material authors, not
//! the stand-in 32 (`docs/formats/rcsmaterial.md`, "The exponent is whatever patches the `MUL`").
//!
//! **`#[ignore]`d and never run in CI**; needs the decrypted PS3 image.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-mesh-render --run-ignored all \
//!     -E 'test(/hd_specular_exponent_ground_truth/)'
//! ```
//!
//! One test per circuit or hull, each building its scene once. A row is a material name and the
//! distinct exponents its slots draw with, so a lost read (a register mix-up, a lane-blind
//! search, a hash list) shows as a 32 in the set.

use std::collections::BTreeSet;

use oag_mesh::mesh;

use crate::archive_cache;

/// Builds `path` out of `archive` and asserts each row's distinct exponents.
fn check(archive: &str, path: &str, rows: &[(&str, &[f32])]) {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let spec = format!("{}:PS3_GAME/USRDIR/{archive}", image.display());
    let data = archive_cache::read(&spec, path).expect("the .vex reads");
    let geometry = mesh::rcs::sibling_geometry(&spec, path, &data).expect("a sibling .rcsmodel");
    let rcs = oag_rcs::rcsmodel::Model::parse(&geometry).expect("the .rcsmodel parses");
    let (model, _) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archive_cache::read(&spec, name),
        oag_display::scene_store::SceneStore::default(),
    )
    .expect("the scene builds");

    for &(material, want) in rows {
        let file = format!("/{material}.rcsmaterial");
        let got: BTreeSet<u32> = rcs
            .materials
            .iter()
            .zip(&model.material_specular_exponent)
            .filter(|(m, _)| m.name.ends_with(&file))
            .map(|(_, &e)| (e * 1000.0).round() as u32)
            .collect();
        let want: BTreeSet<u32> = want.iter().map(|e| (e * 1000.0).round() as u32).collect();
        assert_eq!(got, want, "{path}: {material} exponents, in thousandths");
    }
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn amphiseum() {
    check(
        "DATA00.PSARC",
        "/data/environments/amphiseum/track.vex",
        &[
            (
                "base_diffusespecular",
                &[
                    7.0, 18.762, 49.71, 50.0, 56.046, 67.118, 67.698, 70.0, 76.84, 76.842, 100.0,
                ],
            ),
            (
                "cf_diff_spec",
                &[
                    1.0, 14.782, 19.39, 22.004, 28.26, 30.0, 32.244, 36.086, 36.166, 56.956,
                    58.478, 71.46, 80.0,
                ],
            ),
        ],
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn modesto_heights() {
    check(
        "DATA00.PSARC",
        "/data/environments/modesto_heights/track.vex",
        &[
            (
                "base_diffusespecular",
                &[49.71, 50.0, 67.118, 67.698, 76.842, 100.0],
            ),
            (
                "cf_diff_spec",
                &[
                    0.01, 0.7, 1.168, 5.374, 6.308, 6.542, 10.748, 17.758, 19.86, 20.0, 27.336,
                    37.15, 38.552, 48.112, 49.23, 50.0, 50.462, 55.842, 69.392, 80.0, 80.608,
                    89.72, 92.758, 100.0,
                ],
            ),
            ("diffuse_colourtint_seperate_specular", &[50.0]),
        ],
    );
}

/// `dc_whiteplastic` takes the exponent through a `MUL` of the right lane, and `dc_windows_a`
/// writes `H2` after its power is in `R2`.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn moa_therma() {
    check(
        "DATA02.PSARC",
        "/data/environments/03_track/track.vex",
        &[("dc_whiteplastic", &[80.0]), ("dc_windows_a", &[2.0, 30.9])],
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn anulpha_pass() {
    check(
        "DATA02.PSARC",
        "/data/environments/15_anulpha_pass/track.vex",
        &[("mt_diffuse_specular", &[1.0])],
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn tech_de_ra() {
    check(
        "DATA00.PSARC",
        "/data/environments/tech_de_ra/track.vex",
        &[
            ("art2_basic", &[1.0, 145.232]),
            ("orange_glass", &[50.0]),
            ("solar_iridescence_reflect", &[60.0]),
        ],
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn talons_junction() {
    check(
        "DATA00.PSARC",
        "/data/environments/talons_junction/track.vex",
        &[
            ("outersurround01", &[1.0, 20.0, 20.326, 50.0]),
            ("glasstest", &[80.0]),
        ],
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn ubermall() {
    check(
        "DATA02.PSARC",
        "/data/environments/05_ubermall/track.vex",
        &[("mr_stem", &[1.0, 1.2, 40.0])],
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn vineta_k() {
    check(
        "DATA02.PSARC",
        "/data/environments/01_vineta_k/track.vex",
        &[("and_spec_power", &[9.794]), ("and_tunnelmat", &[5.0])],
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn metropia() {
    check(
        "DATA02.PSARC",
        "/data/environments/02_track/track.vex",
        &[("nr_greyscale2colour", &[300.0])],
    );
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn a_nitro_hull() {
    check(
        "DATA06.PSARC",
        "/data/ships/ag_systems_n1/ship.vex",
        &[
            ("nitro_body_new", &[260.0]),
            ("nitro_perspex_new", &[260.0]),
        ],
    );
}
