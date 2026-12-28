//! The dark pieces a console draws over Pure's road are the ones the desktop darkens.
//!
//! **`#[ignore]`d and never run in CI.** It needs a Pure disc image in `data/images`. Run it
//! with `just test-data`.

use oag_mesh::mesh::{self, track_shadow};
use oag_vex::track_shadow::TrackShadow;

/// The circuits that author a hull, with the desktop's darkened triangles.
const CIRCUITS: [&str; 6] = [
    "01_Vineta_K",
    "03_Modesto_Heights",
    "04_Chenghou_Project",
    "09_Citta_Nuova_V",
    "10_Sebenco_Climb",
    "12_Sol_2",
];

#[test]
#[ignore = "needs a Pure disc image in data/images"]
fn the_pieces_are_the_triangles_the_desktop_darkens() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let mut archive =
        oag_assets::Archive::open(&format!("{}:PSP_GAME/USRDIR/Data.wad", image.display()))
            .expect("opening the archive");
    for circuit in CIRCUITS {
        let name = format!(r"Data\Environments\{circuit}\track.vex");
        let data = archive.read_name(&name).expect("the .vex reads");
        let shadow = TrackShadow::of_model(&data).expect("the circuit authors shadows");
        let mut model = mesh::build_with_textures(&name, &data, None).expect("builds");
        model.keep_nearest();
        let darkened = track_shadow::darken(&mut model, &shadow);

        let (mut shadowed, mut dark, mut culled) = (0, 0, 0);
        track_shadow::pieces(&data, &shadow, |piece| {
            shadowed += piece.shadowed;
            dark += piece.triangles.len();
            culled += usize::from(piece.culled) * piece.triangles.len();
        })
        .expect("the walk");
        println!(
            "{circuit}: {shadowed} shadowed (desktop {}), {dark} dark triangles, {culled} culled",
            darkened.shadowed
        );
        assert_eq!(shadowed, darkened.shadowed, "{circuit}");
        assert!(dark >= shadowed, "{circuit}");
    }
}
