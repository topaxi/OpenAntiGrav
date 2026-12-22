//! Which circuits each title's selection lists offer a Detonator race on, off the real discs:
//! HD/Fury's circuits, never one of 2048's own
//! (`docs/ghidra/functions/ps3-hdfury-eu/detonator-mode.md`, "The campaign's Detonator cells").

use std::path::{Path, PathBuf};

use oag_race::Mode;

use super::Shell;
use crate::boot;
use oag_ui::menu;

fn options(source: &Path) -> boot::Options {
    boot::Options {
        language: Some("English".to_string()),
        source: source.display().to_string(),
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: crate::movie::Extent::Frames(crate::INTRO_FRAMES_NEEDED),
        no_video: true,
        find_texture_packs: None,
    }
}

fn shell(source: &Path) -> Shell {
    let (booted, _, title) = boot::load_shell(&options(source)).expect("a shell");
    let definition = menu::Definition::built_in(&booted.strings).expect("the built-in menu");
    Shell::from_boot(title, definition, &booted)
}

/// The EU 2048 extraction.
fn vita() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    None
}

fn ids(shell: &Shell, mode: Mode) -> Vec<&str> {
    let list = shell.tracks_for(mode).iter();
    list.map(|(track, _)| track.id.as_str()).collect()
}

/// The Detonator list is the race list less the title's own circuits under `own`, and the
/// circuits left are `offered` in number, the four Zone ones among them.
fn check_own_circuits_left_out(shell: &Shell, own: &str, offered: usize) {
    let expected: Vec<&str> = (shell.tracks.iter())
        .filter(|(track, _)| !track.location.to_ascii_lowercase().contains(own))
        .map(|(track, _)| track.id.as_str())
        .collect();
    let listed = ids(shell, Mode::Detonator);
    assert_eq!(listed, expected);
    assert_eq!(listed.len(), offered, "{listed:?}");
    assert!(
        shell.tracks.len() > offered,
        "no circuit of its own was there to leave out"
    );
    for zone in ["zone_1", "zone_2", "zone_3", "zone_4"] {
        assert!(
            (shell.tracks_for(Mode::Detonator).iter())
                .any(|(track, _)| track.location.to_ascii_lowercase().ends_with(zone)),
            "{zone} is missing"
        );
    }
    assert!(shell.offers_mode(Mode::Detonator));
}

#[test]
#[ignore = "needs the Vita 2048 extraction"]
fn a_2048_detonator_is_offered_on_hd_and_fury_circuits_only() {
    let Some(source) = vita() else {
        return;
    };
    let shell = shell(&source);
    check_own_circuits_left_out(&shell, r"\published\environments\", 28);
    // A stored circuit of 2048's own is not on the list, so the launch takes the first that is.
    assert!(shell.track(Mode::Detonator, "altima").is_none());
    assert!(shell.track(Mode::SingleRace, "altima").is_some());
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn an_omega_detonator_is_offered_on_hd_and_fury_circuits_only() {
    let Some(source) = oag_testdata::image("omega-ps4-eu.pkg") else {
        return;
    };
    let shell = shell(&source);
    check_own_circuits_left_out(&shell, r"\environments2048\", 28);
}

/// With neither package the base holds only 2048's own circuits, so the mode is not on the row.
#[test]
#[ignore = "needs the Vita 2048 extraction"]
fn a_2048_without_its_packages_does_not_offer_detonator() {
    let Some(source) = vita() else {
        return;
    };
    let root = oag_testdata::scratch::dir("2048-detonator-no-packs");
    for archive in [
        "base/PSP2/data.psarc",
        "patch-v104/PSP2/data1.psarc",
        "patch-v104/PSP2/data2.psarc",
    ] {
        let link = root.join(archive);
        std::fs::create_dir_all(link.parent().expect("a folder")).expect("a scratch folder");
        let real = source.join(archive).canonicalize().expect("an archive");
        std::os::unix::fs::symlink(real, link).expect("a link");
    }
    let shell = shell(&root);
    assert!(ids(&shell, Mode::Detonator).is_empty());
    assert!(!shell.offers_mode(Mode::Detonator));
    assert!(shell.offers_mode(Mode::Zone));
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn an_hd_detonator_list_is_the_race_list() {
    let Some(source) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let shell = shell(&source);
    assert_eq!(ids(&shell, Mode::Detonator), ids(&shell, Mode::SingleRace));
    assert!(shell.offers_mode(Mode::Detonator));
}

/// Pulse's Detonator, which a mod's data adds, flies the Zone list, as it did.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn a_pulse_detonator_list_is_the_zone_list() {
    let Some(source) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let shell = shell(&source);
    assert_eq!(ids(&shell, Mode::Detonator), ids(&shell, Mode::Zone));
    assert!(!ids(&shell, Mode::Detonator).is_empty());
}
