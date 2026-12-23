//! Wipeout 2048's canvas labels on the campaign maps. The single-player map's
//! season cards are the three
//! `<CanvasLabel>`s `2048SeasonText`, `2049SeasonText` and `2050SeasonText`,
//! each a 14 x 3 block of lattice cells the canvas paints a crop of
//! `canvasTexture.gxt` onto
//! (`docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`,
//! "The season cards"); the HD and Fury maps draw their own wordmarks instead.
//! Needs the EU package under `data/extracted/vita/PCSF00007`.

use std::path::{Path, PathBuf};

use oag_game::boot;
use oag_ui::frontend::{self, canvas_cells};

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

fn options(source: &Path) -> boot::Options {
    boot::Options {
        language: Some("English".to_string()),
        source: source.display().to_string(),
        dlc: Vec::new(),
        leg: frontend::Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(oag_game::INTRO_FRAMES_NEEDED),
        no_video: true,
        find_texture_packs: None,
    }
}

/// The atlas as RGBA, and the cards the disc's own front end authors.
fn disc() -> Option<(Vec<u8>, u32, u32, Vec<canvas_cells::Card>)> {
    let source = source()?;
    let (shell, mut archives, title) = boot::load_shell(&options(&source)).expect("the shell");
    let touch = title
        .front_end
        .and_then(|front_end| front_end.touch.as_ref())
        .expect("a touch front end");
    let screen = shell
        .screens
        .by_name(touch.canvas_screen)
        .expect("the canvas screen");
    let cards = canvas_cells::season_cards(&screen.canvas_labels);
    let blob = archives
        .read_name(touch.canvas_texture)
        .expect("canvasTexture.gxt");
    let gxt = oag_texture::gxt::Gxt::parse(&blob).expect("a .gxt");
    let texture = gxt.only().expect("one texture");
    let rgba: Vec<u8> = texture
        .to_rgba(&blob)
        .expect("decodes")
        .into_iter()
        .flatten()
        .collect();
    Some((
        rgba,
        u32::from(texture.width),
        u32::from(texture.height),
        cards,
    ))
}

/// Pixels of an RGBA image whose blue exceeds red by 40 (the cards' ink).
fn ink(rgba: &[u8]) -> usize {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 0 && i32::from(p[2]) > i32::from(p[0]) + 40 && p[0] < 140)
        .count()
}

/// Every card's cells resolve to rectangles inside the decoded atlas, and the
/// 2048 card's crop is where the disc authors it: 14 x 3 cells at (51, 29), the
/// atlas from `v` = 0.4785, holding the wordmark's ink.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_season_cards_resolve_to_atlas_rectangles_decoded_from_the_disc() {
    let Some((atlas, width, height, cards)) = disc() else {
        return;
    };
    assert_eq!((width, height), (2048, 2048));
    let names: Vec<&str> = cards.iter().map(|card| card.name.as_str()).collect();
    assert_eq!(
        names,
        ["2048SeasonText", "2049SeasonText", "2050SeasonText"]
    );
    let first = &cards[0];
    assert_eq!((first.cell, first.size), ((51, 29), (14, 3)));
    assert_eq!(first.origin, (0.0, 0.478_515_63));
    assert_eq!(first.linked_event, None);
    assert_eq!(
        cards[1].linked_event.as_deref(),
        Some("2049 - Event 1"),
        "the 2049 card waits on its season's first event"
    );
    for card in &cards {
        let shifts = canvas_cells::card_shifts(card);
        assert_eq!(shifts.len(), 42, "{}: 14 x 3 cells", card.name);
        // The union of the cells' shifted triangles, in atlas pixels.
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (cell, shift) in &shifts {
            let at = [shift[0] * width as f32, shift[1] * height as f32];
            // The cell's own atlas triangle: apex up spans x 14..107, apex down 60..155.
            let (left, right) = if canvas_cells::is_up(*cell) {
                (14.0, 107.0)
            } else {
                (60.0, 155.0)
            };
            low = [low[0].min(at[0] + left), low[1].min(at[1] + 40.0)];
            high = [high[0].max(at[0] + right), high[1].max(at[1] + 122.0)];
        }
        assert!(
            low[0] >= 0.0 && low[1] >= 0.0 && high[0] <= width as f32 && high[1] <= height as f32,
            "{}: the crop {low:?}..{high:?} lies in the atlas",
            card.name
        );
        let inked = {
            let (x0, y0, x1, y1) = (low[0] as u32, low[1] as u32, high[0] as u32, high[1] as u32);
            (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let at = ((y * width + x) * 4) as usize;
                    i32::from(atlas[at + 2]) > i32::from(atlas[at]) + 40 && atlas[at] < 140
                })
                .count()
        };
        assert!(
            inked > 2000,
            "{}: {inked} ink pixels in its crop",
            card.name
        );
        let picture = canvas_cells::bake_card(&atlas, width, height, card).expect("bakes");
        assert!(
            ink(&picture.rgba) > 1500,
            "{}: the baked picture carries the card's ink",
            card.name
        );
    }
}

/// The opening map of a profile that has not reached 2049 draws 2048's card and
/// not the others, at the cells the disc places it.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/ and a GPU adapter"]
fn the_season_2048_card_is_drawn_on_the_map() {
    let Some(source) = source() else { return };
    let pixels = shoot(&source, "map:2048 - Event 1");
    // The card's wordmark sits left of the first tile and above the lattice's
    // rings: frame 12 of the original has about 16,000 ink pixels there.
    let mut inked = 0;
    for y in 150..300_usize {
        for x in 0..420_usize {
            let at = (y * 960 + x) * 4;
            let p = &pixels[at..at + 4];
            if i32::from(p[2]) > i32::from(p[0]) + 40 && p[0] < 140 {
                inked += 1;
            }
        }
    }
    assert!(inked > 8000, "the card's ink: {inked} pixels");
}

/// A still of `until` at 960 x 544 on a fresh profile, as RGBA bytes.
fn shoot(source: &Path, until: &str) -> Vec<u8> {
    shoot_with(source, until, "")
}

fn shoot_with(source: &Path, until: &str, saved: &str) -> Vec<u8> {
    let scratch = oag_testdata::scratch::dir("season-card");
    let records = scratch.join("config/oag");
    std::fs::create_dir_all(&records).expect("creating the scratch directory");
    std::fs::write(records.join("records.toml"), saved).expect("writing the records");
    std::fs::write(
        records.join("settings.toml"),
        "[dev]\nunlock_everything = false\n",
    )
    .expect("writing the settings");
    let out = scratch.join("map.png");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_oag-game"))
        .arg(source)
        .args(["--until", until, "--press", "cross", "--ticks", "150"])
        .args([
            "--no-audio",
            "--no-soundtrack",
            "--no-effects",
            "--no-video",
            "--size",
            "960x544",
        ])
        .arg("--screenshot")
        .arg(&out)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("OAG_MODS", scratch.join("no-mods"))
        .status()
        .expect("running oag-game");
    assert!(status.success(), "oag-game --until {until}");
    let png = std::fs::read(&out).expect("reading the screenshot");
    pixels_of(&png)
}

/// The RGBA bytes of a screenshot, `960 x 544`.
fn pixels_of(png: &[u8]) -> Vec<u8> {
    let image = oag_texture::replacer::decode_png(png).expect("the screenshot is a PNG");
    assert_eq!(
        (image.width as usize, image.height as usize),
        (960, 544),
        "the frame's size"
    );
    image.rgba
}

/// The HD and Fury maps draw nine canvas labels of their own, the eight group
/// wordmarks and the campaign's title, cut from `canvasTextureHD.gxt`
/// (`docs/ghidra/functions/vita-2048-eu-v104/campaign-map-projection.md`,
/// "The downloadable campaigns' labels"). Every one resolves to a `<CanvasLabel>`
/// the front end authors and bakes with ink.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_downloadable_maps_labels_bake_off_their_atlas() {
    let Some(source) = source() else { return };
    let (shell, mut archives, title) = boot::load_shell(&options(&source)).expect("the shell");
    let touch = title
        .front_end
        .and_then(|front_end| front_end.touch.as_ref())
        .expect("a touch front end");
    let screen = shell
        .screens
        .by_name(touch.canvas_screen)
        .expect("the canvas screen");
    let add_ons = title.archives.add_ons;
    assert_eq!(add_ons.len(), 2, "the HD and Fury packs");
    for add_on in add_ons {
        let cards = canvas_cells::named_cards(&screen.canvas_labels, add_on.labels);
        assert_eq!(cards.len(), 9, "{}: every label is authored", add_on.tile);
        let blob = archives.read_name(add_on.label_atlas).expect("the atlas");
        let gxt = oag_texture::gxt::Gxt::parse(&blob).expect("a .gxt");
        let texture = gxt.only().expect("one texture");
        let rgba: Vec<u8> = texture
            .to_rgba(&blob)
            .expect("decodes")
            .into_iter()
            .flatten()
            .collect();
        for card in &cards {
            let picture = canvas_cells::bake_card(
                &rgba,
                u32::from(texture.width),
                u32::from(texture.height),
                card,
            )
            .unwrap_or_else(|| {
                panic!(
                    "{}: the crop is not inside the atlas: {:?}",
                    card.name, card
                )
            });
            let inked = picture
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 128 && saturated(p.as_slice()))
                .count();
            assert!(inked > 500, "{}: {inked} ink pixels", card.name);
        }
    }
}

/// A pixel whose channels are far apart: a wordmark's ink, not the grey lattice.
fn saturated(p: &[u8]) -> bool {
    let low = p[..3].iter().min().copied().unwrap_or(0);
    let high = p[..3].iter().max().copied().unwrap_or(0);
    high - low > 80
}

/// The nine medal hexagons, gold, silver, bronze by easy, medium, hard, sit at the
/// crops `Canvas3D_InitStaticConstants` (`0x81072a32`) writes and hold the metal's
/// colour: gold and bronze warm, silver neutral.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_medal_crops_bake_their_metal_off_the_hd_atlas() {
    let Some(source) = source() else { return };
    let (_, mut archives, title) = boot::load_shell(&options(&source)).expect("the shell");
    let add_on = &title.archives.add_ons[0];
    let expected: [[[f32; 2]; 3]; 3] = [
        [[0.11572, 0.43896], [0.32275, 0.39844], [0.53027, 0.43896]],
        [[0.0, 0.47803], [0.23096, 0.47803], [0.41504, 0.47803]],
        [[0.02344, 0.35889], [0.20752, 0.35889], [0.43848, 0.35889]],
    ];
    let blob = archives.read_name(add_on.label_atlas).expect("the atlas");
    let gxt = oag_texture::gxt::Gxt::parse(&blob).expect("a .gxt");
    let texture = gxt.only().expect("one texture");
    let rgba: Vec<u8> = texture
        .to_rgba(&blob)
        .expect("decodes")
        .into_iter()
        .flatten()
        .collect();
    let (width, height) = (u32::from(texture.width), u32::from(texture.height));
    for (grade, (rungs, want)) in add_on.tier_map.medals.iter().zip(expected).enumerate() {
        for (rung, (bits, want)) in rungs.iter().zip(want).enumerate() {
            let origin = bits.map(f32::from_bits);
            assert!(
                (origin[0] - want[0]).abs() < 1e-4 && (origin[1] - want[1]).abs() < 1e-4,
                "{grade} {rung}: {origin:?}"
            );
            let shape = oag_ui::frontend::canvas_glyph::tier_shape(origin);
            let picture = oag_ui::frontend::canvas_glyph::bake(&rgba, width, height, &shape, 0)
                .expect("an inked crop");
            let (mut red, mut blue, mut solid) = (0_u64, 0_u64, 0_u64);
            for p in picture.rgba.as_chunks::<4>().0 {
                if p[3] > 128 {
                    solid += 1;
                    red += u64::from(p[0]);
                    blue += u64::from(p[2]);
                }
            }
            assert!(solid > 5_000, "{grade} {rung}: {solid} opaque pixels");
            let warmth = (red as i64 - blue as i64) / solid as i64;
            match grade {
                1 => assert!(warmth.abs() < 10, "silver {rung}: {warmth}"),
                _ => assert!(warmth > 25, "grade {grade} {rung}: {warmth}"),
            }
        }
    }
}

/// A medal the profile holds on a cell reaches its node: the HD map draws the gold
/// hexagon over the first node, warm where an unmedalled one is grey.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/ and a GPU adapter"]
fn a_saved_medal_paints_its_node_on_the_downloadable_map() {
    let Some(source) = source() else { return };
    let records = "[[campaign]]\ntitle = \"wipeout 2048\"\ncell = \"grid0_3_1\"\n\
                   best_medal = \"gold\"\nbest_points = 1\nbest_difficulty = \"hard\"\n";
    let warm = |records: &str| {
        let pixels = shoot_with(&source, "map:grid0_3_1", records);
        // The first node's face, inside its cursor ring, where the map opens on it.
        (315..380_usize)
            .flat_map(|y| (480..545_usize).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let p = &pixels[(y * 960 + x) * 4..][..3];
                i32::from(p[0]) - i32::from(p[2]) > 25 && p[2] > 90
            })
            .count()
    };
    let (bare, medalled) = (warm(""), warm(records));
    assert!(bare < 100, "an unmedalled node is grey: {bare} warm pixels");
    assert!(medalled > 1000, "the gold hexagon: {medalled} warm pixels");
}

/// A card's picture leaves no clear hole inside it and no black clear texel
/// beside it: filtered above 1:1, either shows as an outline round the block.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_baked_card_draws_no_outline_above_the_native_size() {
    let Some((rgba, width, height, cards)) = disc() else {
        return;
    };
    assert_eq!(cards.len(), 3, "the three season cards");
    for card in &cards {
        let picture = canvas_cells::bake_card(&rgba, width, height, card).expect("a crop");
        let (w, h) = (picture.size.0 as i64, picture.size.1 as i64);
        let at = |x: i64, y: i64| {
            let i = ((y * w + x) * 4) as usize;
            &picture.rgba[i..i + 4]
        };
        for y in 0..h {
            for x in 0..w {
                if at(x, y)[3] > 0 {
                    continue;
                }
                let around: Vec<&[u8]> = [-1, 0, 1]
                    .into_iter()
                    .flat_map(|dy| [-1, 0, 1].map(|dx| (x + dx, y + dy)))
                    .filter(|&(nx, ny)| nx >= 0 && ny >= 0 && nx < w && ny < h)
                    .map(|(nx, ny)| at(nx, ny))
                    .filter(|p| p[3] > 0)
                    .collect();
                assert!(around.len() < 6, "{}: a clear hole at {x},{y}", card.name);
                if !around.is_empty() && around.iter().all(|p| p[..3] != [0, 0, 0]) {
                    assert_ne!(
                        at(x, y)[..3],
                        [0, 0, 0],
                        "{}: a black clear texel at {x},{y}",
                        card.name
                    );
                }
            }
        }
    }
}

/// The HD and Fury maps, opened on their first cells, show their group's
/// wordmark over it (`UPLIFT` in cyan, `BLITZED` in dark red) and no season
/// card (the navy `A-G-R 2048` the single-player map draws).
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/ and a GPU adapter"]
fn the_downloadable_maps_draw_their_wordmarks_and_no_season_card() {
    let Some(source) = source() else { return };
    // Where each map's first wordmark lands at this size, and the colour it is.
    type Ink = fn(&[u8]) -> bool;
    let cyan: Ink = |p| p[1] > 170 && i32::from(p[2]) > i32::from(p[0]) + 50;
    let red: Ink = |p| i32::from(p[0]) > i32::from(p[1]) + 60 && p[1] < 120;
    for (cell, (xs, ys), ink, glyph, stripes) in [
        (
            "grid0_3_1",
            (240..445_usize, 258..308_usize),
            cyan,
            (284..294_usize, 422..462_usize),
            (228..268_usize, 405..465_usize),
        ),
        (
            "grid8_3_1",
            (318..500, 163..205),
            red,
            (376..386, 373..413),
            (318..360, 400..460),
        ),
    ] {
        let pixels = shoot(&source, &format!("map:{cell}"));
        let count = |xs: std::ops::Range<usize>, ys: std::ops::Range<usize>, ink: Ink| {
            ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
                .filter(|&(x, y)| ink(&pixels[(y * 960 + x) * 4..][..4]))
                .count()
        };
        let wordmark = count(xs, ys, ink);
        assert!(
            wordmark > 1500,
            "{cell}: the wordmark's ink: {wordmark} pixels"
        );
        // Where the season card sat, left of the first cells.
        let navy: Ink = |p| p[1] < 140 && i32::from(p[2]) > i32::from(p[0]) + 40;
        let card = count(60..270, 240..390, navy);
        assert!(card < 200, "{cell}: {card} pixels of the season card");
        // The first node's mode glyph is the HD infinity, which reaches further
        // left than the stopwatch the native art has at the same place.
        let white: Ink = |p| p[0] > 249 && p[1] > 249 && p[2] > 249;
        let (xs, ys) = glyph;
        let glyph = count(xs, ys, white);
        assert!(
            glyph > 100,
            "{cell}: the node's glyph: {glyph} white pixels"
        );
        // The striped ring cells left of it.
        let stripe: Ink = |p| i32::from(p[2]) - i32::from(p[0]) > 25 && p[0] > 60 && p[0] < 200;
        let (xs, ys) = stripes;
        let stripes = count(xs, ys, stripe);
        assert!(stripes > 300, "{cell}: {stripes} striped ring pixels");
        // The badge strip's HD class emblem: cyan lettering on navy.
        let lettering: Ink = |p| p[1] > 170 && p[2] > 200 && p[0] < 130;
        let badge = count(764..800, 24..52, lettering);
        assert!(badge > 100, "{cell}: {badge} pixels of the HD emblem");
    }
}
