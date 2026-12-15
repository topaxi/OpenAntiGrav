//! Validates Pure's DLC against decrypted packs the player supplies from their
//! own copy: they mount for Pure and never behind Pulse, and the Gamma pack's
//! `Vanuber` team is a real, race-usable ship. The engine does not decrypt
//! (`docs/architecture/adr/0116-no-decryption-of-pure-dlc.md`).
//!
//! **`#[ignore]`d and never run in CI.** It needs a folder of decrypted
//! `pi.wad` packs: `data/dlc-decrypted/`, else the folder an earlier version
//! cached them in (`data/cache/pure-dlc-ground-truth/pure/`). It skips cleanly
//! without one, and fails under `OAG_REQUIRE_GAME_DATA`.
//!
//! ```sh
//! just test-data
//! ```

use std::path::{Path, PathBuf};

use oag_source::dlc;

fn workspace(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// The first folder of decrypted Pure packs that exists.
fn decrypted_root() -> Option<PathBuf> {
    for relative in [
        "data/dlc-decrypted",
        "data/cache/pure-dlc-ground-truth/pure",
    ] {
        let path = workspace(relative);
        if path.is_dir() {
            return Some(path);
        }
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but no folder of decrypted Pure packs exists"
    );
    println!("skipping: no folder of decrypted Pure packs");
    None
}

fn cache() -> PathBuf {
    workspace("data/cache/pure-dlc-ground-truth-scan")
}

/// The decrypted packs plus `data/dlc` beside them, as a player's folders are:
/// `data/dlc` holds Pulse's four packs and Pure's encrypted zips.
fn scan() -> Option<dlc::Scan> {
    let roots = [workspace("data/dlc"), decrypted_root()?];
    Some(dlc::packs_from_defaults(&roots, &cache()))
}

/// Wipeout Pure's seven PSN packs, one zip apiece except Omega (two packs in
/// one zip), by the entry count `oag-wad` reports - see the table on
/// `dlc-pack.md`. Checked as a set of archive entry counts rather than by name,
/// because a pack's own manifest entry 0 is what names it, and that is
/// [`the_gamma_pack_carries_a_full_vanuber_team`]'s job, not this one's.
const EXPECTED_ENTRY_COUNTS: [usize; 8] = [18, 216, 192, 13, 14, 147, 38, 10];

#[test]
#[ignore = "needs a folder of decrypted Pure packs under data/"]
fn every_decrypted_pure_pack_mounts_for_pure_and_never_for_pulse() {
    let Some(scan) = scan() else {
        return;
    };

    let mut counts: Vec<usize> = scan
        .pure
        .iter()
        .flat_map(|pack| &pack.archives)
        .map(|archive| archive.directory().entries.len())
        .collect();
    counts.sort_unstable();
    let mut expected = EXPECTED_ENTRY_COUNTS.to_vec();
    expected.sort_unstable();
    assert_eq!(
        counts, expected,
        "expected one archive per Pure pack, matching dlc-pack.md's table"
    );

    assert!(
        !scan.pulse.iter().any(oag_source::dlc::is_pure_pack),
        "a Pure pack was mounted behind Pulse"
    );
    assert!(
        !scan.pulse.is_empty(),
        "data/dlc's Pulse packs are still found beside the Pure ones"
    );
}

/// The finding that closed the `Van_Uber` thread: the Gamma pack's manifest
/// declares team id `Vanuber` (no underscore), and its `Ship.vex` and
/// `handlingstats.xml` are both really in the archive.
#[test]
#[ignore = "needs a folder of decrypted Pure packs under data/"]
fn the_gamma_pack_carries_a_full_vanuber_team() {
    let Some(scan) = scan() else {
        return;
    };
    let packs = scan.pure;

    let gamma = packs
        .iter()
        .flat_map(|pack| &pack.manifests)
        .find(|manifest| manifest.contains("Vanuber"))
        .expect("one of the decrypted packs names Vanuber - is the Gamma pack present?");
    assert!(
        gamma.contains(r"Data\Ships\Vanuber"),
        "Vanuber is named but not under the folder id oag_title::race::ShipPaths::hull_entry_name composes paths from"
    );

    let found = packs.iter().flat_map(|p| &p.archives).any(|archive| {
        archive.contains(r"Data\Ships\Vanuber\Ship.vex")
            && archive.contains(r"Data\Ships\Vanuber\handlingstats.xml")
    });
    assert!(
        found,
        "the manifest names Vanuber but no mounted archive holds both its \
         ship model and its handling stats"
    );
}
