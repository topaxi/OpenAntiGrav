//! Each title's save icon reaches the front end's sheet as the boot builds it
//! (`docs/ui/save-notice.md`, "The icon").
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^save_icon_ground_truth::/)'
//! ```

use oag_game::boot;

const PROFILE: &str = "save-icon/profile";
const GHOST: &str = "save-icon/ghost";

/// The extracted 2048 package: a `.pkg` of it is not read in place.
fn vita() -> Option<std::path::PathBuf> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/extracted/vita/PCSF00007");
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

const RACE: &str = "save-icon/race";

/// The front end's sheet as the boot builds it for `source`.
fn sheet(source: std::path::PathBuf) -> oag_hud::sprite::Sheet {
    let options = boot::Options {
        source: source.display().to_string(),
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::default(),
        language: None,
        movie: None,
        audio_cache: oag_testdata::scratch::cache("save-icon-audio"),
        extent: oag_game::movie::Extent::Whole,
        no_video: true,
        find_texture_packs: None,
    };
    let (shell, _archives, _title) =
        boot::load_shell(&options).unwrap_or_else(|e| panic!("{}: {e:#}", source.display()));
    shell.sprites
}

/// The size of each icon entry the boot put in the sheet for `source`.
fn icons(source: Option<std::path::PathBuf>) -> Option<[Option<(u32, u32)>; 2]> {
    let sheet = sheet(source?);
    Some([PROFILE, GHOST].map(|src| sheet.get(src).map(|placed| (placed.width, placed.height))))
}

/// The pixels of the entry `src`, row by row.
fn pixels(sheet: &oag_hud::sprite::Sheet, src: &str) -> Vec<[u8; 4]> {
    let placed = sheet
        .get(src)
        .unwrap_or_else(|| panic!("{src} in the sheet"));
    assert_eq!((placed.width, placed.height), (64, 64), "{src}");
    (placed.y..placed.y + 64)
        .flat_map(|y| {
            let start = (y * sheet.width + placed.x) as usize * 4;
            sheet.rgba[start..start + 64 * 4].as_chunks::<4>().0
        })
        .copied()
        .collect()
}

#[test]
#[ignore = "needs the Pulse and Pure PSP disc images under data/images/"]
fn pulse_psp_draws_the_stick_its_disc_ships_in_both_colours() {
    let Some(pure) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let shape: Vec<u8> = pixels(&sheet(pure), PROFILE).iter().map(|p| p[3]).collect();
    for name in ["pulse-psp-eu.chd", "pulse-psp-usa.chd"] {
        let Some(image) = oag_testdata::image(name) else {
            continue;
        };
        let sheet = sheet(image);
        for (src, white) in [(PROFILE, [51, 166, 185, 255]), (RACE, [16, 172, 208, 255])] {
            let drawn = pixels(&sheet, src);
            assert!(
                drawn.contains(&white),
                "{name} {src}: the white takes the tint"
            );
            assert!(
                drawn.iter().map(|p| p[3]).eq(shape.iter().copied()),
                "{name} {src}: the picture Pure's program holds"
            );
        }
        assert!(sheet.get(GHOST).is_none(), "{name}");
    }
}

#[test]
#[ignore = "needs a Pulse PS2 disc image under data/images/"]
fn pulse_ps2_draws_its_memory_stick_on_the_backing() {
    let Some([Some((width, height)), None]) = icons(oag_testdata::image("pulse-ps2-eu.chd")) else {
        panic!("the model's card on the backing, and no ghost's");
    };
    assert_eq!(width, height);
    assert!(width > 128, "the disc's texels on a backing: {width}");
}

#[test]
#[ignore = "needs the Pure disc images under data/images/"]
fn pure_draws_the_memory_stick_of_its_program() {
    for name in ["pure-psp-eu.chd", "pure-psp-usa.chd"] {
        let Some(icons) = icons(oag_testdata::image(name)) else {
            continue;
        };
        assert_eq!(icons, [Some((64, 64)), None], "{name}");
    }
}

#[test]
#[ignore = "needs an HD/Fury disc image under data/images/"]
fn hd_draws_the_cell_of_what_is_saved() {
    let Some([Some(profile), Some(ghost)]) = icons(oag_testdata::image("hdfury-ps3-eu-dec.iso"))
    else {
        panic!("both cells of saveIcons.gtf");
    };
    for (width, height) in [profile, ghost] {
        assert!(width > height && height > 32, "{width}x{height}");
    }
}

#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn vita_2048_draws_its_own_disc() {
    let Some(icons) = icons(vita()) else {
        return;
    };
    assert_eq!(icons, [Some((64, 64)), None]);
}

#[test]
#[ignore = "needs the Omega package under data/images/"]
fn omega_draws_its_own_disc() {
    let Some(icons) = icons(oag_testdata::image("omega-ps4-eu.pkg")) else {
        return;
    };
    assert_eq!(icons, [Some((64, 64)), None]);
}
