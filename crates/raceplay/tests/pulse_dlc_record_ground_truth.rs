//! Every circuit reads the `<RaceTimes>` its HUD counts down from, a downloadable pack's
//! own `stats.xml` or `stats_reversed.xml` included.
//!
//! `#[ignore]`d: needs a disc image under `data/images/` and the Pulse packs in `data/dlc/`.

use std::path::Path;

use oag_assets::Archives;
use oag_raceplay::catalogue::{self, Track};

fn packs() -> Option<Vec<oag_assets::dlc::Pack>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/dlc");
    if !root.is_dir() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            root.display()
        );
        return None;
    }
    let cache = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cache/dlc");
    Some(oag_source::dlc::packs(&[root], &cache).0)
}

/// The circuits of `tracks` that read no stats at all.
fn without_stats(source: &str, archives: &mut Archives, tracks: &[Track]) -> Vec<String> {
    tracks
        .iter()
        .filter(|track| {
            oag_raceplay::circuit_stats(source, archives, oag_pulse::TITLE, &track.entry_name())
                .is_none()
        })
        .map(|track| track.entry_name())
        .collect()
}

fn check(image: &str) {
    let Some(path) = oag_testdata::image(image) else {
        return;
    };
    let Some(packs) = packs() else {
        return;
    };
    let source = path.display().to_string();
    let mut archives = oag_pulse::open_with_packs(&source, packs).expect("mounting the packs");

    let pack_tracks = catalogue::all_tracks(&archives.manifests);
    let pack_entries: Vec<String> = pack_tracks.iter().map(Track::entry_name).collect();
    assert_eq!(
        pack_entries
            .iter()
            .filter(|entry| entry.contains("reversed"))
            .count(),
        4,
        "{image}: the four packs reverse four circuits: {pack_entries:?}"
    );
    assert_eq!(pack_entries.len(), 8, "{image}: {pack_entries:?}");
    assert_eq!(
        without_stats(&source, &mut archives, &pack_tracks),
        Vec::<String>::new(),
        "{image}: pack circuits with no stats"
    );
    // Each pack circuit's figures are its own file's: the eight differ.
    let mut venom: Vec<u32> = pack_entries
        .iter()
        .map(|entry| {
            let stats =
                oag_raceplay::circuit_stats(&source, &mut archives, oag_pulse::TITLE, entry)
                    .expect("read above");
            stats.race_times[0].to_bits()
        })
        .collect();
    venom.sort_unstable();
    venom.dedup();
    assert!(venom.len() > 4, "{image}: {venom:?}");

    let documents = catalogue::documents(&mut archives, &[oag_pulse::TITLE.plugin_definition]);
    let disc: Vec<Track> = catalogue::all_tracks(&documents)
        .into_iter()
        .filter(|track| !pack_entries.contains(&track.entry_name()))
        .filter(|track| archives.locate(&track.entry_name()).is_some())
        .collect();
    assert!(disc.len() >= 24, "{image}: {} disc circuits", disc.len());
    assert_eq!(
        without_stats(&source, &mut archives, &disc),
        Vec::<String>::new(),
        "{image}: disc circuits with no stats"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/ and DLC packs in data/dlc/"]
fn every_circuit_reads_its_record_on_psp() {
    check("pulse-psp-eu.chd");
}

#[test]
#[ignore = "needs a disc image in data/images/ and DLC packs in data/dlc/"]
fn every_circuit_reads_its_record_on_ps2() {
    check("pulse-ps2-eu.chd");
}
