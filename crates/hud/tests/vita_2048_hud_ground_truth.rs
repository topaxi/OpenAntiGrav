//! Composes Wipeout 2048's own 25 HUD layouts and checks what came out.
//!
//! **`#[ignore]`d and never run in CI.** It needs the decrypted Vita package
//! extracted with `oag-unpack`, which this project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md` for how
//! `data/extracted/vita/PCSF00007` gets populated.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-hud --run-ignored all \
//!     -E 'test(/^vita_2048_hud_ground_truth::/)'
//! ```
//!
//! # This file stops at the layout, not the pixels
//!
//! `crates/raceplay/tests/hd_hud_ground_truth.rs` has a check
//! (`every_sprite_s_source_rectangle_fits_inside_the_texture_it_names`) that
//! decodes every texture a layout names and checks the composed sprite
//! rectangles fit inside it. `oag_texture::gxt` can do the equivalent now -
//! see `crates/formats/tests/gxt_ground_truth.rs`, which decodes real HUD
//! textures and renders them - but composing this title's rectangles against
//! decoded `.gxt` dimensions is not written here yet. This file stops at
//! "every reference resolves to a shipped entry", which is as far as
//! [`oag_assets::Archives::read_texture`]'s own evidence goes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn source() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007/base");

    if path.exists() {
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

fn open() -> Option<oag_assets::Archives> {
    let source = source()?;
    oag_2048::open(&source.display().to_string()).ok()
}

fn composed(archives: &mut oag_assets::Archives, root: &str) -> oag_hud::Composed {
    let mut read = |path: &str| archives.read_name(path).ok();
    oag_hud::compose(root, &mut read).unwrap_or_else(|| panic!("composing {root}"))
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_package_ships_the_25_roots_the_title_carries_plus_one_split_screen() {
    let Some(source) = source() else {
        return;
    };
    let psarc_path = source.join("PSP2/data.psarc");
    let archive = oag_assets::psarc::Archive::open_file(&psarc_path)
        .unwrap_or_else(|e| panic!("opening {}: {e}", psarc_path.display()));

    let mut found: Vec<String> = archive
        .paths()
        .iter()
        .filter(|p| p.to_ascii_lowercase().ends_with("_hud.xml"))
        .cloned()
        .collect();
    found.sort();

    assert_eq!(found.len(), 26, "shipped *_HUD.xml documents: {found:?}");

    let split_screen: Vec<&String> = found
        .iter()
        .filter(|p| p.to_ascii_lowercase().contains("splitscreen"))
        .collect();
    assert_eq!(
        split_screen,
        vec!["data/xml/SplitScreenZone_hud/Zone_HUD.xml"],
        "expected exactly the one split-screen Zone HUD, left out of ROOTS"
    );

    let mut named: Vec<String> = oag_2048::hud::ROOTS
        .iter()
        .map(|p| p.replace('\\', "/").to_ascii_lowercase())
        .collect();
    named.sort();
    let mut shipped_non_split: Vec<String> = found
        .iter()
        .filter(|p| !p.to_ascii_lowercase().contains("splitscreen"))
        .map(|p| p.to_ascii_lowercase())
        .collect();
    shipped_non_split.sort();
    assert_eq!(
        named, shipped_non_split,
        "oag_2048::hud::ROOTS and the archive's own manifest disagree"
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn every_root_composes_with_nothing_missing_and_nothing_skipped() {
    let Some(mut archives) = open() else {
        return;
    };
    for &root in oag_2048::hud::ROOTS {
        let out = composed(&mut archives, root);
        assert!(
            out.missing.is_empty(),
            "{root}: includes that did not resolve: {:?}",
            out.missing
        );
        assert!(
            out.layout.skipped.is_empty(),
            "{root}: widgets the parser did not model: {:?}",
            out.layout.skipped
        );
    }
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn every_texture_reference_resolves_once_the_extension_rule_applies() {
    let Some(mut archives) = open() else {
        return;
    };
    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    for &root in oag_2048::hud::ROOTS {
        for sprite in composed(&mut archives, root).layout.sprites {
            *uses.entry(sprite.src).or_default() += 1;
        }
    }

    assert_eq!(uses.len(), 19, "distinct texture references: {uses:?}");

    for (reference, count) in &uses {
        assert!(
            archives.resolve_texture(reference).is_some(),
            "{reference} ({count} sprites) resolves to no entry on the disc"
        );
    }
}

/// Every layout that authors a reticle at all names it as `<Image>` sprites,
/// never `<Mode3D><Model>` widgets - the evidence
/// `oag_2048::hud::ART::sights` rests on.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn no_layout_authors_a_mode3d_reticle() {
    let Some(mut archives) = open() else {
        return;
    };
    for &root in oag_2048::hud::ROOTS {
        let out = composed(&mut archives, root);
        assert!(
            out.layout.models.is_empty(),
            "{root}: unexpected Mode3D models: {:?}",
            out.layout.models
        );
    }
}

/// Every `MissileSight*`/`LeachBeamSight*` widget `oag_2048::hud::ART::sights`
/// names is authored by at least one layout, on the same terms
/// `hd_hud_ground_truth.rs` checks `oag_hd::hud::ALWAYS_ON` against.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn every_named_sight_widget_is_authored_by_at_least_one_layout() {
    let Some(mut archives) = open() else {
        return;
    };
    let oag_title::hud::Sights::Concentric {
        seeking, locked, ..
    } = oag_2048::hud::ART.sights
    else {
        panic!("oag_2048::hud::ART::sights is no longer Concentric - update this test");
    };

    let mut authored: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for &root in oag_2048::hud::ROOTS {
        for sprite in composed(&mut archives, root).layout.sprites {
            authored.insert(sprite.name);
        }
    }

    for name in seeking.iter().chain(*locked) {
        assert!(
            authored.contains(*name),
            "{name}: not authored by any of the 25 composed layouts"
        );
    }
}

/// `oag_2048::hud::ART::sights`'s `leach` set is authored too, and no layout
/// authors a `LeachBeamSight*LockedOn*` widget - the same data-only check
/// `oag_hd::hud::ART`'s own `leach` field rests on
/// (`crates/raceplay/tests/lock_sight_ground_truth.rs`'s
/// `no_hd_layout_authors_a_leachbeam_lockedon_widget`), since no Vita3K
/// exists here to check a frame against.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_leachbeams_four_widgets_are_authored_and_have_no_lockedon_counterpart() {
    let Some(mut archives) = open() else {
        return;
    };
    let oag_title::hud::Sights::Concentric { leach, .. } = oag_2048::hud::ART.sights else {
        panic!("oag_2048::hud::ART::sights is no longer Concentric - update this test");
    };
    let names = leach.expect("oag_2048::hud::ART's leach set is None");

    let mut all_leach: BTreeMap<String, (String, [f32; 4], [f32; 4])> = BTreeMap::new();
    for &root in oag_2048::hud::ROOTS {
        for sprite in composed(&mut archives, root).layout.sprites {
            if sprite.name.starts_with("LeachBeamSight") {
                all_leach.entry(sprite.name.clone()).or_insert((
                    sprite.src.clone(),
                    sprite.rect,
                    sprite.color,
                ));
            }
        }
    }
    for (name, (src, rect, color)) in &all_leach {
        println!("2048 {name}: src={src:?} rect={rect:?} color={color:?}");
    }

    for name in names {
        assert!(
            all_leach.contains_key(name),
            "{name}: not authored by any of the 25 composed layouts"
        );
    }
    assert!(
        !all_leach.keys().any(|n| n.contains("LockedOn")),
        "a LeachBeamSight*LockedOn* widget exists after all: {all_leach:?}"
    );
}

/// The role-name fix `oag_title::HudArt::hud_font_role` exists for: this
/// title's own language plugins resolve `oag_2048::hud::ART::hud_font_role`
/// (`"2048HUD"`) to the real, decodable HUD face - not the 5x7 fallback, and
/// not a leftover entry from a plugin that never shipped one.
///
/// Regression pin for `crates/raceplay/src/hud.rs::hud_font` reading the
/// *title's own* role through `oag_title::Title::hud_art` rather than the
/// shared `oag_ui::language::roles::HUD` literal every other title's own
/// plugin happens to also spell. Before that change, `hud_font` asked every
/// source for the literal `"HUD"`; none of 2048's seventeen plugins fill it
/// except two leftovers - `korean` and `traditionalchinese`, each naming a
/// `Data\FE\Fonts\PulseHud.fnt`/`koreanHudSmall.fnt` this title's own archive
/// does not carry - so a first-match search across every loaded plugin
/// (`korean` sorts ahead of `english` in `oag_2048::frontend::FRONT_END`'s
/// alphabetised plugin list) picked up a dangling reference and fell back to
/// 5x7 regardless of which language the player chose.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_resolved_hud_font_is_2048_huds_own_face_not_a_leftover_or_the_fallback() {
    let Some(source) = source() else {
        return;
    };
    let mut report = Vec::new();
    let mut archives = oag_2048::open(&source.display().to_string()).expect("opening 2048");
    let plugins = oag_2048::TITLE
        .front_end
        .expect("oag_2048::TITLE.front_end is None - see ADR-0054")
        .language_plugins;
    let languages =
        oag_ui::language::load::load_languages(&mut archives, plugins, None, &mut report);
    assert!(
        !languages.is_empty(),
        "no language plugin resolved: {report:?}"
    );

    let role = oag_2048::hud::ART.hud_font_role;
    assert_eq!(role, "2048HUD", "oag_2048::hud::ART::hud_font_role moved");
    let name = languages
        .iter()
        .find_map(|language| language.font(role))
        .unwrap_or_else(|| panic!("no plugin fills the {role:?} role"))
        .to_string();
    assert_eq!(
        name, r"Data\XML\2048_hud\font\2048_hud.fnt",
        "resolved {role:?} to {name}, not this title's own HUD face"
    );
    let font = archives
        .read_font(&name)
        .unwrap_or_else(|e| panic!("{name} named but unreadable: {e}"));
    assert!(!font.glyphs.is_empty(), "{name} decoded to no glyphs");

    // The regression this axis closes: the shared literal every other
    // title's own plugin happens to also name is *not* this title's answer -
    // either no plugin fills it (a source whose plugins genuinely agree with
    // the other titles would fail this test, which is the point) or, as
    // measured here, a leftover entry a first-match search across every
    // loaded plugin could pick up ahead of the one the player chose.
    let shared_literal = oag_ui::language::roles::HUD;
    if let Some(leftover) = languages
        .iter()
        .find_map(|language| language.font(shared_literal))
    {
        assert_ne!(
            leftover, name,
            "{shared_literal:?} now resolves to the same file as {role:?} - \
             this test's premise (that they diverge) no longer holds"
        );
        assert!(
            archives.read_font(leftover).is_err(),
            "{shared_literal:?} resolved to {leftover}, which decodes - the \
             old first-match search would have drawn a real font rather than \
             exposing the mismatch this axis exists to fix"
        );
    }
}

/// **Measured, not merely chosen**: the skin this title actually plays
/// (`oag_2048::hud::skins::PLAYED`) never authors a `font="HUDSmall"` widget
/// anywhere across its seven roots, so `oag_title::HudArt::hud_small_font_role`
/// being `None` for 2048 costs nothing real - no widget the played HUD draws
/// will ever ask this build to resolve that role in the first place.
///
/// This is the check `oag_title::HudArt::hud_small_font_role`'s own doc
/// promises: the visible caption/value size split
/// (`LapTxt` at `scale=0.6` beside `Laps` at `scale=1.0`, both `font="HUD"`)
/// comes entirely from each widget's own authored `scale`, on a single font
/// file - not from a second, unresolved `.fnt` this build is failing to
/// find. `font="HUDSmall"` does exist in this archive, 261 widgets' worth,
/// but only in the three *unplayed* skins (`wo3_hud`, `2097_hud`, the bare
/// root) this title's own race-manager constructors never read - see
/// `oag_2048::hud::skins`' own doc comment for which skin is which.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_played_skins_layouts_author_no_hudsmall_widget_at_all() {
    let Some(mut archives) = open() else {
        return;
    };
    use oag_2048::hud::skins::played;
    let played_roots = [
        played::ARCADE,
        played::ELIMINATION,
        played::MP_TAG,
        played::SPEED_LAP,
        played::TIME_TRIAL,
        played::ZOMBIE,
        played::ZONE,
    ];
    let mut small_widgets = Vec::new();
    for root in played_roots {
        for label in composed(&mut archives, root).layout.labels {
            if label.font == oag_hud::Font::Small {
                small_widgets.push(format!("{root}: {}", label.name));
            }
        }
    }
    assert!(
        small_widgets.is_empty(),
        "the played skin does author font=\"HUDSmall\" after all: {small_widgets:?} - \
         oag_title::HudArt::hud_small_font_role's \"real gap\" doc comment needs \
         correcting, and hud_font's None fallback may now be visibly wrong"
    );
}

/// A time trial and a speed lap author the pickup slot exactly where the race hands out the Turbo
/// that would sit in it: in the HD and Fury campaigns, not in 2048's own events
/// (`docs/ghidra/functions/vita-2048-eu-v104/free-lap-turbo.md`).
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_pickup_slot_is_authored_where_a_lap_gives_a_turbo() {
    // The campaigns' layouts ship in the update and the packs, beside the base package.
    let Some(base) = source() else {
        return;
    };
    let package = base.parent().expect("the package's folder");
    let mut archives = oag_2048::open(&package.display().to_string()).expect("the whole package");
    let title = &oag_2048::TITLE;
    let mut cases = vec![(None, title.hud)];
    let add_ons = title.archives.add_ons;
    cases.extend(add_ons.iter().map(|a| (Some(a.campaign), a.hud)));
    assert_eq!(cases.len(), 3);
    for (campaign, layouts) in cases {
        for root in [layouts.time_trial, layouts.speed_lap] {
            assert_eq!(
                composed(&mut archives, root)
                    .layout
                    .sprite("PickupIcon")
                    .is_some(),
                title.free_lap_turbo("", campaign),
                "{campaign:?}: {root}"
            );
        }
    }
}

/// **2048's played skin authors no `<CurveBar>`; its bare root authors HD's.**
///
/// HD's speed-bar finding (`SpeedBar`/`ThrustBar` are `<CurveBar>`s with a
/// yellow-to-orange and a light-to-dark-blue grade) is *checked, differs* for
/// the skin 2048 plays: `2048_hud` draws a dim `ThrustBarBG` with `ThrustBar`
/// and `SpeedBar0`-`4` as plain `<Image>`s. The bare root set, which
/// `oag_2048::hud::skins` keeps for the demo, is HD's `HUD_speed_bars.xml`
/// verbatim and carries the two `<CurveBar>`s, but nothing plays it.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn only_the_unplayed_bare_root_authors_curve_bars() {
    let Some(mut archives) = open() else {
        return;
    };
    for &root in oag_2048::hud::ROOTS {
        let graded: Vec<String> = composed(&mut archives, root)
            .layout
            .sprites
            .into_iter()
            .filter(|s| s.gradient.is_some())
            .map(|s| s.name)
            .collect();
        let played = root.to_ascii_lowercase().contains("2048_hud");
        if played {
            assert!(graded.is_empty(), "{root}: {graded:?}");
        } else if !graded.is_empty() {
            assert_eq!(graded, ["SpeedBar", "ThrustBar"], "{root}");
        }
    }
}

/// **2048's played Eliminator draws no lap hexagon, so `LapPanel2` is not on
/// `oag_2048::hud::ALWAYS_ON`** (HD's and Omega's lists carry it). The skin 2048 plays
/// (`2048_hud`, native and the campaign `_HD` root alike) includes its own 507-byte
/// `HUD_lap_counters.xml`, which authors neither `LapPanel` nor `LapPanel2`; the HD-lineage
/// `HUD_Elim_lap_counters.xml` that does author `LapPanel2` ships in the package but only the
/// bare-root `Data\XML\Elimination_HUD.xml` includes it, and that root is the attract-mode
/// demo's (`oag_2048::hud::skins::DEMO`), never a race a player starts. Listing the name would
/// draw nothing in any played race, so it is left off until a layout a race reads authors it.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_eliminator_lap_hexagon_is_authored_only_by_the_unplayed_bare_root() {
    let Some(mut archives) = open() else {
        return;
    };
    let mut authors: Vec<&str> = Vec::new();
    for &root in oag_2048::hud::ROOTS {
        if composed(&mut archives, root)
            .layout
            .sprite("LapPanel2")
            .is_some()
        {
            authors.push(root);
        }
    }
    assert_eq!(authors, [r"Data\XML\Elimination_HUD.xml"]);

    let played = archives
        .read_name(r"Data\XML\2048_hud\HUD_lap_counters.xml")
        .expect("the played skin's own lap counters ship");
    let played = String::from_utf8_lossy(&played);
    assert!(
        !played.contains("LapPanel"),
        "the played skin authors no lap panel"
    );
    assert!(
        !oag_2048::hud::ALWAYS_ON.contains(&"LapPanel2"),
        "a name no played layout authors draws nothing"
    );
}

/// **The radar under the craft is always on** (`docs/ghidra/functions/ps4-omega-eu/hud-radar.md`):
/// the played single race includes `HUD_half_radar.xml`, whose `Radar` (the white arc and the split
/// bowl, 263 x 72 off `hud_2048.gxt`) and `PlayerDot` (the ringed dot at its centre) sit at
/// `(480, 439)` in the 544-line space, round the craft's tail (Omega's copy of the file draws the
/// same at 197.25 x 54 off its `.2x` atlas), and `Hud_BindWidgets` (`0x81192cd0`) never hides either. Dropping either
/// name from `oag_2048::hud::ALWAYS_ON`, or the layout moving them, fails this.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_played_single_race_draws_the_half_radar_round_the_craft() {
    let Some(mut archives) = open() else {
        return;
    };
    let layout = composed(&mut archives, oag_2048::hud::skins::played::ARCADE).layout;
    let radar = layout
        .sprite("Radar")
        .expect("the single race authors Radar");
    assert_eq!(radar.rect, [349.0, 439.0, 263.0, 72.0]);
    assert_eq!(radar.uv, [2.0, 419.0, 188.0, 52.0]);
    let dot = layout
        .sprite("PlayerDot")
        .expect("the single race authors PlayerDot");
    assert_eq!(dot.rect, [459.0, 431.0, 42.0, 16.0]);
    for name in ["Radar", "PlayerDot"] {
        assert!(oag_2048::hud::ALWAYS_ON.contains(&name), "{name}");
    }
}

/// **2048 runs the radar dots by the same law as Omega** (`docs/ghidra/functions/ps4-omega-eu/
/// hud-radar.md`, "The dots"; 2048's update is `FUN_81194cfa`, same constants): every `RadarDotN`
/// is authored centred on the half radar's top edge, so a craft 200 units dead behind lands one
/// radar-height (72 layout pixels) below it at half alpha, and nothing is drawn for a field with no
/// blip. Dropping `Radar` from `oag_2048::hud::ALWAYS_ON` fails this.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_played_single_race_places_the_radar_dots_by_the_law() {
    let Some(mut archives) = open() else {
        return;
    };
    let layout = composed(&mut archives, oag_2048::hud::skins::played::ARCADE).layout;
    let radar = layout.sprite("Radar").expect("Radar");
    for i in 0..oag_hud::radar::DOTS {
        let dot = layout.sprite(&format!("RadarDot{i}")).expect("RadarDot");
        assert_eq!(dot.rect[0] + dot.rect[2] * 0.5, 480.0, "RadarDot{i} x");
        assert_eq!(
            dot.rect[1] + dot.rect[3] * 0.5,
            radar.rect[1],
            "RadarDot{i} y"
        );
    }
    let mut readout = oag_hud::Readout::blank();
    assert!(oag_hud::radar::dot_sprites(&layout, oag_2048::hud::ART, &readout).is_empty());
    let mut slots = readout.radar_blips.get();
    slots[5] = oag_hud::radar::Blip::from_offset(
        [0.0, 0.0, oag_hud::radar::RANGE],
        [0.0, 0.0, -1.0],
        [1.0, 0.0, 0.0],
    );
    readout.radar_blips = slots.into();
    let dots = oag_hud::radar::dot_sprites(&layout, oag_2048::hud::ART, &readout);
    let base = layout.sprite("RadarDot5").expect("RadarDot5");
    assert_eq!(dots.len(), 1);
    assert_eq!(dots[0].name, "RadarDot5");
    assert!((dots[0].rect[1] - base.rect[1] - radar.rect[3]).abs() < 1e-3);
    assert!((dots[0].color[3] - 127.0 / 255.0).abs() < 1e-3);
}

/// The face's own kerning pairs are what make `8/8` two pixels and `1/3` one pixel shorter than
/// the advance sum, the widths the original's pairs show (`docs/formats/2048-hud.md`, "The text
/// builder"): `8` after `/`, `/` after `8` and `3` after `/` kern by one pixel, `/` after `1` by none.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_hud_face_kerns_the_slash_pairs_of_the_lap_and_position_strings() {
    let Some(source) = source() else {
        return;
    };
    let mut archives = oag_2048::open(&source.display().to_string()).expect("opening 2048");
    let font = archives
        .read_font(r"Data\XML\2048_hud\font\2048_hud.fnt")
        .expect("the HUD face reads");
    let atlas = oag_ui::font::Atlas::from_font(&font);
    assert_eq!(atlas.kern('8', '/'), -1.0);
    assert_eq!(atlas.kern('/', '8'), -1.0);
    assert_eq!(atlas.kern('/', '3'), -1.0);
    assert_eq!(atlas.kern('1', '/'), 0.0);
    let plain = |text| oag_ui::font::ink_width(&atlas, text, 1.0, false);
    let kerned = |text| oag_ui::font::kerned_ink_width(&atlas, text, 1.0);
    assert_eq!(plain("8/8") - kerned("8/8"), 2.0);
    assert_eq!(plain("1/3") - kerned("1/3"), 1.0);
}
