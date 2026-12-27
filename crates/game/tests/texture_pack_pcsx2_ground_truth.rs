//! A PCSX2 pack found inside the whole "WipEout Mods" download is drawn on a Pulse PS2 race.
//!
//! **`#[ignore]`d and never run in CI.** Needs `pulse-ps2-eu.chd` and the download's zip
//! (`OAG_WIPEOUT_MODS_ZIP`, else `data/texture-packs/GitHub - WipEout Mods.zip`); skips when
//! either is absent.
//!
//! The pack is found the way a player's is: the zip sits in a texture-packs folder, `Mods`
//! offers each pack inside it, and the finder `oag_game::texture_pack` makes opens the one that
//! is for the source's platform. What the pack changed is read off the loaded track model.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use oag_assets::Platform;
use oag_game::mods::Mods;
use oag_raceplay as race;

fn zip() -> Option<PathBuf> {
    let path = std::env::var_os("OAG_WIPEOUT_MODS_ZIP")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../data/texture-packs/GitHub - WipEout Mods.zip")
        });
    if path.is_file() {
        Some(path)
    } else {
        eprintln!("skip: {} is absent", path.display());
        None
    }
}

fn mods(zip: &std::path::Path) -> (Mods, oag_testdata::scratch::TempDir) {
    let base = oag_testdata::scratch::dir("pcsx2-collection");
    #[cfg(unix)]
    std::os::unix::fs::symlink(zip, base.join("collection.zip")).unwrap();
    #[cfg(not(unix))]
    std::fs::copy(zip, base.join("collection.zip")).unwrap();
    let on: BTreeSet<String> = [
        "pcsx2.wipeout-pulse-pcsx2-pack-2026-01-07",
        "ppsspp.wipeout-pure-pulse-ppsspp-pack-2026-07-25",
    ]
    .map(String::from)
    .into();
    let switches = oag_game::settings::Mods {
        enabled: on,
        ..Default::default()
    };
    let mods = Mods::load_from(&[base.to_path_buf()], &switches).unwrap();
    (mods, base)
}

#[test]
#[ignore = "needs pulse-ps2-eu.chd and the WipEout Mods download"]
fn the_collection_offers_each_pack_for_its_own_platform() {
    let Some(zip) = zip() else { return };
    let (mods, _base) = mods(&zip);
    let pulse = oag_source::title::by_serial("SCES-54748").expect("Pulse");
    let on = |platform| -> Vec<String> {
        oag_game::texture_pack::packs_for(&mods, pulse, platform)
            .into_iter()
            .map(|pack| pack.expect("the pack opens").name().to_string())
            .collect()
    };
    assert_eq!(
        on(Platform::Ps2),
        ["WipEout Pulse - PCSX2 Pack (2026-01-07)"]
    );
    assert_eq!(
        on(Platform::Psp),
        ["WipEout Pure-Pulse - PPSSPP Pack (2026-07-25)"]
    );
}

#[test]
#[ignore = "needs pulse-ps2-eu.chd and the WipEout Mods download"]
fn a_pcsx2_pack_replaces_ps2_track_textures_with_larger_pictures() {
    let Some(zip) = zip() else { return };
    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    let (mods, _base) = mods(&zip);
    let pulse = oag_source::title::by_serial("SCES-54748").expect("Pulse");
    let packs: Vec<_> = oag_game::texture_pack::packs_for(&mods, pulse, Platform::Ps2)
        .into_iter()
        .map(|pack| pack.expect("the pack opens"))
        .collect();
    let probe = packs.clone();
    let finder = race::texture_pack::Finder(Arc::new(move |_, _| {
        probe.iter().cloned().map(Ok).collect()
    }));
    let load = |finder| {
        race::load(&race::Options {
            source: image.display().to_string(),
            find_texture_packs: finder,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let off = load(None);
    let on = load(Some(finder));
    eprintln!(
        "{:#?}",
        on.report
            .iter()
            .filter(|l| l.contains("texture pack"))
            .collect::<Vec<_>>()
    );
    let size = |l: &race::Loaded| -> Vec<Option<(u32, u32)>> {
        l.track_model
            .textures
            .iter()
            .map(|slot| slot.as_ref().map(|t| (t.width, t.height)))
            .collect()
    };
    let (off, on_sizes) = (size(&off), size(&on));
    let grown = off
        .iter()
        .zip(&on_sizes)
        .filter(|(d, p)| matches!((d, p), (Some((dw, _)), Some((pw, _))) if pw > dw))
        .count();
    eprintln!(
        "{} replacements counted by the pack, {grown} track slot(s) grew",
        packs[0].replaced()
    );
    assert!(packs[0].replaced() > 0, "the pack replaced nothing");
    assert!(grown > 0, "no track texture grew");
    assert!(
        on.report
            .iter()
            .any(|l| l.contains("PulseHUD.mip") && l.contains("from the texture pack")),
        "the race HUD sheet is not drawn from the pack"
    );
    assert!(
        on.report
            .iter()
            .any(|l| l.contains("font") && l.contains("from the texture pack")),
        "no HUD face is drawn from the pack"
    );
}

#[test]
#[ignore = "needs pulse-ps2-eu.chd and the WipEout Mods download"]
fn the_ps2_menus_hull_draws_the_pcsx2_pack_after_boot() {
    let Some(zip) = zip() else { return };
    let Some(image) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    let (mods, _base) = mods(&zip);
    let mods = Arc::new(mods);
    let hull = |finder| {
        let options = oag_game::boot::Options {
            source: image.display().to_string(),
            dlc: Vec::new(),
            leg: oag_ui::frontend::Leg::default(),
            language: None,
            movie: None,
            audio_cache: oag_source::cache::default_audio_cache_dir(),
            extent: oag_game::movie::Extent::Frames(1),
            no_video: true,
            find_texture_packs: finder,
        };
        let (_, mut archives, title) = oag_game::boot::load_shell(&options).expect("the shell");
        let entry = oag_raceplay::ship_select::hull::ship_entry(
            title,
            r"Data\Ships\Assegai",
            oag_race::Mode::default(),
        );
        let model = oag_game::preview::model(&mut archives, &entry).expect("the hull");
        model
            .textures
            .iter()
            .map(|slot| slot.as_ref().map(|t| (t.width, t.height)))
            .collect::<Vec<_>>()
    };
    let on = {
        let mods = Arc::clone(&mods);
        race::texture_pack::Finder(Arc::new(move |title, platform| {
            oag_game::texture_pack::packs_for(&mods, title, platform)
        }))
    };
    let disc = hull(None);
    let packed = hull(Some(on));
    let off = hull(None);
    let grown = disc
        .iter()
        .zip(&packed)
        .filter(|(d, p)| matches!((d, p), (Some(d), Some(p)) if p.0 > d.0))
        .count();
    assert!(
        grown > 0,
        "no hull texture grew: {disc:?} against {packed:?}"
    );
    assert_eq!(off, disc, "off draws the disc's own");
}
