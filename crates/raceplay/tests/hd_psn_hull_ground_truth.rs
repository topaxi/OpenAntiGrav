//! Every hull an updated plain HD install offers on Ship Select loads in a race with its
//! own model, the Fury `_c1` and `_n1` craft included (`docs/formats/hd-psn.md`, "The two
//! selection screens").
//!
//! One test per team, so a team's loads run beside the others'. `#[ignore]`d: needs the
//! updated install folder under `data/extracted/`. `just test-data`.

use std::collections::BTreeSet;

use oag_raceplay::{self as race, catalogue};

const UPDATED: &str = "data/extracted/ps3-update-chain/NPEA00057/installed";

/// The hull directories the served definition lists for `team`, as the leaf names a
/// race's team id takes.
fn hulls(source: &str, team: &str) -> BTreeSet<String> {
    let mut archives = oag_hd::open(source).expect("the install opens");
    let definition = oag_hd::title_of(&archives).plugin_definition;
    let documents = catalogue::documents(&mut archives, &[definition]);
    let teams = catalogue::teams(documents.first().expect("a definition"));
    let team = teams
        .iter()
        .find(|entry| entry.id.eq_ignore_ascii_case(team))
        .expect("the team is declared");
    team.models
        .iter()
        .filter_map(|model| model.model_location.rsplit('\\').next())
        .map(str::to_string)
        .collect()
}

fn every_hull_of(team: &str) {
    let Some(path) = oag_testdata::exact(UPDATED) else {
        return;
    };
    let source = path.to_string_lossy().into_owned();
    let hulls = hulls(&source, team);
    let expected: BTreeSet<String> = ["", "_c1", "_n1"]
        .iter()
        .map(|suffix| format!("{team}{suffix}").to_ascii_lowercase())
        .collect();
    let listed: BTreeSet<String> = hulls.iter().map(|hull| hull.to_ascii_lowercase()).collect();
    assert_eq!(listed, expected);

    for hull in &hulls {
        let loaded = race::load(&race::Options {
            source: source.clone(),
            class: "VENOM".to_string(),
            team: Some(hull.clone()),
            mode: oag_race::Mode::TimeTrial,
            no_effects: true,
            ..race::Options::default()
        })
        .unwrap_or_else(|error| panic!("{hull}: {error:#}"));
        let model = &loaded.liveries[0].hull;
        let label = model.label.to_ascii_lowercase().replace('/', "\\");
        assert!(
            label.contains(&format!("ships\\{}\\", hull.to_ascii_lowercase())),
            "{hull} flies {}",
            model.label
        );
        assert!(!model.indices.is_empty(), "{hull} draws nothing");
    }
}

macro_rules! team {
    ($name:ident, $team:literal) => {
        #[test]
        #[ignore = "needs the updated PSN install in data/extracted/ps3-update-chain"]
        fn $name() {
            every_hull_of($team);
        }
    };
}

team!(ag_systems, "AG_Systems");
team!(assegai, "Assegai");
team!(auricom, "Auricom");
team!(egx, "EGX");
team!(feisar, "Feisar");
team!(goteki, "Goteki");
team!(harimau, "Harimau");
team!(icaras, "Icaras");
team!(mirage, "Mirage");
team!(piranha, "Piranha");
team!(qirex, "Qirex");
team!(triakis, "Triakis");
