//! A network race's layers (`Options::race_layering`) reach the host's own load, which opens
//! its source as a server does (`Options::server_source`), not the player's registered layers
//! (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`).
//!
//! Pulse's disc holds no Detonator data and the official `oag.detonator-pulse` carries it as
//! fallback entries, so the load only passes with its layer mounted.

use oag_raceplay as race;
use oag_source::layers::{Layering, ModFallback};

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_server_style_load_mounts_the_races_layers_and_not_the_registered_ones() {
    let Some(path) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let Some(manifest) = oag_testdata::exact("assets/mods/official/detonator-pulse/oag-mod.toml")
    else {
        return;
    };
    let root = manifest.parent().expect("the mod's folder");
    oag_source::layers::register_mods(Vec::new());
    let options = race::Options {
        no_effects: true,
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Detonator,
        server_source: true,
        race_layering: Some(Layering {
            mods: ModFallback::in_folder(root, "oag.detonator-pulse"),
            ..Layering::none()
        }),
        ..race::Options::default()
    };
    race::load_sim(&options).expect("the race's layers hold the Detonator data");
}
