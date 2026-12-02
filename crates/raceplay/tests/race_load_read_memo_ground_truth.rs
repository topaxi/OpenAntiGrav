//! A race load answers its repeated archive reads from memory.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^race_load_read_memo_ground_truth::/)'
//! ```
//!
//! An HD race load reads each material's `.rcsmaterial` once per pass that
//! inspects it and once per model that uses it: 15,194 reads of 758 entries
//! on Vineta K, which inflated 3.2 GB for 262 MB of data and took 7.9 s
//! before `oag_assets::read_memo` (`docs/architecture/load-time.md`). This
//! fails if `race::load` stops asking for the memo.

use oag_raceplay as race;

const TRACK: &str = "/data/environments/01_vineta_k/track.vex";

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn an_hd_race_load_answers_most_reads_from_the_read_memo() {
    let Some(image) = oag_testdata::image("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        track: Some(TRACK.to_string()),
        ..race::Options::default()
    })
    .expect("loading the race");

    let line = loaded
        .report
        .iter()
        .find(|line| line.starts_with("archive reads: "))
        .unwrap_or_else(|| panic!("no read memo line in {:#?}", loaded.report));
    println!("{line}");
    let mut numbers = line
        .split_whitespace()
        .filter_map(|word| word.parse::<usize>().ok());
    let (hits, reads) = (numbers.next().unwrap(), numbers.next().unwrap());
    assert!(
        hits * 10 >= reads * 9,
        "only {hits} of {reads} reads came from the memo"
    );
}

/// A second race load in the same process answers what the first decoded from the entries kept
/// across loads (`oag_assets::kept_reads`), and loads the same race: the loader report is the
/// same line for line. Pulse PSP, whose every read decodes CHD hunks.
#[test]
#[ignore = "needs a Pulse PSP disc image in data/images"]
fn a_second_race_load_reads_what_the_first_decoded_from_the_kept_entries() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    oag_assets::kept_reads::set_budget(256 << 20);
    let load = || {
        race::load(&race::Options {
            source: image.display().to_string(),
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let first = load();
    let named = oag_assets::kept_reads::wanted();
    assert!(named > 0, "the first load names what it decoded");
    assert_eq!(
        oag_assets::kept_reads::stats().entries,
        0,
        "and copies none of it on its own path"
    );
    let filled = oag_assets::kept_reads::fill(|| false);
    let kept = oag_assets::kept_reads::stats();
    assert!(
        filled == named && kept.entries == named,
        "the fill reads every named entry into the store: {filled} of {named}, {kept:?}"
    );
    let second = load();
    let after = oag_assets::kept_reads::stats();
    println!("{after:?}");
    assert!(
        after.hit_bytes - kept.hit_bytes >= kept.held_bytes as u64 / 2,
        "the second load reads most of it from the store: {after:?} after {kept:?}"
    );
    assert_eq!(
        first.report, second.report,
        "the same race, reported the same"
    );
}
