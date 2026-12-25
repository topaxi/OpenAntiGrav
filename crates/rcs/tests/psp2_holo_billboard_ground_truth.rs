//! 2048's holographic billboard rates, off the DLC2 materials
//! (`docs/formats/2048-material-params.md`, "The holographic billboard runs HD's program").
//! **`#[ignore]`d**: needs `data/extracted/vita/`.

use oag_assets::psarc::Archive;
use oag_rcs::gxp::holo_billboard::{Billboard, BillboardRates, billboard_rates};

#[test]
#[ignore = "needs the extracted 2048 packages in data/extracted/vita/"]
fn each_shape_of_the_billboard_reads_its_rates_from_where_it_keeps_them() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted/vita/PCSF00007/dlc2/PSP2/dlc2.psarc");
    if !path.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        println!("skipping: {} not present", path.display());
        return;
    }
    let mut archive = Archive::open(&path.display().to_string()).expect("archive");
    let mut read = |circuit: &str, file: &str| {
        let entry =
            format!("data/art/published/dlc1/environments/{circuit}/materials/{file}.rcsmaterial");
        billboard_rates(&archive.read_path(&entry).expect("entry"))
    };
    assert_eq!(
        read("amphiseum", "nr_billboardholographicscanlines"),
        Some(Billboard::Literal(BillboardRates {
            drift: 0.25,
            layer_scroll: -5.625,
        }))
    );
    for file in [
        "nr_billboardholographicscanlines",
        "wes_billboardholographicscanlines",
    ] {
        assert_eq!(
            read("modesto_heights", file),
            Some(Billboard::Parameters),
            "{file}"
        );
    }
    assert_eq!(read("amphiseum", "fc01_emissive_simple_alpha"), None);
}
