//! HD and Omega textures whose chain cannot go up as the file's own tight blocks
//! still reach the renderer with the levels the disc authors
//! (`docs/formats/gtf.md`, "The mip chain is the disc's"; `docs/formats/gnf.md`,
//! "Chains still box-filtered").
//!
//! `#[ignore]`d and never run in CI: it needs game content. The whole-disc claim
//! that every level decodes is `oag-texture`'s; this is that the loader keeps
//! them.

use oag_mesh::mesh::{GnfForm, ModelTexture, Texels};

/// Each file, the class it stands for, and whether it stays in blocks.
const HD: &[(&str, &str, bool)] = &[
    (
        "/data/environments/zone_1/textures/tracknormal.gtf",
        "non-block",
        false,
    ),
    (
        "/data/environments/amphiseum/textures/dds/lightbarrier_panelpulsing.gtf",
        "non-block",
        false,
    ),
    (
        "/data/environments/02_track/hd_textures/animgradient_bowl.gtf",
        "off the grid",
        false,
    ),
    (
        "/data/environments/tech_de_ra/textures/dds/air_traffic_test_a_atoc.gtf",
        "pitched",
        true,
    ),
];

fn level_count(texture: &ModelTexture) -> usize {
    match &texture.texels {
        Texels::Authored(levels) | Texels::Blocks { levels, .. } => levels.len(),
        _ => 0,
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_textures_the_gpu_cannot_take_as_blocks_keep_the_authored_chain() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let mut archives: Vec<_> = (0..7)
        .map(|i| {
            let spec = format!("{}:PS3_GAME/USRDIR/DATA0{i}.PSARC", image.display());
            oag_assets::psarc::Archive::open(&spec).expect("opening the archive")
        })
        .collect();
    for &(path, class, blocks) in HD {
        let archive = archives
            .iter_mut()
            .find(|a| a.paths().iter().any(|p| p == path))
            .unwrap_or_else(|| panic!("{path}: not on the disc"));
        let blob = archive.read_path(path).expect("reads");
        let texture = ModelTexture::from_gtf(path, &blob).expect("decodes");
        let authored = oag_texture::gtf::Gtf::parse(&blob)
            .expect("parses")
            .only()
            .expect("one")
            .mip_levels;
        assert_eq!(
            matches!(texture.texels, Texels::Blocks { .. }),
            blocks,
            "{path} ({class})"
        );
        assert_eq!(level_count(&texture), usize::from(authored), "{path}");
    }
    const SKY: &str = "/data/environments/12_sol_2/sky.gtf";
    let archive = archives
        .iter_mut()
        .find(|a| a.paths().iter().any(|p| p == SKY))
        .expect("Sol 2's sky");
    let blob = archive.read_path(SKY).expect("reads");
    let sky = oag_mesh::mesh::sky_cube::build(
        SKY,
        &blob,
        0.0,
        [1.0; 3],
        0.0,
        oag_display::scene_store::SceneStore::Computed,
    )
    .expect("builds");
    let faces: Vec<_> = sky.textures.iter().flatten().collect();
    assert_eq!(faces.len(), 6);
    for face in faces {
        assert_eq!(level_count(face), 12, "{}", face.label);
    }
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn an_omega_chain_off_the_block_grid_is_decoded_as_authored() {
    const PATH: &str = "Data/environments/zone_2/textures/GradientTex_Tr01_Set02.gnf";
    let Some(file) = oag_testdata::exact("data/extracted/ps4/omega-eu/uroot/data02.psarc") else {
        return;
    };
    let mut archive = oag_assets::psarc::Archive::open_file(&file).expect("opens");
    let blob = archive.read_path(PATH).expect("reads");
    let (texture, form) = ModelTexture::from_gnf_form(PATH, &blob).expect("decodes");
    assert_eq!(form, GnfForm::Decoded);
    assert_eq!(level_count(&texture), 2);
}
