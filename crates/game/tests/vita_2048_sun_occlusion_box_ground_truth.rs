//! 2048's sun-occlusion map covers the original's box: the cube of half-side 6 in the craft's own
//! frame, so the share of lit road in the player's layer is the original tile's.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game vita_2048_sun_occlusion_box_ground_truth:: --run-ignored all
//! ```
//!
//! The original's slot-0 tile was read out of a RenderDoc capture of Vita3K at each grid
//! (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "The box the atlas is fitted to"):
//! Moa Therma 56.1 % of texels 255 and 16.2 % 0, Ubermall 87.4 % 255 and none 0. HD's 12-unit
//! square read 43.4 % / 37.6 % and 59.9 % / 19.7 % on the same frames; the cube without the hull's
//! 0.75 scale read 48.8 % / 27.2 % and 75.9 % / 0.8 %.

use std::path::{Path, PathBuf};

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

/// The player's layer 0 at the grid of the DLC circuit `circuit`, `ticks` in, as the compare pair
/// renders it: one grey byte per texel.
fn layer_zero(circuit: &str, ticks: u32) -> Option<Vec<u8>> {
    let source = source()?;
    let scratch = oag_testdata::scratch::dir(&format!("2048-occlusion-box-{circuit}"));
    let dump = scratch.path().join("occlusion.png");
    let track = format!("Data\\art\\published\\DLC1\\environments\\{circuit}\\track.vex");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(&source)
        .args([
            "--race",
            "--track",
            &track,
            "--mode",
            "single_race",
            "--team",
            "Feisar",
        ])
        .args(["--ticks", &ticks.to_string(), "--size", "480x272"])
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-hull-shake",
            "--pilot-assist",
            "on",
        ])
        .args(["--shadows", "original"])
        .arg("--screenshot")
        .arg(scratch.path().join("frame.png"))
        .env("OAG_DUMP_SUN_OCCLUSION", &dump)
        .env("XDG_CONFIG_HOME", scratch.path().join("config"))
        .env("XDG_DATA_HOME", scratch.path().join("data"))
        .env("XDG_STATE_HOME", scratch.path().join("state"))
        .output()
        .expect("running oag-game");
    assert!(
        out.status.success(),
        "oag-game failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let image = oag_texture::replacer::decode_png(&std::fs::read(dump).expect("the dump"))
        .expect("the dump is a PNG");
    Some(image.rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect())
}

/// Percent of `texels` equal to `value`.
fn share(texels: &[u8], value: u8) -> f64 {
    let hits = texels.iter().filter(|&&t| t == value).count();
    100.0 * hits as f64 / texels.len() as f64
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn moa_therma_s_layer_reads_the_original_tiles_lit_share() {
    let Some(texels) = layer_zero("Moa_Therma", 177) else {
        return;
    };
    let (lit, dark) = (share(&texels, 255), share(&texels, 0));
    assert!(
        (52.0..=61.0).contains(&lit) && (11.0..=21.0).contains(&dark),
        "the original's tile is 56.1 % lit and 16.2 % dark; ours is {lit:.1} % and {dark:.1} %"
    );
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn ubermall_s_layer_reads_the_original_tiles_lit_share() {
    let Some(texels) = layer_zero("Ubermall", 180) else {
        return;
    };
    let (lit, dark) = (share(&texels, 255), share(&texels, 0));
    assert!(
        lit >= 83.0 && dark < 0.5,
        "the original's tile is 87.4 % lit and none dark; ours is {lit:.1} % and {dark:.1} %"
    );
}
