//! A race load builds a circuit's cloud field through the title's `CloudLook`:
//! Wipeout HD's Sol 2 from `Wipeout_Clouds_C` and Pulse's `05_Track` from its
//! own atlas (`docs/ghidra/functions/psp-pulse-usa/clouds.md`).
//!
//! **`#[ignore]`d, needs a disc image** (`just test-data`).

use oag_raceplay as race;

/// The load report's cloud line, or `None` where the image is absent.
fn cloud_line(image: &str, track: &str) -> Option<String> {
    let image = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        track: Some(track.to_string()),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let line = loaded.report.iter().find(|l| l.contains("cloud sprite"));
    Some(
        line.unwrap_or_else(|| panic!("no cloud line: {:#?}", loaded.report))
            .clone(),
    )
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso; run with `just test-data`"]
fn hd_sol_2_draws_its_clouds_from_its_own_atlas() {
    for track in ["track", "track_reversed"] {
        let Some(line) = cloud_line(
            "data/images/hdfury-ps3-eu-dec.iso",
            &format!("/data/environments/12_sol_2/{track}.vex"),
        ) else {
            return;
        };
        assert!(
            line.contains("Wipeout_Clouds_C.gtf: 512x512"),
            "{track}: {line}"
        );
        assert!(line.contains("drawing 342 cloud sprite"), "{track}: {line}");
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd; run with `just test-data`"]
fn pulse_05_track_draws_its_clouds() {
    let Some(line) = cloud_line(
        "data/images/pulse-psp-usa.chd",
        "Data\\Environments\\05_Track\\track.vex",
    ) else {
        return;
    };
    assert!(
        line.contains("Wipeout_Clouds_D_128x64x4.mip: 128x64"),
        "{line}"
    );
    assert!(line.contains("drawing 102 cloud sprite"), "{line}");
}
