//! A PPSSPP texture pack is drawn in place of the disc's textures on a Pulse race.
//!
//! **`#[ignore]`d and never run in CI.** Needs `pulse-psp-eu.chd` and the Pulse pack
//! (`just fetch-texture-packs`); skips when either is absent.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^texture_pack_ground_truth::/)'
//! ```
//!
//! The pack is switched on through [`race::Options::find_texture_packs`], the one door the
//! composition root uses, and what it changed is read off the loaded track model: the size
//! of each texture slot. A pack's pictures are a multiple of the disc's, so a slot that
//! grew is a slot the pack replaced; nothing in the report or a counter stands in for it.

use std::path::PathBuf;
use std::sync::Arc;

use oag_raceplay as race;
use oag_texture::replacer::{Files, Replacements};

const PACK: &str = "WipEout-Pulse-Upscale-Version";

struct Dir(PathBuf);

impl Files for Dir {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(name)).ok()
    }
}

const PURE_PACK: &str = "WipEout-Pure-HD-Texture-Pack";

fn pack_dir() -> Option<PathBuf> {
    named_pack_dir(PACK)
}

fn named_pack_dir(name: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/texture-packs")
        .join(name);
    if dir.join("textures.ini").is_file() {
        Some(dir)
    } else {
        eprintln!(
            "skip: {} is absent (just fetch-texture-packs)",
            dir.display()
        );
        None
    }
}

/// A race on the disc's default circuit, with `serials` rewritten into the pack's `[games]`
/// when given, and the pack on at all only when `with_pack`.
fn load(
    dir: &std::path::Path,
    with_pack: bool,
    games: Option<&'static str>,
) -> Option<race::Loaded> {
    load_flying(dir, with_pack, games, None)
}

/// [`load`] with the player on Assegai in `skin`, a `PI_ModelSkin` name.
fn load_flying(
    dir: &std::path::Path,
    with_pack: bool,
    games: Option<&'static str>,
    skin: Option<&str>,
) -> Option<race::Loaded> {
    let image = oag_testdata::image("data/images/pulse-psp-eu.chd")?;
    let dir = dir.to_path_buf();
    let finder = with_pack.then(|| {
        race::texture_pack::Finder(Arc::new(move |_title, _platform| {
            let mut ini = std::fs::read_to_string(dir.join("textures.ini")).unwrap();
            if let Some(games) = games {
                ini = ini.replace("UCES00465 = textures.ini", games);
            }
            vec![
                Replacements::new("pulse pack", &ini, Box::new(Dir(dir.clone())))
                    .map(Arc::new)
                    .map_err(|why| why.to_string()),
            ]
        }))
    });
    Some(
        race::load(&race::Options {
            source: image.display().to_string(),
            find_texture_packs: finder,
            team: skin.map(|_| "Assegai".to_string()),
            skin: skin.map(str::to_string),
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race"),
    )
}

/// `(width, height)` of every slot of the track model, in slot order.
fn sizes(loaded: &race::Loaded) -> Vec<Option<(u32, u32)>> {
    loaded
        .track_model
        .textures
        .iter()
        .map(|slot| slot.as_ref().map(|t| (t.width, t.height)))
        .collect()
}

#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn a_pack_that_is_on_replaces_track_textures_with_larger_pictures_and_off_changes_nothing() {
    let Some(dir) = pack_dir() else { return };
    let (Some(off), Some(on)) = (load(&dir, false, None), load(&dir, true, None)) else {
        return;
    };
    assert!(
        on.report
            .iter()
            .any(|line| line.ends_with("from the texture pack")),
        "a whole-image .mip (a flare) draws from the pack: {:#?}",
        on.report
    );
    assert!(!off.report.iter().any(|line| line.contains("texture pack")));
    let (off, on) = (sizes(&off), sizes(&on));
    assert_eq!(
        off.len(),
        on.len(),
        "slots are positional and never compacted"
    );
    let grown = off
        .iter()
        .zip(&on)
        .filter(|(disc, pack)| match (disc, pack) {
            (Some((dw, dh)), Some((pw, ph))) => pw > dw && ph >= dh && pw % dw == 0,
            _ => false,
        })
        .count();
    assert!(
        grown > 20,
        "the pack replaced only {grown} track texture(s)"
    );
    assert!(
        on.iter()
            .zip(&off)
            .all(|(pack, disc)| pack.is_some() == disc.is_some()),
        "a replacement fills the slot it replaces and no other"
    );
}

const HUD_SHEET: &str = "Data\\HUD\\Textures\\PulseHUD.mip";

#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn a_pack_that_is_on_draws_the_hud_sheet_and_fonts_at_its_own_size_and_off_changes_nothing() {
    let Some(dir) = pack_dir() else { return };
    let (Some(off), Some(on)) = (load(&dir, false, None), load(&dir, true, None)) else {
        return;
    };
    // `pulse_text.fnt`, the flyby text and the Eliminator kill column: white ink whose upscaled
    // edge rounds to 254, over white under zero alpha. Read as outlined, its body pass drew
    // every glyph box solid.
    let panel = on
        .track_panel
        .as_ref()
        .expect("the default circuit has a flyby panel");
    for (name, face) in [
        ("panel menu", &panel.menu_font),
        ("panel default", &panel.default_font),
    ] {
        assert!(face.texel_scale < 1.0, "{name} is the pack's picture");
        assert!(!face.is_outlined(), "{name}: a pack face is one grey");
        assert!(
            face.coverage
                .iter()
                .zip(face.luma.iter())
                .all(|(&coverage, &luma)| coverage > 0 || luma == 0),
            "{name}: no body under zero coverage"
        );
    }
    let (off, on) = (&off.hud, &on.hud);

    assert_eq!(off.sheet.scale(HUD_SHEET), [1.0, 1.0]);
    let [sx, sy] = on.sheet.scale(HUD_SHEET);
    assert!(sx > 1.0 && sx == sy, "the HUD sheet was drawn at {sx}x{sy}");
    let (disc, pack) = (
        off.sheet.get(HUD_SHEET).unwrap(),
        on.sheet.get(HUD_SHEET).unwrap(),
    );
    assert_eq!(
        (disc.width, disc.height),
        (pack.width, pack.height),
        "the placement stays in the disc's pixels"
    );
    assert_eq!(on.sheet.width as f32, off.sheet.width as f32 * sx);

    for (name, disc, pack) in [
        ("HUD", &off.font, &on.font),
        ("small", &off.small_font, &on.small_font),
    ] {
        assert_eq!(disc.texel_scale, 1.0, "{name}");
        let factor = pack.width / disc.width;
        assert!(factor > 1, "{name} atlas is {}px wide", pack.width);
        assert_eq!(pack.texel_scale, 1.0 / factor as f32, "{name}");
        assert_eq!(pack.line_height, disc.line_height, "{name}: grid units");
        for ch in ['0', 'A', 'k'] {
            let (a, b) = (disc.cell(ch).unwrap(), pack.cell(ch).unwrap());
            assert_eq!(
                (b.width, b.height, b.advance),
                (
                    a.width * factor,
                    a.height * factor,
                    a.advance * factor as f32
                ),
                "{name} {ch:?}: the same glyph on a {factor}x atlas"
            );
        }
    }
}

#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn a_pack_that_does_not_name_the_discs_serial_is_not_used_and_says_so() {
    let Some(dir) = pack_dir() else { return };
    let (Some(plain), Some(other)) = (
        load(&dir, false, None),
        load(&dir, true, Some("UCUS98712 = textures.ini")),
    ) else {
        return;
    };
    assert_eq!(
        sizes(&plain),
        sizes(&other),
        "another game's pack changes nothing"
    );
    assert!(
        other
            .report
            .iter()
            .any(|line| line.starts_with("texture pack not used: pulse pack")
                && line.contains("UCES-00465")),
        "{:#?}",
        other.report
    );
    assert!(oag_texture::replacer::active().is_none());
}

/// The player's skinned hull draws the pack's picture in every slot the skin file paints. The
/// disc's blocks are 128 pixels a side (64 for the fourth) and the pack's are larger.
#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn a_pack_that_is_on_draws_both_skins_of_a_hull() {
    let Some(dir) = pack_dir() else { return };
    for skin in ["Alternative", "Eliminator"] {
        let (Some(off), Some(on)) = (
            load_flying(&dir, false, None, Some(skin)),
            load_flying(&dir, true, None, Some(skin)),
        ) else {
            return;
        };
        let widths = |loaded: &race::Loaded| -> Vec<(String, u32)> {
            loaded.liveries[0]
                .hull
                .textures
                .iter()
                .flatten()
                .filter(|t| oag_mesh::mesh::ship_skin::slot_of(&t.label).is_some())
                .map(|t| (t.label.clone(), t.width))
                .collect()
        };
        let (off, on) = (widths(&off), widths(&on));
        assert_eq!(off.len(), 4, "{skin}: {off:?}");
        assert!(
            off.iter()
                .zip(&on)
                .all(|((_, disc), (_, pack))| pack > disc && pack % disc == 0),
            "{skin}: every painted slot is the pack's larger picture: {off:?} against {on:?}"
        );
    }
}

/// Pure's gauge frame is a model drawn flat into the sheet. With a pack on it is drawn as finely
/// as the pack's picture, so lines thinner than one of the disc's pixels, the `KM/H` among them,
/// stay whole; its place and size on the screen are the disc's.
#[test]
#[ignore = "needs pure-psp-eu.chd and the Pure pack"]
fn a_pack_that_is_on_draws_pures_gauge_at_its_own_size_and_off_changes_nothing() {
    const OUTLINE: &str = "Data\\HUD\\Bar_outline_1.vex";
    let Some(dir) = named_pack_dir(PURE_PACK) else {
        return;
    };
    let Some(image) = oag_testdata::image("data/images/pure-psp-eu.chd") else {
        return;
    };
    let load = |with_pack: bool| {
        let dir = dir.clone();
        let finder = with_pack.then(|| {
            race::texture_pack::Finder(Arc::new(move |_title, _platform| {
                let ini = std::fs::read_to_string(dir.join("textures.ini")).unwrap();
                vec![
                    Replacements::new("pure pack", &ini, Box::new(Dir(dir.clone())))
                        .map(Arc::new)
                        .map_err(|why| why.to_string()),
                ]
            }))
        });
        race::load(&race::Options {
            source: image.display().to_string(),
            find_texture_packs: finder,
            no_effects: true,
            ..race::Options::default()
        })
        .expect("loading the race")
    };
    let (off, on) = (load(false), load(true));
    let (disc, pack) = (
        off.hud.sheet.get(OUTLINE).expect("the frame, disc"),
        on.hud.sheet.get(OUTLINE).expect("the frame, pack"),
    );
    assert_eq!(disc.scale, [1.0, 1.0]);
    assert_eq!(pack.scale, [8.0, 8.0], "a 2048 wide picture for a 256 one");
    assert_eq!((disc.width, disc.height), (pack.width, pack.height));
    assert_eq!(disc.quad_extent, pack.quad_extent);
}
