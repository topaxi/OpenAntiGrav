use oag_raceplay::foreign::survey::{Kind, Listing};

use super::raceable;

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
