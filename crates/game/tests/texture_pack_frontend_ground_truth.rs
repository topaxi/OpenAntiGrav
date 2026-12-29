//! A PPSSPP texture pack is drawn in the front end's faces and pictures, as it already is in the
//! race HUD's.
//!
//! **`#[ignore]`d and never run in CI.** Needs `pulse-psp-eu.chd` or `pure-psp-eu.chd` and that
//! title's pack (`just fetch-texture-packs`); skips when either is absent.
//!
//! The pack is switched on through [`boot::Options::find_texture_packs`], the one door the
//! composition root uses, and what it changed is read off the faces the boot built: a
//! replaced face's atlas is the picture's size and each of its texels counts `1/f` grid units
//! (`oag_ui::font::Atlas::from_replaced_font`), a disc face's is the `.fnt`'s and counts one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use oag_game::boot;
use oag_game::campaign::pure_art::Player;
use oag_game::loading::Assets;
use oag_raceplay::campaign::pure_art::{Fills, Key};
use oag_raceplay::texture_pack::Finder;
use oag_texture::replacer::{Files, Replacements};

struct Dir(PathBuf);

impl Files for Dir {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(name)).ok()
    }
}

fn pack_dir(name: &str) -> Option<PathBuf> {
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

fn finder(dir: &Path) -> Finder {
    let dir = dir.to_path_buf();
    Finder(Arc::new(move |_title, _platform| {
        let ini = std::fs::read_to_string(dir.join("textures.ini")).unwrap();
        vec![
            Replacements::new("test pack", &ini, Box::new(Dir(dir.clone())))
                .map(Arc::new)
                .map_err(|why| why.to_string()),
        ]
    }))
}

/// The front end's shell for `image`, the pack on when `pack` names one.
fn shell(image: &str, pack: Option<&Path>) -> Option<boot::Shell> {
    shell_with(image, pack.map(finder))
}

fn shell_with(image: &str, find_texture_packs: Option<Finder>) -> Option<boot::Shell> {
    let image = oag_testdata::image(image)?;
    let options = boot::Options {
        source: image.display().to_string(),
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::default(),
        language: None,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(1),
        no_video: true,
        find_texture_packs,
    };
    let (shell, _archives, _title) = boot::load_shell(&options).expect("the shell");
    Some(shell)
}

fn faces(shell: &boot::Shell) -> Vec<&oag_ui::font::Atlas> {
    std::iter::once(&shell.font)
        .chain(shell.menu_font.as_ref())
        .chain(shell.title_font.as_ref())
        .chain(shell.buttons_font.as_ref())
        .collect()
}

fn from_pack(shell: &boot::Shell) -> Vec<&String> {
    shell
        .report
        .iter()
        .filter(|line| line.contains("from the texture pack"))
        .collect()
}

#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn a_pack_that_is_on_draws_the_front_ends_default_face_and_off_changes_nothing() {
    let Some(dir) = pack_dir("WipEout-Pulse-Upscale-Version") else {
        return;
    };
    let (Some(off), Some(on)) = (
        shell("data/images/pulse-psp-eu.chd", None),
        shell("data/images/pulse-psp-eu.chd", Some(&dir)),
    ) else {
        return;
    };
    assert!(
        !off.report.iter().any(|line| line.contains("texture pack")),
        "off says nothing of a pack: {:#?}",
        off.report
    );
    assert!(
        faces(&off)
            .iter()
            .all(|face| (face.texel_scale - 1.0).abs() < f32::EPSILON),
        "off draws the disc's faces"
    );
    assert!(
        from_pack(&on)
            .iter()
            .any(|line| line.starts_with("font ") && line.contains("pulse_text")),
        "the default face (`pulse_text.fnt`) is drawn from the pack: {:#?}",
        on.report
    );
    assert!(
        on.font.width > off.font.width && on.font.texel_scale < 1.0,
        "the default face is the pack's picture at {}x{}, each texel {} grid units",
        on.font.width,
        on.font.height,
        on.font.texel_scale
    );
    // A face keeps its size on screen and its line: only its texels grow.
    assert!((on.font.line_height - off.font.line_height).abs() < f32::EPSILON);
    assert!(
        oag_texture::replacer::active().is_some(),
        "the pack stays on for the session, so a menu's models draw it"
    );
}

#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn every_face_the_pack_names_is_drawn_from_it_and_keeps_its_line_height() {
    let Some(dir) = pack_dir("WipEout-Pulse-Upscale-Version") else {
        return;
    };
    let (Some(off), Some(on)) = (
        shell("data/images/pulse-psp-eu.chd", None),
        shell("data/images/pulse-psp-eu.chd", Some(&dir)),
    ) else {
        return;
    };
    let (off, on) = (faces(&off), faces(&on));
    assert_eq!(off.len(), on.len());
    for (disc, pack) in off.iter().zip(&on) {
        assert!(
            (disc.line_height - pack.line_height).abs() < f32::EPSILON,
            "a face keeps its line height"
        );
        assert!(
            pack.width >= disc.width,
            "a face's picture is never smaller than the disc's atlas"
        );
    }
    assert!(
        on.iter().filter(|face| face.texel_scale < 1.0).count() >= 2,
        "more than one of the front end's faces is the pack's"
    );
}

/// The side every backend we draw on can make a texture (wgpu's default limit, which the web
/// and most phones are held to), and the Steam Deck's.
const SIDES: [u32; 2] = [8192, 16_384];

#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn no_face_a_pack_draws_is_taller_or_wider_than_a_device_can_make() {
    let Some(dir) = pack_dir("WipEout-Pulse-Upscale-Version") else {
        return;
    };
    let Some(on) = shell("data/images/pulse-psp-eu.chd", Some(&dir)) else {
        return;
    };
    for face in faces(&on) {
        eprintln!("face {}x{}", face.width, face.height);
        for side in SIDES {
            assert!(
                face.width <= side && face.height <= side,
                "a {}x{} face does not fit a device whose textures are {side} a side: {:#?}",
                face.width,
                face.height,
                on.report
            );
        }
    }
}

const ASSETS: &str = r"Data\FE\Images\pulse_assets.mip";

#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn a_pack_that_is_on_draws_the_front_ends_sheet_art_and_asks_for_the_larger_picture() {
    let Some(dir) = pack_dir("WipEout-Pulse-Upscale-Version") else {
        return;
    };
    let (Some(off), Some(on)) = (
        shell("data/images/pulse-psp-eu.chd", None),
        shell("data/images/pulse-psp-eu.chd", Some(&dir)),
    ) else {
        return;
    };
    assert_eq!(off.sprites.scale(ASSETS), [1.0, 1.0], "off: the disc's art");
    let [sx, sy] = on.sprites.scale(ASSETS);
    assert!(
        sx > 1.0 && sy > 1.0,
        "on: the pack's picture of {ASSETS} ({sx}x{sy}): {:#?}",
        on.report
    );
    // The layout's own pixels stay put: the placement keeps the disc's size.
    assert_eq!(
        on.sprites.get(ASSETS).unwrap().width,
        off.sprites.get(ASSETS).unwrap().width
    );
    // A frame mark cut off that picture is drawn where it was and samples the larger one.
    let marks = |shell: &boot::Shell| -> Vec<([f32; 4], [f32; 4])> {
        shell
            .frame
            .marks
            .iter()
            .filter_map(|draw| match draw {
                oag_ui::frontend::Draw::Sprite { rect, uv, .. } => Some((*rect, *uv)),
                _ => None,
            })
            .collect()
    };
    let (disc, pack) = (marks(&off), marks(&on));
    assert!(
        !disc.is_empty() && disc.len() == pack.len(),
        "{disc:?} against {pack:?}"
    );
    assert!(
        disc.iter().zip(&pack).any(|(disc, pack)| {
            disc.0 == pack.0 && (pack.1[2] - disc.1[2] * sx).abs() < 0.01 && pack.1[2] > disc.1[2]
        }),
        "a mark samples {sx}x the texels it did and draws the same rect: {disc:?} against {pack:?}"
    );
    for side in SIDES {
        assert!(
            on.sprites.width <= side && on.sprites.height <= side,
            "a {}x{} sheet does not fit a device whose textures are {side} a side",
            on.sprites.width,
            on.sprites.height
        );
    }
}

/// A pack that serves Pure and has no picture, ahead of `dir`'s.
fn behind_an_empty_pack(dir: &Path) -> Finder {
    let real = finder(dir);
    Finder(Arc::new(move |title, platform| {
        let ini =
            "[options]\nhash = xxh64\nignoreAddress = true\n[games]\nUCES00001 = textures.ini\n";
        let empty = Replacements::new("empty", ini, Box::new(Dir(PathBuf::new())))
            .map(Arc::new)
            .map_err(|why| why.to_string());
        std::iter::once(empty)
            .chain((real.0)(title, platform))
            .collect()
    }))
}

#[test]
#[ignore = "needs pure-psp-eu.chd and the Pure pack"]
fn every_pack_that_names_the_disc_stays_on_and_one_without_a_picture_leaves_it_to_the_next() {
    let Some(dir) = pack_dir("WipEout-Pure-HD-Texture-Pack") else {
        return;
    };
    let Some(on) = shell_with(
        "data/images/pure-psp-eu.chd",
        Some(behind_an_empty_pack(&dir)),
    ) else {
        return;
    };
    let names: Vec<_> = oag_texture::replacer::active()
        .expect("packs on")
        .packs()
        .iter()
        .map(|pack| pack.name().to_string())
        .collect();
    assert_eq!(names, ["empty", "test pack"], "{:#?}", on.report);
    let [sx, _] = on.sprites.scale(MENU_ART);
    assert!(
        sx > 1.0,
        "the second pack's picture is drawn: {:#?}",
        on.report
    );
}

const MENU_ART: &str = r"Data\FE\Images\FETextures.mip";

#[test]
#[ignore = "needs pure-psp-eu.chd and the Pure pack"]
fn pure_draws_a_packs_pictures_and_keeps_the_discs_faces_because_their_palette_moves() {
    let Some(dir) = pack_dir("WipEout-Pure-HD-Texture-Pack") else {
        return;
    };
    let (Some(off), Some(on)) = (
        shell("data/images/pure-psp-eu.chd", None),
        shell("data/images/pure-psp-eu.chd", Some(&dir)),
    ) else {
        return;
    };
    assert!(
        from_pack(&on).iter().all(|line| line.starts_with("image ")),
        "a runtime-palette title's faces are not asked of a pack: {:#?}",
        on.report
    );
    assert!(
        on.report
            .iter()
            .any(|line| line.contains("rewrites at run time")),
        "and the report says why: {:#?}",
        on.report
    );
    for (disc, pack) in faces(&off).iter().zip(faces(&on)) {
        assert_eq!(disc.width, pack.width);
        assert!((pack.texel_scale - 1.0).abs() < f32::EPSILON);
    }
    assert_eq!(
        off.sprites.scale(MENU_ART),
        [1.0, 1.0],
        "off: the disc's art"
    );
    let [sx, sy] = on.sprites.scale(MENU_ART);
    assert!(
        sx > 1.0 && sy > 1.0,
        "on: the menu's sheet draws the pack's {MENU_ART} ({sx}x{sy}): {:#?}",
        on.report
    );
    assert_eq!(
        on.sprites.get(MENU_ART).unwrap().width,
        off.sprites.get(MENU_ART).unwrap().width,
        "at the disc's size"
    );
    assert!(
        oag_texture::replacer::active().is_some(),
        "a Pure boot with a pack on leaves it on"
    );
    assert!(
        on.sprites.width.max(on.sprites.height) <= oag_texture::replacer::MAX_ATLAS_SIDE,
        "{}x{}",
        on.sprites.width,
        on.sprites.height
    );
}

/// The pictures of `Class Selection`'s Vector graph as the menu draws them, `(rect, uv)` each.
/// The art is read off the disc after the boot, into a sheet of its own.
fn class_art(finder: Option<Finder>) -> Option<Vec<([f32; 4], [f32; 4])>> {
    let image = oag_testdata::image("data/images/pure-psp-eu.chd")?;
    let options = boot::Options {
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
    let (shell, archives, title) = boot::load_shell(&options).expect("the shell");
    let files = title.campaign.flow.expect("Pure's chain");
    let mut player = Player::new(
        archives,
        shell.sprites.clone(),
        shell.screens.globals.clone().into_iter().collect(),
        shell.strings.clone(),
        (
            files.selection.to_string(),
            oag_tables::pure_flow::Step::Class.screen().to_string(),
        ),
        Fills::default(),
    );
    player.show(Some(Key::Class("Vector".to_string())));
    player.settle();
    player.advance(5.0);
    Some(
        player
            .draws(0.0)
            .into_iter()
            .filter_map(|draw| match draw {
                oag_ui::frontend::Draw::Sprite { rect, uv, .. } => Some((rect, uv)),
                _ => None,
            })
            .collect(),
    )
}

#[test]
#[ignore = "needs pure-psp-eu.chd and the Pure pack"]
fn pures_class_graph_draws_a_packs_pictures_at_the_discs_place_and_size() {
    let Some(dir) = pack_dir("WipEout-Pure-HD-Texture-Pack") else {
        return;
    };
    let (Some(disc), Some(pack)) = (class_art(None), class_art(Some(finder(&dir)))) else {
        return;
    };
    assert_eq!(disc.len(), pack.len(), "{disc:?} against {pack:?}");
    for (disc, pack) in disc.iter().zip(&pack) {
        assert_eq!(disc.0, pack.0, "drawn at the same place and size");
    }
    // The backdrop comes from the front end's sheet; the others only if the art's own sheet
    // asks the pack.
    let grown = disc
        .iter()
        .zip(&pack)
        .filter(|(disc, pack)| pack.1[2].abs() > disc.1[2].abs())
        .count();
    assert!(disc.len() >= 4, "{disc:?}");
    assert_eq!(
        grown,
        disc.len(),
        "a picture still samples the disc's: {disc:?} against {pack:?}"
    );
}

/// Pure's race load draws the pack's pictures: the sheet asks for them, and a replaced one
/// takes more texels than the disc's size says.
#[test]
#[ignore = "needs pure-psp-eu.chd and the Pure pack"]
fn pures_loading_screen_draws_a_packs_pictures() {
    let Some(dir) = pack_dir("WipEout-Pure-HD-Texture-Pack") else {
        return;
    };
    // The boot's shell switches the pack on for the session.
    if shell("data/images/pure-psp-eu.chd", Some(&dir)).is_none() {
        return;
    }
    let image = oag_testdata::image("data/images/pure-psp-eu.chd").expect("the shell opened it");
    let assets = Assets::load(
        &image.display().to_string(),
        &Default::default(),
        None,
        None,
    );
    let art = assets.art.as_ref().expect("Pure's pictures reach a sheet");
    assert_eq!(art.pictures.len(), 3, "{:?}", assets.notes);
    for picture in &art.pictures {
        assert!(
            picture.rect[2] > picture.size[0] && picture.rect[3] > picture.size[1],
            "{} still samples the disc's: {:?} for {:?}",
            picture.asset,
            picture.rect,
            picture.size
        );
    }
}

/// The checked-out packs are known by the title their `[games]` serials name, and the Pure
/// pack is not a candidate on Pulse (the warning `its [games] does not name UCES-00465` it
/// used to draw at every Pulse load).
#[test]
#[ignore = "needs the fetched Pulse and Pure packs"]
fn the_fetched_packs_are_each_offered_only_to_their_own_title() {
    let (Some(pulse), Some(pure)) = (
        pack_dir("WipEout-Pulse-Upscale-Version"),
        pack_dir("WipEout-Pure-HD-Texture-Pack"),
    ) else {
        return;
    };
    let base = pulse.parent().unwrap().to_path_buf();
    let enabled = [&pulse, &pure]
        .iter()
        .map(|dir| oag_mod::Mod::open(dir).unwrap().manifest.id)
        .collect();
    let switches = oag_game::settings::Mods {
        enabled,
        ..Default::default()
    };
    let mods = oag_game::mods::Mods::load_from(&[base], &switches).unwrap();
    let on = |title| {
        oag_game::texture_pack::packs_for(&mods, title, oag_assets::Platform::Psp)
            .into_iter()
            .map(|pack| pack.expect("a pack opens").name().to_string())
            .collect::<Vec<_>>()
    };
    let (on_pulse, on_pure) = (on(oag_pulse::TITLE), on(oag_pure::TITLE));
    assert!(on_pulse.iter().any(|n| n.contains("Pulse")), "{on_pulse:?}");
    assert!(!on_pulse.iter().any(|n| n.contains("Pure")), "{on_pulse:?}");
    assert!(on_pure.iter().any(|n| n.contains("Pure")), "{on_pure:?}");
    assert!(!on_pure.iter().any(|n| n.contains("Pulse")), "{on_pure:?}");
}

/// The front end's report for `image` with a Pulse pack (named by a PSP serial and a PS2 one)
/// in a mod search path of its own, switched on.
fn report_with_a_mod_pack(image: &str) -> Option<Vec<String>> {
    let image = oag_testdata::image(image)?;
    let base = oag_testdata::scratch::dir("pack-platform");
    let dir = base.join("Pulse Pack");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("textures.ini"),
        "[options]\nversion = 1\nhash = xxh64\nignoreAddress = true\n[games]\nUCES00465 = textures.ini\nSCES-54748 = textures.ini\n[hashes]\n",
    )
    .unwrap();
    let switches = oag_game::settings::Mods {
        enabled: ["ppsspp.pulse-pack".to_string()].into(),
        ..Default::default()
    };
    let mods = Arc::new(oag_game::mods::Mods::load_from(&[base.to_path_buf()], &switches).unwrap());
    let options = boot::Options {
        source: image.display().to_string(),
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::default(),
        language: None,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(1),
        no_video: true,
        find_texture_packs: Some(Finder(Arc::new(move |title, platform| {
            oag_game::texture_pack::packs_for(&mods, title, platform)
        }))),
    };
    let (shell, _archives, _title) = boot::load_shell(&options).expect("the shell");
    let _ = std::fs::remove_dir_all(&base);
    Some(shell.report)
}

#[test]
#[ignore = "needs pulse-psp-eu.chd and pulse-ps2-eu.chd"]
fn a_ppsspp_pack_is_chosen_on_a_psp_disc_and_skipped_without_a_warning_on_pulse_ps2() {
    let (Some(psp), Some(ps2)) = (
        report_with_a_mod_pack("data/images/pulse-psp-eu.chd"),
        report_with_a_mod_pack("data/images/pulse-ps2-eu.chd"),
    ) else {
        return;
    };
    assert!(
        psp.iter()
            .any(|line| line.starts_with("texture pack Pulse Pack")),
        "the PSP disc takes the pack: {psp:#?}"
    );
    assert!(
        !ps2.iter().any(|line| line.contains("texture pack")),
        "the PS2 disc says nothing of a pack, least of all an absence: {ps2:#?}"
    );
}

/// The widest side of each texture slot of the menu's Assegai hull, read as the Ship Select
/// preview reads it, after a boot with `finder`.
fn menu_hull(image: &Path, finder: Option<Finder>) -> Vec<Option<(u32, u32)>> {
    let options = boot::Options {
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
    let (_, mut archives, title) = boot::load_shell(&options).expect("the shell");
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
        .collect()
}

#[test]
#[ignore = "needs pulse-psp-eu.chd and the Pulse pack"]
fn the_menus_hull_draws_the_pack_while_it_is_on_and_the_discs_once_switched_off() {
    let Some(dir) = pack_dir("WipEout-Pulse-Upscale-Version") else {
        return;
    };
    let Some(image) = oag_testdata::image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    // The order a player makes: on, off on the MODS page (the finder finds no pack), on again.
    let off: Option<Finder> = Some(Finder(Arc::new(|_, _| Vec::new())));
    let disc = menu_hull(&image, None);
    let on = menu_hull(&image, Some(finder(&dir)));
    let switched_off = menu_hull(&image, off);
    let again = menu_hull(&image, Some(finder(&dir)));
    let grown = disc
        .iter()
        .zip(&on)
        .filter(|(d, p)| matches!((d, p), (Some(d), Some(p)) if p.0 > d.0))
        .count();
    assert!(grown > 0, "no hull texture grew: {disc:?} against {on:?}");
    assert_eq!(switched_off, disc, "off draws the disc's own");
    assert_eq!(again, on, "on again draws the pack's");
}
