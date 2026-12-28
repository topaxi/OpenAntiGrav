use oag_raceplay::foreign::survey::{Kind, Listing};

use super::{Listed, file_for, raceable, rows, title_of};
use crate::custom_tracks::Scan;

fn listing(host: Option<&str>, titles: &[&str], problem: Option<&str>) -> Listing {
    Listing {
        path: "/tracks/t.track.toml".into(),
        id: "foreign:t".into(),
        title: "T".into(),
        author: None,
        host: host.map(str::to_string),
        titles: titles.iter().map(ToString::to_string).collect(),
        kind: Kind::Own,
        previews: Vec::new(),
        tags: Vec::new(),
        problem: problem.map(str::to_string),
    }
}

/// A stored pick of an own circuit must not race on a title whose Track Creation never lists it.
#[test]
fn only_a_row_the_title_lists_is_raceable() {
    let pulse = oag_pulse::TITLE;
    let own = listing(Some("wipeout-pulse"), &[], None);
    assert!(raceable(&own, pulse));
    assert!(!raceable(&own, oag_hd::TITLE), "another title's screen");
    assert!(!raceable(&own, oag_pure::TITLE), "Pure draws no outline");
    assert!(!raceable(&listing(None, &[], None), pulse), "no host");
    assert!(!raceable(&listing(Some("wipeout-hd"), &[], None), pulse));
    assert!(!raceable(
        &listing(Some("wipeout-pulse"), &["wipeout-hd"], None),
        pulse
    ));
    assert!(!raceable(
        &listing(Some("wipeout-pulse"), &[], Some("does not load")),
        pulse
    ));
}

/// Two files with one id are one circuit: one row, and the pick races the file that row shows.
#[test]
fn a_second_file_with_the_same_id_is_not_listed() {
    let dir = oag_testdata::scratch::dir("own-circuit-same-id");
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../trackfile/tests/fixtures");
    let manifest = std::fs::read_to_string(fixtures.join("oval.track.toml"))
        .expect("the fixture")
        .replace(
            "glb = \"oval.glb\"",
            "host = \"wipeout-pulse\"\nglb = \"oval.glb\"",
        );
    std::fs::write(dir.join("a.track.toml"), &manifest).expect("written");
    let second = manifest.replace("Fixture Octagon", "A Copy");
    std::fs::write(dir.join("b.track.toml"), second).expect("written");
    std::fs::copy(fixtures.join("oval.glb"), dir.join("oval.glb")).expect("copied");

    let mut scan = Scan::new(&[dir.to_path_buf()], &[], None);
    scan.begin();
    while !scan.poll() {
        std::thread::yield_now();
    }
    let pulse = oag_pulse::TITLE;
    let listed = Listed {
        title: pulse,
        donor: "donor",
        zone: false,
        info: &|_| [String::new(), String::new(), String::new()],
    };
    let labels: Vec<String> = rows(&scan, &listed)
        .into_iter()
        .map(|row| row.entry.label)
        .collect();
    assert_eq!(labels, ["Fixture Octagon"]);
    assert_eq!(
        file_for(&scan, "foreign:fixture-octagon", pulse),
        Some(dir.join("a.track.toml"))
    );
    assert_eq!(
        title_of(&scan, "foreign:fixture-octagon").as_deref(),
        Some("Fixture Octagon"),
        "the replay list's name"
    );
    assert_eq!(title_of(&scan, "foreign:deleted"), None);
}
