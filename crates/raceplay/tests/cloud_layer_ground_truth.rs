//! A race load builds a circuit's cloud field through the title's `CloudLook`:
//! Wipeout HD's Sol 2 from `Wipeout_Clouds_C` and Pulse's `05_Track` from its
//! own atlas (`docs/ghidra/functions/psp-pulse-usa/clouds.md`); Pure's Sol 2 and Citta Nuova V
//! through Pure's (`docs/ghidra/functions/psp-pure-usa/clouds.md`).
//!
//! **`#[ignore]`d, needs a disc image** (`just test-data`).

use oag_race::Mode;
use oag_raceplay as race;

/// The load report's cloud line if it has one, or `None` where the image is
/// absent.
fn cloud_line(image: &str, track: &str, mode: Mode) -> Option<Option<String>> {
    let image = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        track: Some(track.to_string()),
        no_effects: true,
        mode,
        ..race::Options::default()
    })
    .expect("loading the race");
    let line = loaded.report.iter().find(|l| l.contains("cloud sprite"));
    Some(line.cloned())
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso; run with `just test-data`"]
fn hd_sol_2_draws_its_clouds_from_its_own_atlas() {
    for track in ["track", "track_reversed"] {
        let Some(line) = cloud_line(
            "data/images/hdfury-ps3-eu-dec.iso",
            &format!("/data/environments/12_sol_2/{track}.vex"),
            Mode::TimeTrial,
        ) else {
            return;
        };
        let line = line.unwrap_or_else(|| panic!("{track}: no cloud line"));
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
        Mode::TimeTrial,
    ) else {
        return;
    };
    let line = line.expect("a cloud line");
    assert!(
        line.contains("Wipeout_Clouds_D_128x64x4.mip: 128x64"),
        "{line}"
    );
    assert!(line.contains("drawing 102 cloud sprite"), "{line}");
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso; run with `just test-data`"]
fn hd_zone_on_sol_2_draws_no_cloud() {
    let Some(line) = cloud_line(
        "data/images/hdfury-ps3-eu-dec.iso",
        "/data/environments/12_sol_2/track.vex",
        Mode::Zone,
    ) else {
        return;
    };
    assert_eq!(line, None, "HD Zone clouds are unmeasured");
}

#[test]
#[ignore = "needs data/images/pure-psp-usa.chd; run with `just test-data`"]
fn pure_s_cloud_circuits_draw_their_clouds() {
    for track in ["12_Sol_2", "09_Citta_Nuova_V"] {
        let Some(line) = cloud_line(
            "data/images/pure-psp-usa.chd",
            &format!("Data\\Environments\\{track}\\track.vex"),
            Mode::TimeTrial,
        ) else {
            return;
        };
        let line = line.unwrap_or_else(|| panic!("{track}: no cloud line"));
        assert!(
            line.contains("Wipeout_Clouds_D_128x64x4.mip: 128x64"),
            "{track}: {line}"
        );
    }
}
