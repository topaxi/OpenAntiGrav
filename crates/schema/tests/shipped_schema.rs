//! Every TOML file of ours that declares a schema validates against it, and every
//! schema we ship is exercised by at least one file. Part of `just check-schemas`.

#![cfg(feature = "validate")]

use std::path::{Path, PathBuf};

use oag_schema::validate::{accepts, schemas_dir};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Shipped documents and the kind each is written as.
fn shipped() -> Vec<(&'static str, &'static str)> {
    vec![
        ("assets/ui/menu.toml", "menu"),
        ("assets/ai/example-pilot.toml", "pilot"),
        ("assets/mods/oag-extras/oag-mod.toml", "mod"),
        ("assets/mods/oag-extras/menu.toml", "mod-menu"),
        // The example mods' submodule (github.com/OpenAntiGrav/mod-examples):
        // read when checked out, skipped by name when not.
        ("assets/mods/examples/example-campaign/oag-mod.toml", "mod"),
        ("assets/mods/examples/hillside/oag-mod.toml", "mod"),
        (
            "assets/mods/examples/hillside/tracks/hillside.track.toml",
            "track",
        ),
        (
            "assets/mods/examples/example-campaign/tracks/practice-octagon.track.toml",
            "track",
        ),
        (
            "assets/mods/examples/example-campaign/campaigns/night-run.toml",
            "campaign",
        ),
        (
            "assets/mods/examples/example-campaign/pilots/rival.toml",
            "pilot",
        ),
        (
            "assets/mods/examples/energy-turbo/fx/discharge.toml",
            "effect",
        ),
        ("assets/mods/examples/tether/oag-mod.toml", "mod"),
        ("assets/mods/examples/grid-order/oag-mod.toml", "mod"),
        ("assets/mods/examples/grid-order/menu.toml", "mod-menu"),
        ("assets/mods/examples/tether/fx/lock.toml", "effect"),
        ("crates/trackfile/tests/fixtures/oval.track.toml", "track"),
        ("assets/ui/licences.toml", "licences"),
        ("crates/mod/tests/fixtures/example.rumble.toml", "rumble"),
        // The official mods' submodule (github.com/OpenAntiGrav/official-mods), on the same
        // terms as the examples.
        ("assets/mods/official/detonator-pulse/oag-mod.toml", "mod"),
        ("crates/game/tests/fixtures/music-state.toml", "music-state"),
        ("crates/game/tests/fixtures/rejoin.toml", "rejoin"),
        ("crates/game/tests/fixtures/identity.toml", "identity"),
        ("crates/game/tests/fixtures/settings.toml", "settings"),
        (
            "crates/replay/tests/fixtures/replay-header.toml",
            "replay-header",
        ),
        (
            "assets/fallback/Data/XML/BenchmarkPresets_Pulse.toml",
            "benchmark-presets",
        ),
        (
            "assets/fallback/Data/XML/BenchmarkPresets_Pure.toml",
            "benchmark-presets",
        ),
        (
            "assets/fallback/Data/XML/BenchmarkPresets_HD.toml",
            "benchmark-presets",
        ),
        (
            "assets/fallback/Data/XML/BenchmarkPresets_2048.toml",
            "benchmark-presets",
        ),
        (
            "assets/fallback/Data/XML/BenchmarkPresets_Omega.toml",
            "benchmark-presets",
        ),
        (
            "assets/fallback/Data/XML/SplitHud_Pulse.toml",
            "screen-layout",
        ),
        (
            "assets/fallback/Data/XML/SplitHud_Pure.toml",
            "screen-layout",
        ),
        ("assets/fallback/Data/XML/SplitHud_HD.toml", "screen-layout"),
        (
            "assets/fallback/Data/XML/SplitHud_2048.toml",
            "screen-layout",
        ),
        (
            "assets/fallback/Data/XML/LoadingScreen_HD.toml",
            "screen-layout",
        ),
        (
            "assets/fallback/Data/XML/LoadingScreen_2048.toml",
            "screen-layout",
        ),
        (
            "assets/fallback/Data/XML/LoadingScreen_Pure.toml",
            "screen-layout",
        ),
        (
            "assets/fallback/Data/XML/LoadingScreen_Omega.toml",
            "screen-layout",
        ),
        ("crates/livery/tests/fixtures/skin.toml", "skin"),
        ("crates/mod/tests/fixtures/oag-textures.toml", "textures"),
        ("assets/mods/official/rocket-fx/oag-mod.toml", "mod"),
        (
            "assets/mods/official/rocket-fx/fx/OAGRocketFlight.toml",
            "effect",
        ),
        (
            "assets/mods/official/rocket-fx/fx/OAGRocketImpactTrack.toml",
            "effect",
        ),
        (
            "assets/mods/official/rocket-fx/fx/OAGRocketImpactCraft.toml",
            "effect",
        ),
    ]
}

#[test]
fn every_shipped_document_validates_against_the_schema_it_names() {
    for (path, kind) in shipped() {
        if (path.starts_with("assets/mods/examples/") || path.starts_with("assets/mods/official/"))
            && !root().join(path).is_file()
        {
            eprintln!("skipped {path}: its mods submodule is not checked out");
            continue;
        }
        let text = std::fs::read_to_string(root().join(path)).unwrap();
        let table: toml::Table = text.parse().unwrap();
        let header: oag_schema::Header = table[oag_schema::TABLE].clone().try_into().unwrap();
        oag_schema::check(Some(&header), kind, 1).unwrap_or_else(|e| panic!("{path}: {e}"));
        accepts(kind, 1, &text).unwrap_or_else(|e| panic!("{path}: {e:#?}"));
    }
}

#[test]
fn every_schema_is_used_by_a_shipped_document_and_declares_the_language_version() {
    let used: Vec<&str> = shipped().iter().map(|(_, k)| *k).collect();
    for entry in std::fs::read_dir(schemas_dir().join("v1")).unwrap() {
        let path = entry.unwrap().path();
        assert_eq!(path.extension().unwrap(), "tosd", "{}", path.display());
        let kind = path.file_stem().unwrap().to_str().unwrap();
        assert!(used.contains(&kind), "no shipped document uses {kind}.tosd");
        let table: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(
            table["toml-schema"]["version"].as_str(),
            Some(oag_schema::LANGUAGE_VERSION),
            "{}",
            path.display()
        );
    }
}

#[test]
fn every_fallback_rumble_pattern_validates_against_the_rumble_schema() {
    let dir = root().join("assets/fallback/Data/XML/Rumble");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        accepts("rumble", 1, &text).unwrap_or_else(|e| panic!("{}: {e:#?}", path.display()));
        seen += 1;
    }
    assert!(seen >= 20);
}
