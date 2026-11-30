//! The front end boots from Wipeout: Omega Collection's base package with no
//! patch: its own `data00` serves the skin, the strings, the circuits, the teams
//! and the menu backdrop, and the boot report says what the base lacks
//! (`docs/formats/omega-status.md`, "The base package alone").
//!
//! **`#[ignore]`d and never run in CI**: needs `data/extracted/ps4/omega-eu`.

use oag_game::boot;
use oag_ui::frontend::Leg;

#[test]
#[ignore = "needs data/extracted/ps4/omega-eu"]
fn the_front_end_boots_from_the_base_package_alone() {
    let Some(base) = oag_testdata::exact("data/extracted/ps4/omega-eu") else {
        return;
    };
    let options = boot::Options {
        language: None,
        source: base.display().to_string(),
        dlc: Vec::new(),
        leg: Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(oag_game::INTRO_FRAMES_NEEDED),
        no_video: true,
        find_texture_packs: None,
    };
    let (shell, _archives, title) =
        boot::load_shell(&options).unwrap_or_else(|e| panic!("booting the base alone: {e:#}"));

    assert_eq!(title.name, oag_omega::TITLE.name);
    assert!(
        shell
            .report
            .iter()
            .any(|line| line.starts_with("base package alone")),
        "{:#?}",
        shell.report
    );
    // The base's own tables: every team and a track list to choose from.
    assert_eq!(shell.teams.len(), 19);
    assert!(shell.fury_backdrop.is_some(), "{:#?}", shell.report);
}
