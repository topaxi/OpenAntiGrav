//! `graphics.bloom` reaches the load report: a value with no form on the title falls back to
//! the original's and says so.
//!
//! **`#[ignore]`d and never run in CI.** It needs the disc images under `data/images/` - see
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! One load per test, so the matrix is the test axis. Drop the `bloom_note` call in
//! `load::view` and both fail.

use oag_display::display::BloomLevel;
use oag_raceplay as race;

/// The load report's bloom lines for `image` under `bloom`.
fn bloom_lines(image: &str, bloom: BloomLevel) -> Option<Vec<String>> {
    let image = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        bloom,
        no_effects: true,
        ..race::Options::default()
    })
    .unwrap_or_else(|why| panic!("loading {}: {why:#}", image.display()));
    Some(
        loaded
            .report
            .into_iter()
            .filter(|line| line.contains(".vex: bloom "))
            .collect(),
    )
}

#[test]
#[ignore = "needs a Pulse disc image in data/images"]
fn pulse_has_no_reduced_form_and_the_report_says_the_original_is_drawn() {
    if let Some(lines) = bloom_lines("pulse-psp-eu.chd", BloomLevel::Reduced) {
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("no form") && lines[0].contains("drawing the original's"),
            "{lines:?}"
        );
    }
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn hd_draws_the_reduced_form_it_offers() {
    if let Some(lines) = bloom_lines("hdfury-ps3-eu-dec.iso", BloomLevel::Reduced) {
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("half size"), "{lines:?}");
    }
}
