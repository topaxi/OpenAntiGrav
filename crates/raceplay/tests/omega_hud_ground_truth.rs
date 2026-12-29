//! Omega's in-race HUD: five root layouts and nine `.gnf` atlases, read off the
//! PS4 package pair.
//!
//! **`#[ignore]`d and never run in CI.** It needs the decrypted PS4 packages in
//! `data/extracted/ps4/`, and the cross-checks need the decrypted PS3 image.
//! No PS4 emulator exists here, so the reference for a picture is HD's own
//! `.gtf` of the same stem, not a capture of the running game.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^omega_hud_ground_truth::/)'
//! ```
//!
//! What this fails on: pointing `oag_omega::hud` back at the unread placeholder
//! (the layouts then stop composing to the counts below), dropping
//! the platform spelling (`Archives::read_texture`: the `.gtf`/`.mip` spellings
//! the XML authors never resolve on this disc), or reversing the rows of a HUD atlas (they are
//! top-down, unlike the front end's eight `bottom_up_gnf` images).

use std::collections::BTreeSet;
use std::path::PathBuf;

fn omega() -> Option<PathBuf> {
    oag_testdata::exact("data/extracted/ps4")
}

fn open() -> Option<oag_assets::Archives> {
    let source = omega()?;
    Some(oag_omega::open(&source.display().to_string()).expect("Omega opens"))
}

/// `(root, sprites, files)` for the five modes, in the order [`modes`] lists
/// them. Measured 2026-10-06.
///
/// HD's own file counts are 17/15/14/15/5, so the include trees are the same
/// shape; the sprite counts differ because Omega's XML is its own (Arcade 148
/// against HD's 138).
const EXPECTED: &[(&str, usize, usize)] = &[
    (r"Data\XML\Arcade_HUD.xml", 150, 17),
    (r"Data\XML\Elimination_HUD.xml", 132, 15),
    (r"Data\XML\TimeTrial_HUD.xml", 54, 14),
    (r"Data\XML\SpeedLap_HUD.xml", 53, 15),
    (r"Data\XML\Zone_HUD.xml", 36, 5),
];

fn modes() -> [&'static str; 5] {
    let h = oag_omega::TITLE.hud;
    [h.arcade, h.elimination, h.time_trial, h.speed_lap, h.zone]
}

fn composed(archives: &mut oag_assets::Archives, root: &str) -> oag_hud::Composed {
    let mut read = |path: &str| archives.read_name(path).ok();
    oag_hud::compose(root, &mut read).unwrap_or_else(|| panic!("composing {root}"))
}

#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn every_root_composes_with_nothing_missing_and_nothing_skipped() {
    let Some(mut archives) = open() else { return };
    assert_eq!(
        modes().to_vec(),
        EXPECTED.iter().map(|e| e.0).collect::<Vec<_>>(),
        "the title data names the five roots the executable's race managers read"
    );
    for (root, sprites, files) in EXPECTED {
        let c = composed(&mut archives, root);
        assert!(c.missing.is_empty(), "{root}: missing {:?}", c.missing);
        assert!(
            c.layout.skipped.is_empty(),
            "{root}: skipped {:?}",
            c.layout.skipped
        );
        assert_eq!(c.files.len(), *files, "{root}: files");
        assert_eq!(c.layout.sprites.len(), *sprites, "{root}: sprites");
        // The include trees that carry `HUD_damage_indicator.xml` author the Shield countdown's
        // widget, so the inherited HD rule has what it needs; Elimination's score box and
        // Zone's own shield cluster author none.
        let countdown = oag_omega::hud::ART
            .runtime
            .and_then(|runtime| runtime.shield.countdown)
            .expect("Omega inherits HD's countdown");
        let authors = !root.ends_with("Elimination_HUD.xml") && !root.ends_with("Zone_HUD.xml");
        assert_eq!(
            c.layout.sprite(countdown.widget).is_some(),
            authors,
            "{root}: {}",
            countdown.widget
        );
    }
}

/// The distinct atlas references the five roots name, in the XML's spelling.
fn references(archives: &mut oag_assets::Archives) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for root in modes() {
        for r in composed(archives, root).layout.textures() {
            out.insert(r.to_string());
        }
    }
    out
}

/// `(reference stem, width, height)` of every atlas the five roots name.
const ATLASES: &[(&str, u32, u32)] = &[
    ("HUD_Components", 1024, 1024),
    ("HUD_Components_01", 1024, 512),
    ("HUD_Components_02", 128, 128),
    ("ZoneDamage", 1024, 256),
    ("fury_hud", 2048, 2048),
    ("hdHUD", 1024, 1024),
    ("missile_reticule", 256, 256),
    ("nitro_hud", 1024, 1024),
    ("voiceCom", 64, 64),
];

fn stem(reference: &str) -> &str {
    let leaf = reference.rsplit(['\\', '/']).next().unwrap_or(reference);
    leaf.rsplit_once('.').map_or(leaf, |(s, _)| s)
}

fn resolved(archives: &mut oag_assets::Archives, reference: &str) -> Option<Vec<u8>> {
    archives.read_texture(reference).ok().map(|(_, blob)| blob)
}

#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn every_atlas_a_root_names_resolves_as_gnf_and_decodes() {
    let Some(mut archives) = open() else { return };
    let refs = references(&mut archives);
    let got: BTreeSet<&str> = refs.iter().map(|r| stem(r)).collect();
    let want: BTreeSet<&str> = ATLASES.iter().map(|a| a.0).collect();
    assert_eq!(got, want, "the atlases the five roots name");

    for reference in &refs {
        assert!(
            archives.read_name(reference).is_err(),
            "{reference}: the authored spelling resolves, so the rewrite is not what finds it"
        );
        let blob = resolved(&mut archives, reference)
            .unwrap_or_else(|| panic!("{reference} does not resolve as .gnf"));
        let texture =
            oag_texture::gnf::Texture::parse(&blob).unwrap_or_else(|e| panic!("{reference}: {e}"));
        let (_, w, h) = ATLASES
            .iter()
            .find(|a| a.0 == stem(reference))
            .copied()
            .expect("listed");
        assert_eq!(
            (texture.width, texture.height),
            (w, h),
            "{reference}: dimensions"
        );
        assert_eq!(
            texture.surface_format,
            oag_texture::gnf::SurfaceFormat::Bc7,
            "{reference}: format"
        );
        let pixels = texture
            .decode(&blob)
            .unwrap_or_else(|e| panic!("{reference}: {e}"));
        assert_eq!(pixels.len(), (w * h) as usize, "{reference}: pixel count");
    }
}

fn mean_abs_diff(a: &[[u8; 4]], b: &[[u8; 4]], width: usize, reverse_b: bool) -> f64 {
    let height = a.len() / width;
    let mut sum = 0u64;
    for y in 0..height {
        let by = if reverse_b { height - 1 - y } else { y };
        for x in 0..width {
            for c in 0..4 {
                sum += u64::from(a[y * width + x][c].abs_diff(b[by * width + x][c]));
            }
        }
    }
    sum as f64 / (width * height * 4) as f64
}

/// A HUD atlas decodes top-down straight out of `gnf::Texture::decode`, which
/// is HD's `.gtf` as `oag_hud::sprite` draws it (reversed from the file).
#[test]
#[ignore = "needs the decrypted PS4 package pair and the decrypted HD image"]
fn hud_atlases_are_hds_picture_in_the_row_order_the_sheet_draws() {
    let (Some(mut archives), Some(hd_image)) = (
        open(),
        oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
    ) else {
        return;
    };
    let mut hd = oag_hd::open(&hd_image.display().to_string()).expect("HD opens");
    let refs = references(&mut archives);
    let mut compared = 0;
    for reference in &refs {
        let name = stem(reference);
        // `fury_hud` is 2048 here against HD's 1024, `voiceCom` is not an HD
        // `.gtf` of the same size, and `HUD_Components_02` and `ZoneDamage` are
        // near-symmetric (unreversed diffs 0.93 and 0.77), so no order is told
        // from the other by them.
        if ["fury_hud", "voiceCom", "HUD_Components_02", "ZoneDamage"].contains(&name) {
            continue;
        }
        let blob = resolved(&mut archives, reference).expect("resolves");
        let texture = oag_texture::gnf::Texture::parse(&blob).expect("parses");
        let ours = texture.decode(&blob).expect("decodes");
        let (_, hd_blob) = hd
            .read_texture(reference)
            .unwrap_or_else(|e| panic!("HD {reference}: {e}"));
        let gtf = oag_texture::gtf::Gtf::parse(&hd_blob).expect("HD parses");
        let theirs = gtf
            .only()
            .expect("one texture")
            .to_rgba(&hd_blob)
            .expect("HD decodes");
        assert_eq!(ours.len(), theirs.len(), "{reference}: same size as HD's");
        let width = texture.width as usize;
        let top_down = mean_abs_diff(&ours, &theirs, width, true);
        let as_filed = mean_abs_diff(&ours, &theirs, width, false);
        // `hdHUD` is the one atlas whose art Omega redrew in part (mean
        // difference 17.06 reversed, 80.59 as filed); the rest are HD's pixels.
        let bound = if name == "hdHUD" { 20.0 } else { 1.0 };
        assert!(top_down < bound, "{reference}: reversed diff {top_down}");
        assert!(
            as_filed > 4.0 * top_down.max(1.0),
            "{reference}: unreversed diff {as_filed} - the two orders must be told apart"
        );
        compared += 1;
    }
    assert_eq!(compared, 5, "atlases compared against HD's");
}

/// The widget names title data carries from HD's frame readings exist in
/// Omega's own layouts - so the inheritance is a name that matches, not a name
/// that matches nothing.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_widget_names_title_data_inherits_are_authored_by_omegas_layouts() {
    let Some(mut archives) = open() else { return };
    let mut names = BTreeSet::new();
    // Every skin's roots, not only the default's: the retro bars (`SpeedBarWo3`...) on the
    // allow-list are authored by the `HUD Style` skins alone.
    let skinned = oag_omega::TITLE.hud.skins.iter().flat_map(|skin| {
        let h = skin.layouts;
        [h.arcade, h.elimination, h.time_trial, h.speed_lap, h.zone]
    });
    // Detonator's root carries the static frames the allow-list names.
    let detonator = [oag_omega::TITLE.hud.detonator];
    for root in modes().into_iter().chain(detonator).chain(skinned) {
        let c = composed(&mut archives, root);
        names.extend(c.layout.sprites.iter().map(|s| s.name.clone()));
        names.extend(c.layout.labels.iter().map(|l| l.name.clone()));
    }
    let art = oag_omega::TITLE.hud_art;
    let runtime = art.runtime.expect("runtime readouts");
    let mut wanted: Vec<&str> = vec![
        runtime.shield.fill,
        runtime.shield.background,
        runtime.shield.text,
    ];
    if let oag_title::hud::Sights::Concentric {
        seeking, locked, ..
    } = art.sights
    {
        wanted.extend(seeking.iter());
        wanted.extend(locked.iter());
    }
    let missing: Vec<&&str> = wanted.iter().filter(|n| !names.contains(**n)).collect();
    assert!(missing.is_empty(), "not authored by Omega: {missing:?}");

    let absent: Vec<&&str> = art
        .always_on
        .iter()
        .filter(|n| !names.contains(**n))
        .collect();
    assert!(
        absent.is_empty(),
        "always_on names Omega's layouts never author: {absent:?}"
    );
}

/// **Omega's speed bar has HD's fill**: the same `HUD_speed_bars.xml`
/// `<CurveBar>`, yellow to orange, in the three race layouts that carry the
/// frame, and `SpeedBar` on the title's `always_on`. Dropping the parser's
/// `CurveBar` arm fails this, and so does leaving the name off the list.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_speed_bar_fill_is_authored_in_the_three_race_layouts() {
    let Some(mut archives) = open() else { return };
    assert!(oag_omega::TITLE.hud_art.always_on.contains(&"SpeedBar"));
    assert!(oag_omega::TITLE.hud_art.always_on.contains(&"ThrustBar"));
    assert_eq!(oag_omega::TITLE.hud_art.speed_full_kmh, 700);
    let [arcade, _, time_trial, speed_lap, _] = modes();
    for root in [arcade, time_trial, speed_lap] {
        let layout = composed(&mut archives, root).layout;
        let background = layout.sprite("SpeedBarBG").expect("SpeedBarBG");
        let fill = layout.sprite("SpeedBar").expect("SpeedBar is dropped");
        assert_eq!(fill.rect, background.rect, "{root}");
        let [left, right] = fill.gradient.expect("color1..color4");
        assert_eq!(left, [1.0, 1.0, 12.0 / 255.0, 1.0], "{root}: yellow");
        assert_eq!(
            right,
            [1.0, 127.0 / 255.0, 12.0 / 255.0, 1.0],
            "{root}: orange"
        );
    }
}

/// Omega's HUD faces are HD's at twice the pixel size, which is what the
/// `texel_scale` the HUD font now takes assumes.
#[test]
#[ignore = "needs the decrypted PS4 package pair and the decrypted HD image"]
fn omegas_hud_faces_are_hds_at_twice_the_pixel_size() {
    let (Some(mut o), Some(hd_image)) = (
        open(),
        oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
    ) else {
        return;
    };
    let mut h = oag_hd::open(&hd_image.display().to_string()).expect("HD opens");
    for name in ["PulseHud.fnt", "small.fnt"] {
        let path = format!(r"Data\FE\Fonts\{name}");
        let (fo, fh) = (
            o.read_font(&path).expect("Omega"),
            h.read_font(&path).expect("HD"),
        );
        assert_eq!(
            fo.line_height as f32 / fh.line_height as f32,
            2.0,
            "{name}: line height"
        );
        let mut advances = Vec::new();
        for g in &fo.glyphs {
            if let Some(x) = fh.glyphs.iter().find(|x| x.codepoint == g.codepoint)
                && x.advance > 0
            {
                advances.push(f32::from(g.advance) / f32::from(x.advance));
            }
        }
        advances.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
        assert!(
            advances.len() > 80,
            "{name}: {} shared glyphs",
            advances.len()
        );
        let median = advances[advances.len() / 2];
        assert!(
            (median - 2.0).abs() < 0.1,
            "{name}: advance median {median}"
        );
    }
}

/// The 2048-lineage set Omega also ships (`Data\XML\2048_hud\`) composes
/// whole, and every atlas it names resolves, as authored or as `.gnf` -
/// recorded for the 2048 cross-check, not wired: `Title::hud` is one set per
/// title.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_2048_hud_set_omega_also_ships_composes_whole() {
    let Some(mut archives) = open() else { return };
    let roots = [
        r"Data\XML\2048_hud\Arcade_HUD.xml",
        r"Data\XML\2048_hud\Elimination_HUD.xml",
        r"Data\XML\2048_hud\SpeedLap_HUD.xml",
        r"Data\XML\2048_hud\SpeedLap_TimeTrial_HUD.xml",
        r"Data\XML\2048_hud\Zone_HUD.xml",
    ];
    let mut unresolved = BTreeSet::new();
    for root in roots {
        let c = composed(&mut archives, root);
        assert!(c.missing.is_empty(), "{root}: missing {:?}", c.missing);
        assert!(c.layout.skipped.is_empty(), "{root}: skipped");
        for r in c.layout.textures() {
            if archives.resolve_texture(r).is_none() {
                unresolved.insert(r.to_string());
            }
        }
    }
    assert!(unresolved.is_empty(), "2048_hud atlases: {unresolved:?}");
}

/// 2048's `XP` and `OBJECTIVE` lines (`RaceXPTxt`, `ObjectiveTxt`) are not Omega's to draw: none of
/// the roots a race reads, in the default skin or either retro one, authors them, and the
/// draw list of an Omega race carries neither. The `2048_hud\` set Omega also ships does author
/// both (`HUD_award_xp.xml` byte for byte 2048's, `HUD_objectives.xml` with the `.2x` atlas
/// spelling) and Omega's own bind code clears `ObjectiveParent` outright (`0x012bb8a7`), so wiring
/// that set later does not bring the objective line back. Recorded in
/// `docs/ghidra/functions/vita-2048-eu-v104/race-hud-selection.md`.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omega_plays_no_xp_or_objective_line() {
    let Some(mut archives) = open() else { return };
    let hud = oag_omega::TITLE.hud;
    let mut roots: BTreeSet<&str> = modes().into_iter().collect();
    for skin in hud.skins {
        roots.extend([
            skin.layouts.arcade,
            skin.layouts.elimination,
            skin.layouts.time_trial,
            skin.layouts.speed_lap,
            skin.layouts.zone,
        ]);
    }
    for root in roots {
        let layout = composed(&mut archives, root).layout;
        for name in ["RaceXPTxt", "ObjectiveTxt"] {
            assert!(layout.label(name).is_none(), "{root} authors {name}");
        }
    }

    let lineage = composed(&mut archives, r"Data\XML\2048_hud\Arcade_HUD.xml").layout;
    for name in ["RaceXPTxt", "ObjectiveTxt"] {
        assert!(
            lineage.label(name).is_some(),
            "2048_hud Arcade lacks {name}"
        );
    }

    let source = omega().expect("opened above");
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("an Omega race loads");
    let readout = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules).readout();
    let context = loaded.hud.context().expect("the layout parses");
    let frame = oag_hud::draw_list(&context, &readout);
    let drawn: Vec<String> = frame
        .hud_text
        .iter()
        .chain(&frame.small_text)
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(!drawn.is_empty(), "the HUD drew text");
    assert!(
        !drawn
            .iter()
            .any(|text| text.contains("XP") || text.contains("OBJECTIVE")),
        "{drawn:?}"
    );
}

/// `data00.psarc` (base) and `data08.psarc` (patch) both ship the HUD atlases.
/// The patch copy carries a mip chain the base copy lacks, and `Archives`
/// serves one of them; the base level is the same picture either way, except
/// where the patch repainted it, which this records rather than hides.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_patch_and_base_copies_of_each_atlas_agree_at_the_base_level() {
    let Some(source) = omega() else { return };
    let mut base =
        oag_assets::psarc::Archive::open_file(&source.join("omega-eu/uroot/data00.psarc"))
            .expect("base");
    let mut patch =
        oag_assets::psarc::Archive::open_file(&source.join("omega-eu-patch/uroot/data08.psarc"))
            .expect("patch");
    let mut identical = Vec::new();
    let mut repainted = Vec::new();
    for (name, _, _) in ATLASES {
        if *name == "voiceCom" {
            continue;
        }
        let path = format!("Data/HUD/Textures/{name}.gnf");
        let (b, p) = (
            base.read_path(&path).expect("base copy"),
            patch.read_path(&path).expect("patch copy"),
        );
        let decode = |blob: &[u8]| {
            oag_texture::gnf::Texture::parse(blob)
                .expect("parses")
                .decode(blob)
                .expect("decodes")
        };
        if decode(&b) == decode(&p) {
            identical.push(*name);
        } else {
            repainted.push(*name);
        }
    }
    assert_eq!(identical.len(), 7, "{identical:?}");
    assert_eq!(repainted, ["HUD_Components_01"]);

    // The patch copy is the one the engine's archive order serves.
    let mut archives = open().expect("opens");
    let served = archives
        .read_name(r"Data\HUD\Textures\HUD_Components_01.gnf")
        .expect("served");
    let patched = patch
        .read_path("Data/HUD/Textures/HUD_Components_01.gnf")
        .expect("patch copy");
    assert_eq!(served, patched);
}

/// **Omega authors HD's Eliminator lap hexagon, so sharing `oag_hd::hud::ALWAYS_ON` (which
/// carries `LapPanel2`) draws it.** `HUD_Elim_lap_counters.xml` ships in the base package
/// (`data00.psarc`, not the patch), the same size as HD's file with the same place on screen and
/// the atlas UVs doubled for `fury_hud`'s 2048 square, and `LapPanel2` is composed by the
/// default Eliminator root, its two split-screen pairs and by no other root, retro skins
/// included - so the shared list moves no other mode's frame, as on HD.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_eliminator_lap_hexagon_is_authored_by_omegas_eliminator_roots_alone() {
    let Some(mut archives) = open() else { return };
    let source = omega().expect("opened above");
    let path = "Data/XML/HUD_Elim_lap_counters.xml";
    let mut serving = Vec::new();
    let mut bytes = Vec::new();
    for dir in ["omega-eu", "omega-eu-patch"] {
        for n in 0..16 {
            let file = source.join(dir).join(format!("uroot/data{n:02}.psarc"));
            let Ok(mut archive) = oag_assets::psarc::Archive::open_file(&file) else {
                continue;
            };
            if let Ok(blob) = archive.read_path(path) {
                serving.push(format!("{dir}/data{n:02}"));
                bytes = blob;
            }
        }
    }
    assert_eq!(
        serving,
        ["omega-eu/data00"],
        "the base package serves it alone"
    );
    assert_eq!(bytes.len(), 1482);
    if let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") {
        let mut hd = oag_hd::open(&image.display().to_string()).expect("opening the HD disc");
        let mut read = |path: &str| hd.read_name(path).ok();
        let hd_root = oag_hd::TITLE.hud.elimination;
        let hd_layout = oag_hud::compose(hd_root, &mut read)
            .expect("HD's Eliminator composes")
            .layout;
        let theirs = hd_layout.sprite("LapPanel2").expect("HD authors it");
        let ours = composed(&mut archives, oag_omega::TITLE.hud.elimination).layout;
        let ours = ours.sprite("LapPanel2").expect("Omega authors it");
        assert_eq!(ours.rect, theirs.rect, "the same place and size on screen");
        assert_eq!(
            ours.uv.map(|v| v / 2.0),
            theirs.uv,
            "the same patch of an atlas twice the size"
        );
    }

    let split = oag_omega::hud::SPLIT;
    let vertical = split.vertical.expect("Omega ships the vertical cut");
    let skinned = oag_omega::TITLE.hud.skins.iter().flat_map(|skin| {
        let h = skin.layouts;
        [h.arcade, h.elimination, h.time_trial, h.speed_lap, h.zone]
    });
    let roots: Vec<&str> = modes()
        .into_iter()
        .chain(skinned)
        .chain(split.arcade)
        .chain(split.elimination)
        .chain(vertical.arcade)
        .chain(vertical.elimination)
        .collect();
    let authors: BTreeSet<&str> = roots
        .into_iter()
        .filter(|root| {
            composed(&mut archives, root)
                .layout
                .sprite("LapPanel2")
                .is_some()
        })
        .collect();
    let expected: BTreeSet<&str> = std::iter::once(oag_omega::TITLE.hud.elimination)
        .chain(split.elimination)
        .chain(vertical.elimination)
        .collect();
    assert_eq!(authors, expected);
}

/// An Omega Eliminator draws the lap hexagon: the shared always-on list reaches the draw list, so
/// an art without `LapPanel2` draws one sprite fewer. Dropping `LapPanel2` from
/// `oag_hd::hud::ALWAYS_ON`, or Omega's `always_on` going back to its own copy, fails this.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn an_omega_eliminator_draws_the_lap_hexagon() {
    let Some(source) = omega() else { return };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        mode: oag_race::Mode::Eliminator,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("an Omega Eliminator loads");
    let context = loaded.hud.context().expect("the layout parses");
    let readout = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules).readout();
    let with = oag_hud::draw_list(&context, &readout);
    let others: &'static [&'static str] = Box::leak(
        context
            .art
            .always_on
            .iter()
            .copied()
            .filter(|name| *name != "LapPanel2")
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let art: &'static oag_title::HudArt = Box::leak(Box::new(oag_title::HudArt {
        always_on: others,
        ..*context.art
    }));
    let hexagonless = oag_hud::draw_list(&oag_hud::Context { art, ..context }, &readout);
    assert_eq!(
        with.sprites.len() - hexagonless.sprites.len(),
        1,
        "`LapPanel2`, the hexagon round the lap number"
    );
}

fn load_on(track: &str, class: &str) -> oag_raceplay::Loaded {
    let source = omega().expect("checked by the caller");
    oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        track: Some(track.to_string()),
        class: class.to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("an Omega race loads")
}

const ALTIMA_2048: &str = r"Data\Environments2048\altima\track.vex";
const TECH_DE_RA: &str = r"Data\environments\tech_de_ra\track.vex";

/// **A race on a 2048-era circuit draws 2048's HUD** (`LAP`, `TOTAL`, `CURRENT`, `POS`, the shield
/// `%`), laid out on the Vita's 960x544 grid, where a race on an HD-era circuit keeps HD's root.
/// Dropping `LINEAGES` from `oag_omega::race::DEFAULTS`, or the lineage test in `hud_roots`,
/// fails the first half; the second half is the control.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn a_2048_era_circuit_draws_2048s_hud_and_an_hd_era_one_keeps_hds() {
    if omega().is_none() {
        return;
    }
    let lineage = load_on(ALTIMA_2048, "venom");
    let layout = lineage.hud.layout.as_ref().expect("the layout composes");
    assert!(
        layout.label("RaceXPTxt").is_some(),
        "the 2048_hud set authors the XP line, HD's root does not"
    );
    assert_eq!(lineage.hud.art, oag_omega::hud::ART_2048);
    assert_eq!(
        lineage.hud.space,
        oag_display::space::Space::of(oag_disc::Platform::Vita),
        "the set is authored for 960x544"
    );
    assert!(lineage.hud.art.total_time_hundredths && lineage.hud.art.shield_percent);
    a_held_pickup_draws_its_disc_in_the_slot(&lineage);
    // The build without a view (`oag-server`) must lock on in the grid the client does.
    let without_view = |track: &str| {
        oag_raceplay::Sighting::without_view(oag_disc::Platform::Ps4, oag_omega::TITLE, track)
    };
    assert_eq!(lineage.setup.sight, without_view(ALTIMA_2048));
    assert_eq!(lineage.setup.sight.lock_screen, [960.0, 544.0]);

    let hd = load_on(TECH_DE_RA, "venom");
    let layout = hd.hud.layout.as_ref().expect("the layout composes");
    assert!(layout.label("RaceXPTxt").is_none());
    assert_eq!(hd.hud.art, oag_omega::TITLE.hud_art);
    assert_eq!(hd.setup.sight, without_view(TECH_DE_RA));
    assert_eq!(hd.setup.sight.lock_screen, [1920.0, 1080.0]);
    assert_eq!(
        hd.hud.space,
        oag_display::space::Space::of(oag_disc::Platform::Ps4)
    );
}

/// **Every weapon held in Omega's 2048 mode draws its own disc of `HUD_2048.gnf`** in
/// `PickupBgFrame`'s slot, at the widget's authored size: during the grant's pop, in the slot, and
/// at no size taken from the (twice as large) source rect. Dropping `pickup_icon_uv` from
/// `ART_2048`, sizing the quad from the UV, or any rect off its disc fails this.
fn a_held_pickup_draws_its_disc_in_the_slot(loaded: &oag_raceplay::Loaded) {
    use oag_tables::weapons::Weapon;
    let context = loaded.hud.context().expect("the layout parses");
    let layout = context.layout;
    let icon = layout.sprite("PickupIcon").expect("PickupIcon");
    let frame = layout.sprite("PickupBgFrame").expect("PickupBgFrame");
    let placed = context.sheet.get(&icon.src).expect("the atlas is loaded");
    assert_eq!((placed.width, placed.height), (2048, 1024), "HUD_2048.gnf");
    let blank = oag_hud::draw_list(&context, &oag_hud::Readout::blank());
    let table = oag_omega::hud::PICKUP_ICON_UV_2048;
    assert_eq!(
        [icon.uv[2], icon.uv[3]],
        [170.0, 172.0],
        "the layout authors a rect of the doubled size"
    );
    let mut seen = BTreeSet::new();
    for weapon in Weapon::ALL {
        let Some(uv) = table[weapon.index()] else {
            continue;
        };
        let readout = oag_hud::Readout {
            pickup: Some(weapon),
            pickup_fly: Some(f32::MAX),
            pickup_pop: Some([1.0, 1.0]),
            ..oag_hud::Readout::blank()
        };
        let drawn = oag_hud::draw_list(&context, &readout);
        let want = placed.sheet_rect(uv.map(f32::from));
        let rect = drawn
            .sprites
            .iter()
            .filter(|draw| !blank.sprites.contains(draw))
            .find_map(|draw| match draw {
                oag_ui::frontend::Draw::Sprite { rect, uv, .. } if *uv == want => Some(*rect),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{weapon:?}: no draw of {uv:?}"));
        assert_eq!(
            [rect[2], rect[3]],
            [icon.rect[2], icon.rect[3]],
            "{weapon:?}"
        );
        let centre = [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5];
        let slot = [
            frame.rect[0] + frame.rect[2] * 0.5 + 2.0,
            frame.rect[1] + frame.rect[3] * 0.5,
        ];
        assert!(
            (centre[0] - slot[0]).abs() < 1e-3 && (centre[1] - slot[1]).abs() < 1e-3,
            "{weapon:?}: {centre:?} against {slot:?}"
        );
        // The rect is a disc of the atlas: opaque in the middle, clear in the corners and
        // about pi/4 covered.
        let [u, v, w, h] = uv.map(u32::from);
        let alpha = |x: u32, y: u32| {
            let at = ((placed.y + v + y) * context.sheet.width + placed.x + u + x) * 4 + 3;
            context.sheet.rgba[at as usize]
        };
        assert!(alpha(w / 2, h / 8) > 128, "{weapon:?}: clear above centre");
        for (x, y) in [(2, 2), (w - 3, 2), (2, h - 3), (w - 3, h - 3)] {
            assert!(alpha(x, y) < 32, "{weapon:?}: opaque corner ({x}, {y})");
        }
        let opaque = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|(x, y)| alpha(*x, *y) > 128)
            .count();
        let share = opaque as f32 / (w * h) as f32;
        assert!((0.72..0.82).contains(&share), "{weapon:?}: {share}");
        assert!(seen.insert(uv), "{weapon:?} shares another weapon's rect");
    }
    assert_eq!(seen.len(), 11, "every weapon 2048 grants");
}

/// **The race the Race Box starts on a 2048-era circuit runs the executable's lap table**, D to
/// A+ (`docs/formats/omega-status.md`, "Laps."): the original reads `LAP 1/4` at C (Flash) and B
/// (Rapier) and `LAP 1/5` at A (Phantom). A time trial runs the same counts, a Speed Lap none, and
/// an HD-era circuit keeps the engine's table.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn a_2048_era_circuit_runs_the_original_s_laps_per_class() {
    if omega().is_none() {
        return;
    }
    let laps_in = |mode: oag_race::Mode, track: &str, class: &str| {
        let source = omega().expect("checked above");
        let sim = oag_raceplay::load_sim(&oag_raceplay::Options {
            source: source.display().to_string(),
            track: Some(track.to_string()),
            class: class.to_string(),
            // 2048's own ships are the ones that author the SUPERPHANTOM class.
            team: Some(r"Feisar2048\3".to_string()),
            mode,
            seed: Some(1),
            no_effects: true,
            ..oag_raceplay::Options::default()
        })
        .expect("an Omega race loads");
        oag_raceplay::Race::start(sim.setup, oag_raceplay::ViewSetup::headless(), sim.modules)
            .readout()
            .laps
    };
    let laps_of = |track: &str, class: &str| laps_in(oag_race::Mode::SingleRace, track, class);
    for (class, laps) in [
        ("venom", 3),
        ("flash", 4),
        ("rapier", 4),
        ("phantom", 5),
        ("superphantom", 6),
    ] {
        assert_eq!(laps_of(ALTIMA_2048, class), laps, "{class}");
    }
    assert_eq!(
        laps_in(oag_race::Mode::TimeTrial, ALTIMA_2048, "superphantom"),
        6,
        "a time trial reads the same table"
    );
    assert_eq!(
        laps_of(TECH_DE_RA, "venom"),
        3,
        "HD's own circuits keep the engine's table"
    );
    assert_eq!(laps_of(TECH_DE_RA, "rapier"), 4);
}

/// Every widget name `ART_2048` and the 2048 lineage carry is authored by Omega's own copy of
/// the `2048_hud` set, so the inheritance is a name that matches, not one that matches nothing.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omega_2048_mode_hud_names_are_authored_by_its_layouts() {
    let Some(mut archives) = open() else { return };
    let h = oag_omega::hud::LAYOUTS_2048;
    let mut names = BTreeSet::new();
    for root in [
        h.arcade,
        h.elimination,
        h.time_trial,
        h.speed_lap,
        h.zone,
        h.detonator,
    ] {
        let c = composed(&mut archives, root);
        assert!(c.missing.is_empty(), "{root}: missing {:?}", c.missing);
        names.extend(c.layout.sprites.iter().map(|s| s.name.clone()));
        names.extend(c.layout.labels.iter().map(|l| l.name.clone()));
    }
    let art = oag_omega::hud::ART_2048;
    let mut wanted: Vec<&str> = art.always_on.to_vec();
    wanted.extend(art.shield_drain_widget);
    if let oag_title::hud::Sights::Concentric {
        seeking, locked, ..
    } = art.sights
    {
        wanted.extend(seeking.iter());
        wanted.extend(locked.iter());
    }
    assert!(
        art.shield_drain_widget.is_some(),
        "a Shield draws its drain"
    );
    let missing: Vec<&&str> = wanted.iter().filter(|n| !names.contains(**n)).collect();
    assert!(missing.is_empty(), "not authored by Omega: {missing:?}");
}

/// **Omega's 2048 mode draws 2048's radar round the craft** (`docs/ghidra/functions/ps4-omega-eu/hud-radar.md`):
/// its `2048_hud\Arcade_HUD.xml` includes `HUD_half_radar.xml`, whose `Radar` and `PlayerDot` sit at
/// `(480, 439)` in the 544-line space, and the bind (`FUN_012d1590`) never hides either. Dropping
/// either name from `ART_2048.always_on` fails this.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omega_2048_mode_draws_the_half_radar_round_the_craft() {
    let Some(mut archives) = open() else { return };
    let layout = composed(&mut archives, r"Data\XML\2048_hud\Arcade_HUD.xml").layout;
    let radar = layout.sprite("Radar").expect("Radar");
    assert_eq!(radar.rect, [381.75, 439.0, 197.25, 54.0]);
    assert_eq!(radar.uv, [8.0, 1676.0, 752.0, 208.0]);
    let dot = layout.sprite("PlayerDot").expect("PlayerDot");
    assert_eq!(dot.rect, [464.25, 433.0, 31.5, 12.0]);
    for name in ["Radar", "PlayerDot"] {
        assert!(oag_omega::hud::ART_2048.always_on.contains(&name), "{name}");
    }
}

/// **The 2048-mode radar draws the dot of a craft behind the player where the law puts it**
/// (`docs/ghidra/functions/ps4-omega-eu/hud-radar.md`, "The dots"): a craft 100 units dead behind
/// is `RadarDot3`'s sprite moved down by `0.5 * 54` (`t = 0.5`, `y = f * t * half_height * -2`),
/// 191/255 white, and a readout with no blip draws no dot. Dropping the dot draw from the HUD's
/// list, or `Radar` from `ART_2048.always_on`, fails this.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omega_2048_mode_draws_a_radar_dot_for_a_craft_behind() {
    if omega().is_none() {
        return;
    }
    let loaded = load_on(ALTIMA_2048, "venom");
    let context = loaded.hud.context().expect("the layout parses");
    let mut readout = oag_hud::Readout::blank();
    let without = oag_hud::draw_list(&context, &readout);
    let mut slots = readout.radar_blips.get();
    slots[3] =
        oag_hud::radar::Blip::from_offset([0.0, 0.0, 100.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]);
    readout.radar_blips = slots.into();
    let with = oag_hud::draw_list(&context, &readout);
    assert_eq!(with.sprites.len(), without.sprites.len() + 1);
    let layout = loaded.hud.layout.as_ref().expect("the layout composes");
    let dot = layout.sprite("RadarDot3").expect("RadarDot3");
    let drawn = with
        .sprites
        .iter()
        .find(|draw| !without.sprites.contains(draw))
        .expect("the extra draw");
    let oag_ui::frontend::Draw::Sprite { rect, color, .. } = drawn else {
        panic!("a sprite: {drawn:?}");
    };
    let scale = rect[2] / dot.rect[2];
    // At the rim (200 units) the same dot sits 27 layout pixels lower still and is 127/255 white.
    let mut slots = readout.radar_blips.get();
    slots[3] =
        oag_hud::radar::Blip::from_offset([0.0, 0.0, 200.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]);
    readout.radar_blips = slots.into();
    let rim = oag_hud::draw_list(&context, &readout);
    let oag_ui::frontend::Draw::Sprite {
        rect: rim_rect,
        color: rim_color,
        ..
    } = rim
        .sprites
        .iter()
        .find(|draw| !without.sprites.contains(draw))
        .expect("the rim draw")
    else {
        panic!("a sprite");
    };
    assert!(
        (rim_rect[0] - rect[0]).abs() < 1e-3,
        "straight behind stays on x"
    );
    assert!(
        ((rim_rect[1] - rect[1]) / scale - 27.0).abs() < 1e-2,
        "{rect:?} -> {rim_rect:?} at {scale}"
    );
    assert!((rim_color[3] - 127.0 / 255.0).abs() < 1e-3, "{rim_color:?}");
    assert!((color[3] - 191.0 / 255.0).abs() < 1e-3, "{color:?}");
}

/// **An HD-era Omega Zone race names the class over `ZONE`** off the zone counter, by Omega's own
/// fourteen-record table (`docs/ghidra/functions/ps4-omega-eu/zone-speed-class-ladder.md`):
/// `FLASH` at zone 5 as the original's frame reads, `SUB-RAPIER` at 7, each resolved by Omega's
/// language plugin and none a raw `MSC_*` key.
///
/// Fails if `HudArt::zone_speed_classes` is dropped from Omega (nothing is drawn), if the ids stop
/// resolving against Omega's own plugin (the raw key is drawn), or if a threshold moves.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn an_hd_era_zone_race_names_the_speed_class_in_the_players_language() {
    if omega().is_none() {
        return;
    }
    let source = omega().expect("checked above");
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        track: Some(TECH_DE_RA.to_string()),
        mode: oag_race::Mode::Zone,
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("an Omega Zone race loads");
    let context = loaded.hud.context().expect("the layout parses");
    let drawn = |zone: u32| -> Vec<String> {
        let frame = oag_hud::draw_list(
            &context,
            &oag_hud::Readout {
                zone,
                ..oag_hud::Readout::blank()
            },
        );
        frame
            .hud_text
            .iter()
            .chain(&frame.small_text)
            .filter_map(|draw| match draw {
                oag_ui::frontend::Draw::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    for (zone, name) in [
        (2, "VENOM"),
        (3, "SUB-FLASH"),
        (5, "FLASH"),
        (7, "SUB-RAPIER"),
        (35, "ZEN"),
        (75, "SUPERSONIC"),
    ] {
        let text = drawn(zone);
        assert!(
            text.iter().any(|line| line == name),
            "zone {zone}: {text:?}"
        );
        assert!(
            !text
                .iter()
                .any(|line| line.starts_with("MSC_") || line.starts_with("IG_HUD_")),
            "zone {zone} drew a raw string key: {text:?}"
        );
    }
}
