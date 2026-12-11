//! The race box's two selection screens against the disc they are read off:
//! `Track Creation` and `Team Selection` in `Selection_Definition.xml`, the
//! ratings in `Definition.xml`, and the two preview meshes each screen shows.
//!
//! `#[ignore]`d: needs a real image under `data/images/`. `just test-data`.
//!
//! # What this pins that the unit tests cannot
//!
//! `oag_ui_screens::picker`'s own tests parse a hand-written miniature of the file.
//! This reads the real one through the same boot the game uses, so the two
//! parser gaps that hid the screens for a day - `<Item>`/`<LeftLayer>` not
//! being walked, and `OffsetX`/`OffsetY` not being summed - would fail here
//! rather than draw an empty panel. The numbers are the XML's own, checked
//! against `docs/ui/selection-screens.md`'s capture.

use std::path::PathBuf;

use oag_game::boot;
use oag_ui::language::StringTable;
use oag_ui_screens::picker::{Details, Entry, Kind, Picker};

mod lists;

fn image() -> Option<PathBuf> {
    oag_testdata::image("data/images/pulse-psp-usa.chd")
}

fn shell(path: &std::path::Path) -> boot::Shell {
    let options = boot::Options {
        source: path.to_string_lossy().into_owned(),
        language: None,
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(1),
        // Every assertion here is about the XML and two meshes; nothing pays
        // for a decode.
        no_video: true,
        find_texture_packs: None,
    };
    boot::load_shell(&options).expect("the shell loads").0
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn both_screens_read_with_their_panel_at_the_authored_offset() {
    let Some(path) = image() else {
        return;
    };
    let shell = shell(&path);
    let track = shell.track_select.as_ref().expect("Track Creation reads");
    let ship = shell.ship_select.as_ref().expect("Team Selection reads");

    // `<LeftLayer OffsetX="290" OffsetY="25">` holds `Infogradient` at
    // `y="1"`, so the panel is at (290, 26); `Team Selection`'s layer is
    // `OffsetY="45"`, so its panel is twenty lower.
    assert_eq!(track.panel, [290.0, 26.0, 170.0, 200.0]);
    assert_eq!(ship.panel, [290.0, 46.0, 170.0, 162.0]);

    // The three stat rules under `<Item name="line bg1" OffsetY="142">` and
    // its siblings: two 85-wide gradient halves each, at the layer's x.
    let rules: Vec<(f32, f32)> = track
        .screen
        .fills
        .iter()
        .filter(|fill| fill.gradient.is_some() && fill.height == Some(14.0))
        .map(|fill| (fill.x, fill.y))
        .collect();
    assert_eq!(
        rules,
        vec![
            (290.0, 167.0),
            (375.0, 167.0),
            (290.0, 182.0),
            (375.0, 182.0),
            (290.0, 197.0),
            (375.0, 197.0)
        ],
        "{rules:?}"
    );

    // The four rating bars, `<Item OffsetY="44">` and on, at x="65" y="3"
    // inside the `OffsetX="14"` group under the `OffsetY="45"` layer:
    // 290 + 14 + 65 across, 45 + 44 + 3 down.
    let bars: Vec<(String, f32, f32)> = ship
        .screen
        .images
        .iter()
        .filter(|image| image.name.as_deref().is_some_and(|n| n.ends_with(" Bar")))
        .map(|image| (image.name.clone().unwrap(), image.x, image.y))
        .collect();
    assert_eq!(
        bars,
        vec![
            ("Speed Bar".to_string(), 369.0, 92.0),
            ("Thrust Bar".to_string(), 369.0, 107.0),
            ("Handling Bar".to_string(), 369.0, 122.0),
            ("Shield Bar".to_string(), 369.0, 137.0),
            ("Loyalty Bar".to_string(), 304.0, 181.0),
        ],
        "{bars:?}"
    );
    // The livery arrows are children of the `skin` text widget.
    assert!(
        ship.screen
            .images
            .iter()
            .any(|image| image.name.as_deref() == Some("skin left arrow")),
        "{:?}",
        ship.screen.images
    );
    // Every image the two screens name is in the sheet, `hex_bg.mip` included.
    for image in track.screen.images.iter().chain(&ship.screen.images) {
        assert!(
            shell.sprites.get(&image.src).is_some(),
            "{} is not in the sprite sheet",
            image.src
        );
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_ratings_are_the_ones_the_capture_shows() {
    let Some(path) = image() else {
        return;
    };
    let shell = shell(&path);
    let rating = |id: &str| {
        shell
            .teams
            .iter()
            .find(|team| team.id == id)
            .and_then(|team| team.rating)
            .map(|r| [r.speed, r.thrust, r.handling, r.shield])
    };
    // `docs/ui/selection-screens.md`: the four bars on the 2026-09-09
    // PPSSPP capture, team by team.
    assert_eq!(rating("Assegai"), Some([8, 8, 9, 7]));
    assert_eq!(rating("Qirex"), Some([8, 7, 8, 9]));
    assert_eq!(rating("AG_Systems"), Some([7, 9, 9, 8]));
    assert_eq!(rating("Piranha"), Some([10, 6, 6, 9]));
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_preview_meshes_resolve_and_are_what_the_screens_show() {
    let Some(path) = image() else {
        return;
    };
    let mut archives = oag_assets::Archives::open(&path.to_string_lossy(), oag_pulse::TITLE)
        .expect("the archives open");
    // The circuit outline: a single ribbon at track scale, not a flythrough
    // - its radius is the circuit's own, hundreds of units, on 364 vertices.
    let blob = archives
        .read_name(r"Data\Environments\16_Track\FE\forward.vex")
        .expect("the outline resolves");
    let outline = oag_mesh::mesh::build("outline", &blob).expect("it decodes");
    assert_eq!(outline.vertices.len(), 364);
    assert!(
        outline.radius > 500.0,
        "track scale, not a corridor: radius {}",
        outline.radius
    );
    // The craft: the front-end hull, a few units across.
    let blob = archives
        .read_name(r"Data\Ships\Assegai\ship_FE.vex")
        .expect("the hull resolves");
    let hull = oag_mesh::mesh::build("hull", &blob).expect("it decodes");
    assert!(hull.vertices.len() > 1000, "{}", hull.vertices.len());
    assert!(hull.radius < 20.0, "craft scale: radius {}", hull.radius);
}

/// Pulse's Ship Select turns nothing in code: every team's own `screen.xml` places its
/// `ship_FE.vex` at its authored `Mode3D` origin, depth and `RotX`/`RotY` (Assegai: origin (120, 20), `z = -15`, `RotX = RotY = 0.4`), and the sway
/// is the hull's own `Anim Transform` (a 5.98 s loop on Assegai), which moves the hull.
/// Measured against a PPSSPP capture of Assegai at the game's own node clock
/// (`docs/ui/selection-screens.md`, "The craft sways, it does not turn").
#[test]
#[ignore = "needs a disc image in data/images/"]
fn every_craft_is_placed_by_its_own_screen_xml_and_sways_on_its_own_anim_transform() {
    let Some(path) = image() else {
        return;
    };
    let shell = shell(&path);
    let mut archives = oag_assets::Archives::open(&path.to_string_lossy(), oag_pulse::TITLE)
        .expect("the archives open");
    assert!(shell.teams.len() >= 8, "{}", shell.teams.len());
    for team in &shell.teams {
        let mut report = Vec::new();
        let (show, _) = oag_game::preview::slideshow(
            &mut archives,
            &team.location,
            false,
            &[],
            &StringTable::default(),
            &mut report,
        )
        .unwrap_or_else(|e| panic!("{}: {e:#}", team.location));
        let model = show
            .model
            .as_ref()
            .unwrap_or_else(|| panic!("{}: no Mode3D model", team.location));
        assert_eq!(model.src, format!(r"{}\ship_FE.vex", team.location));
        // (OriginY, z, RotX) per team, as authored; OriginX 120 and RotY 0.4 are shared.
        let want = match team.location.rsplit('\\').next().unwrap_or_default() {
            "Assegai" | "Qirex" | "Piranha" => (20.0, -15.0, 0.4),
            "Feisar" | "AG_Systems" | "EGX" => (23.0, -13.0, 0.4),
            "Goteki" => (25.0, -15.0, 0.35),
            "Triakis" => (28.0, -16.0, 0.3),
            other => panic!("a team this test does not know: {other}"),
        };
        assert_eq!(
            (model.origin, model.position, model.rotation),
            ([120.0, want.0], [0.0, 0.0, want.1], [want.2, 0.4]),
            "{}",
            team.location
        );
        assert!(
            oag_game::preview::mode3d_view_projection(model, oag_display::space::Space::PSP)
                .is_some(),
            "{}: the camera is usable with farZ defaulted",
            team.location
        );
        let blob = archives.read_name(&model.src).expect("the hull resolves");
        let hull = oag_mesh::mesh::build("hull", &blob).expect("it decodes");
        let swaying = hull.sample_anim_nodes(0.0) != hull.sample_anim_nodes(1.5);
        assert!(
            swaying,
            "{}: the hull's Anim Transform moves it",
            team.location
        );
    }
    // Assegai's sway is a 359-frame loop: the same pose one loop on.
    let blob = archives
        .read_name(r"Data\Ships\Assegai\ship_FE.vex")
        .expect("the hull resolves");
    let hull = oag_mesh::mesh::build("hull", &blob).expect("it decodes");
    let (a, b) = (
        hull.sample_anim_nodes(1.5),
        hull.sample_anim_nodes(1.5 + 359.0 / 60.0),
    );
    for (x, y) in a.iter().flatten().zip(b.iter().flatten()) {
        assert!((x - y).abs() < 1e-3, "{x} against {y}");
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_track_picker_draws_the_discs_own_rows() {
    let Some(path) = image() else {
        return;
    };
    let shell = shell(&path);
    let layout = shell.track_select.as_ref().expect("Track Creation reads");
    let entries: Vec<Entry> = shell
        .tracks
        .iter()
        .map(|track| Entry {
            id: track.id.clone(),
            label: shell.strings.get_or_id(&track.id).to_string(),
            details: Details::Track {
                info: ["-".into(), "-".into(), "-".into()],
                emblem: None,
                icon: None,
                reversed: false,
                model_pose: None,
            },
        })
        .collect();
    let picker = Picker::new(Kind::Track, entries, Some("16_Track"), None);
    let face = shell.menu_font.as_ref().unwrap_or(&shell.font);
    let skin = oag_ui::menu::Skin::new(shell.menu_skin, shell.space, face.line_height);
    let layers = oag_ui_screens::picker::draw_list(
        &picker,
        layout,
        &skin,
        &shell.frame,
        None,
        false,
        &|src| shell.sprites.get(src),
        &|text| oag_ui::font::measure(face, text),
    );
    let texts: Vec<String> = layers
        .body
        .iter()
        .filter_map(|draw| match draw {
            // `font="default"` text is a `FacedText` in the `Default` role
            // since the picker draws it in its own face.
            oag_ui::frontend::Draw::Text { text, .. }
            | oag_ui::frontend::Draw::FacedText { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    // The counter - over the disc's own circuits, no pack mounted here -
    // the three stat titles off the string table, and the circuit's own
    // name: none of them spelled in this repository.
    let counter = format!("1 / {}", shell.tracks.len());
    assert!(texts.contains(&counter), "{counter}: {texts:?}");
    // The first row's label is the class's `MSC_DISTANCE`, not the XML's `IG_HUD_DISTANCE`
    // (`oag_title::FrontEnd::track_label_overrides`).
    for id in ["MSC_DISTANCE", "IG_HUD_LAP_REC", "ER_RR"] {
        let title = shell
            .strings
            .get(id)
            .expect("the string table names the row");
        assert!(texts.iter().any(|t| t == title), "{title:?} in {texts:?}");
    }
    let sprites = layers
        .body
        .iter()
        .filter(|draw| matches!(draw, oag_ui::frontend::Draw::Sprite { .. }))
        .count();
    assert_eq!(sprites, 2, "up arrow, down arrow");
    // The hex grid is the 32x16 tile repeated, not a patch of the sheet.
    let tiled: Vec<[f32; 2]> = layers
        .body
        .iter()
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::TiledSprite { repeat, .. } => Some(*repeat),
            _ => None,
        })
        .collect();
    assert_eq!(tiled, vec![[340.0 / 32.0, 120.0 / 16.0]], "{tiled:?}");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_circuits_own_screen_xml_is_the_slideshow_behind_the_window() {
    let Some(path) = image() else {
        return;
    };
    let mut archives = oag_assets::Archives::open(&path.to_string_lossy(), oag_pulse::TITLE)
        .expect("the archives open");
    let mut report = Vec::new();
    let (show, blobs) = oag_game::preview::slideshow(
        &mut archives,
        r"Data\Environments\16_Track",
        false,
        &[],
        &StringTable::default(),
        &mut report,
    )
    .expect("16_Track authors a screen.xml with an Info chain");
    assert!(report.is_empty(), "{report:?}");
    // Info -> Info2 -> Info3 -> Info4 -> Info3 Close -> Info2 Close, two
    // seconds apiece, one card deeper per step and back - see
    // `docs/ui/selection-screens.md`.
    let names: Vec<&str> = show.states().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Top",
            "Info",
            "Info2",
            "Info2 Close",
            "Info3",
            "Info3 Close",
            "Info4"
        ]
    );
    assert_eq!(show.at(0.0).images.len(), 1);
    assert_eq!(show.at(7.0).name, "Info4");
    assert_eq!(show.at(7.0).images.len(), 7, "four cards and three shadows");
    assert_eq!(show.at(12.5).name, "Info");
    // Four cards and the shadow, every one on the disc and 256x128 / 128x64.
    assert_eq!(blobs.len(), 5, "{:?}", show.sources());
    let sheet = oag_hud::sprite::Sheet::build(&blobs, &mut report);
    let card = sheet
        .get(r"Data\Environments\16_Track\FE\image_01.mip")
        .expect("the first card decodes");
    assert_eq!((card.width, card.height), (256, 128));
    let shadow = sheet
        .get(r"Data\FE\Images\track_sel_shadow.mip")
        .expect("the shadow decodes");
    assert_eq!((shadow.width, shadow.height), (128, 64));
    // And the same file places the outline: the disc's own pose, carried.
    let model = show.model.as_ref().expect("the Mode3D model reads");
    assert_eq!(model.src, r"Data\Environments\16_Track\FE\forward.vex");
    assert_eq!(model.position, [0.0, -300.0, -3700.0]);
    // Zone mode has its own file and its own chain.
    let (zone, _) = oag_game::preview::slideshow(
        &mut archives,
        r"Data\Environments\16_Track",
        true,
        &[],
        &StringTable::default(),
        &mut report,
    )
    .expect("16_Track authors a screen_zone.xml");
    assert_eq!(zone.at(0.0).name, "Zone");
    assert!(
        zone.sources()[0].ends_with(r"\FE\zone_01.mip"),
        "{:?}",
        zone.sources()
    );
}

/// The PS2 pressing: the same screens on its own grid, `Team Selection`'s
/// widgets read under the PSP's names, both previews textured off their
/// sibling sets, and a five-card slideshow with the Zone chain in the same
/// file. See `docs/ui/selection-screens.md`'s PS2 section.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_ps2_pressing_reads_the_same_screens_on_its_own_grid() {
    let Some(path) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    let shell = shell(&path);
    let track = shell.track_select.as_ref().expect("Track Creation reads");
    let ship = shell.ship_select.as_ref().expect("Team Selection reads");
    // The scale each heading is authored at, off the same boot: `Additional`'s and `extras`' own
    // `Text` authors none (1.0), every other screen's `FEGlobals->TitleScale` (0.8). A page the
    // disc does not stand behind keeps the skin's.
    for (page, scale) in [
        ("options", Some(1.0)),
        ("extras", Some(1.0)),
        ("pulse-options", Some(1.0)),
        ("pulse-main", Some(0.8)),
        ("records", None),
    ] {
        assert_eq!(shell.frame.heading_scale(page), scale, "{page}");
    }
    // `<Item OffsetX="387" OffsetY="41">` on `Track Creation`, `OffsetY="74"`
    // on `Team Selection` - the PSP's 290/25 and 290/45 scaled.
    assert_eq!(track.panel, [387.0, 43.0, 227.0, 329.0]);
    assert_eq!(ship.panel, [387.0, 76.0, 227.0, 267.0]);
    assert!(
        (track.scale[0] - 4.0 / 3.0).abs() < 1e-5,
        "{:?}",
        track.scale
    );
    // Neither pressing authors a `<Menu>` on a selection screen - Pulse shows
    // the selected entry alone in named `<Text>` widgets, where Pure lists
    // every entry. So `picker`'s entry list draws nothing on either, which is
    // what keeps this shared machinery from putting a second list over
    // Pulse's single-entry display.
    assert!(track.screen.menu.is_none());
    assert!(ship.screen.menu.is_none());
    // `honey0`, `Speed Bar0`, `Infogradient0` on the disc; bare here.
    assert!(
        ship.screen
            .texts
            .iter()
            .any(|t| t.name.as_deref() == Some("honey"))
    );
    assert!(
        ship.screen
            .images
            .iter()
            .any(|i| i.name.as_deref() == Some("Speed Bar"))
    );
    assert!(
        !ship
            .screen
            .texts
            .iter()
            .any(|t| t.name.as_deref().is_some_and(|n| n.ends_with('0'))),
        "{:?}",
        ship.screen
            .texts
            .iter()
            .filter_map(|t| t.name.clone())
            .collect::<Vec<_>>()
    );

    let mut archives = oag_assets::Archives::open(&path.to_string_lossy(), oag_pulse::TITLE)
        .expect("the archives open");
    for entry in [
        r"Data\Environments\16_Track\FE\forward.vex",
        r"Data\Ships\Assegai\ship_FE.vex",
    ] {
        let model = oag_game::preview::model(&mut archives, entry).expect(entry);
        assert!(!model.textures.is_empty(), "{entry} names textures");
        assert!(
            model.textures.iter().any(Option::is_some),
            "{entry}: no texture resolved off the sibling set - it would draw white"
        );
    }
    let mut report = Vec::new();
    let (show, blobs) = oag_game::preview::slideshow(
        &mut archives,
        r"Data\Environments\16_Track",
        false,
        &[],
        &StringTable::default(),
        &mut report,
    )
    .expect("the PS2 16_Track authors a screen.xml");
    assert!(report.is_empty(), "{report:?}");
    assert_eq!(show.at(9.0).name, "Info5", "five cards on the PS2");
    assert_eq!(blobs.len(), 6, "{:?}", show.sources());
    let (zone, _) = oag_game::preview::slideshow(
        &mut archives,
        r"Data\Environments\16_Track",
        true,
        &[],
        &StringTable::default(),
        &mut report,
    )
    .expect("the Zone chain is in the same file");
    assert_eq!(zone.at(0.0).name, "Zone");
}

/// The PS2's Ship Select takes the `Mode3D` path: every team's own `screen.xml` authors a
/// `Mode3D` model on the PS2 too (Assegai `x -6 y 2 z -15`, `RotX 0.4`, `RotY 0.7`, `Origin 120, 20`),
/// `placed_mode3d` plays it without the `Origin`, and the hull lands left of the stat panel
/// (`docs/ui/selection-screens.md`, "The PS2's craft").
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_ps2s_ship_select_places_every_hull_left_of_the_stat_panel_from_its_own_mode3d() {
    let Some(path) = oag_testdata::image("data/images/pulse-ps2-eu.chd") else {
        return;
    };
    let shell = shell(&path);
    let panel_left = shell
        .ship_select
        .as_ref()
        .expect("Team Selection reads")
        .panel[0];
    let space = oag_display::space::Space::PS2;
    let mut archives = oag_assets::Archives::open(&path.to_string_lossy(), oag_pulse::TITLE)
        .expect("the archives open");
    assert!(shell.teams.len() >= 8, "{}", shell.teams.len());
    for team in &shell.teams {
        let mut report = Vec::new();
        let (show, _) = oag_game::preview::slideshow(
            &mut archives,
            &team.location,
            false,
            &[],
            &StringTable::default(),
            &mut report,
        )
        .unwrap_or_else(|e| panic!("{}: {e:#}", team.location));
        let authored = show
            .model
            .as_ref()
            .unwrap_or_else(|| panic!("{}: no Mode3D model on the PS2", team.location));
        check_the_shared_pages_halves(&shell, &show, &team.location);
        let placed = oag_game::preview::placed_mode3d(authored, Kind::Ship, space);
        assert_eq!(placed.origin, [0.0, 0.0], "{}", team.location);
        let (view_projection, model) =
            oag_game::preview::mode3d_view_projection(&placed, space).expect("usable camera");
        let clip = view_projection * model * oag_core::math::Vec4::new(0.0, 0.0, 0.0, 1.0);
        let x = (clip.x / clip.w + 1.0) * 0.5 * space.size.0;
        assert!(
            x > 0.0 && x < panel_left - 100.0,
            "{}: the hull's middle lands at x {x}, the stat panel starts at {panel_left}",
            team.location
        );
    }
}

/// The shared two-person page places each half's craft by the team's own `Info0` and `Info1`
/// states, which every PS2 team authors alike and the PSP borrows
/// (`oag_ui_screens::picker::borrow::PS2_CRAFT_POSES`): one in the upper half, one in the lower.
fn check_the_shared_pages_halves(
    shell: &boot::Shell,
    show: &oag_ui_screens::picker::slideshow::Slideshow,
    team: &str,
) {
    let space = oag_display::space::Space::PS2;
    let halves = shell
        .ship_select_split
        .as_ref()
        .expect("the split page reads");
    for (seat, layout) in halves.iter().enumerate() {
        let authored = show
            .seat_model(seat)
            .unwrap_or_else(|| panic!("{team}: no Info{seat} Mode3D"));
        assert_eq!(
            (authored.position, authored.rotation),
            oag_ui_screens::picker::borrow::PS2_CRAFT_POSES[seat],
            "{team}: Info{seat}"
        );
        let picked = layout.mode3d_model(show).expect("a pose");
        assert_eq!(&picked, authored, "{team}: half {seat} takes its own state");
        let placed = oag_game::preview::placed_mode3d(&picked, Kind::Ship, space);
        let (view_projection, model) =
            oag_game::preview::mode3d_view_projection(&placed, space).expect("usable camera");
        let clip = view_projection * model * oag_core::math::Vec4::new(0.0, 0.0, 0.0, 1.0);
        let y = (1.0 - clip.y / clip.w) * 0.5 * space.size.1;
        let [_, top, _, height] = layout.preview;
        assert!(
            y > top && y < top + height,
            "{team}: half {seat}'s craft lands at y {y}, outside its column {top} to {}",
            top + height
        );
    }
}

/// Pure: same definition file name as Pulse's, different screen name for the
/// track picker (`Track Selection`, not `Track Creation`), and **no preview
/// mesh at all** - both screens preview with the stills the selected entry's
/// own `screen.xml` authors, out of `FEData.wad`. See
/// `docs/formats/race-setup.md`.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pure_reads_its_own_screen_names_and_previews_with_stills() {
    let Some(path) = oag_testdata::image("data/images/pure-psp-eu.chd") else {
        return;
    };
    let shell = shell(&path);
    let track = shell.track_select.as_ref().expect("Track Selection reads");
    let ship = shell.ship_select.as_ref().expect("Team Selection reads");
    assert_eq!(track.title, "Track Selection");
    assert_eq!(ship.title, "Team Selection");
    // And Pure's own shape: one `<Menu>` per screen and no named `<Text>`, so
    // it lists every entry where Pulse shows the selected one alone.
    for (what, layout) in [("track", track), ("ship", ship)] {
        let menu = layout
            .screen
            .menu
            .as_ref()
            .unwrap_or_else(|| panic!("{what} authors a Menu widget"));
        assert_eq!((menu.x, menu.y), (21.0, 45.0), "{what}");
        // `FEGlobals->MenuScale` and `FEGlobals->TextColor`, the latter out
        // of the style skin.
        assert!((menu.scale - 1.15).abs() < 1e-5, "{what}: {}", menu.scale);
        assert_eq!(menu.color, 0xFF11_ACD0, "{what}");
    }
    // The title says it previews with stills, and that is what stops the
    // pickers reaching for a `.vex` that is not on this disc.
    assert!(!oag_pure::FRONT_END.preview_meshes);
    assert!(oag_pulse::FRONT_END.preview_meshes);

    // The style skin's globals, which is where every colour Pure's selection
    // screens draw in lives - not in the front-end root the way Pulse's do.
    // Without them the stills tint white on a white front end and the
    // picture is not wrong but absent.
    let globals: Vec<(&str, &str)> = shell
        .screens
        .globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    for (key, value) in [
        ("ShipColor", "0xFF99D9E8"),
        ("TrackColor", "0xFF99D9E8"),
        ("TextColor", "0xFF11ACD0"),
    ] {
        assert_eq!(
            shell.screens.globals.get(key).map(String::as_str),
            Some(value),
            "{key} comes from Data\\Skins\\Default\\Skin.xml"
        );
    }

    let mut archives = oag_assets::Archives::open(&path.to_string_lossy(), oag_pure::TITLE)
        .expect("the archives open");
    // Three stills a piece, two seconds each, cycling - `Info` (a 3/4 view),
    // `Side`, `Top`, then round again. That cycle is what a 2026-09-10 PPSSPP
    // capture read as a rotating 3D model.
    for (location, srcs) in [
        (
            r"Data\Ships\Feisar",
            [
                r"Data\Ships\Feisar\Images\feisar3D.mip",
                r"Data\Ships\Feisar\Images\feisarside.mip",
                r"Data\Ships\Feisar\Images\feisartop.mip",
            ],
        ),
        (
            r"Data\Environments\01_Vineta_K",
            [
                r"Data\Environments\01_Vineta_K\Images\Track_1.mip",
                r"Data\Environments\01_Vineta_K\Images\Track_2.mip",
                r"Data\Environments\01_Vineta_K\Images\Track_3.mip",
            ],
        ),
    ] {
        let mut report = Vec::new();
        let (show, blobs) = oag_game::preview::slideshow(
            &mut archives,
            location,
            false,
            &globals,
            &StringTable::default(),
            &mut report,
        )
        .unwrap_or_else(|e| panic!("{location} authors a screen.xml chain: {e:#}"));
        assert!(report.is_empty(), "{report:?}");
        let names: Vec<&str> = show.states().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Info", "Side", "Top"], "{location}");
        assert_eq!(show.sources(), srcs, "{location}");
        assert_eq!(show.at(0.0).name, "Info");
        assert_eq!(show.at(2.5).name, "Side");
        assert_eq!(show.at(4.5).name, "Top");
        assert_eq!(show.at(6.5).name, "Info", "the chain closes on itself");
        // One still at a time, unlike Pulse's stack of cards.
        assert_eq!(show.at(0.0).images.len(), 1);
        // Tinted out of the style skin, not left white.
        assert_eq!(show.at(0.0).images[0].color, 0xFF99_D9E8);

        assert_eq!(blobs.len(), 3);
        let sheet = oag_hud::sprite::Sheet::build(&blobs, &mut report);
        for src in srcs {
            let placed = sheet.get(src).unwrap_or_else(|| panic!("{src} decodes"));
            assert_eq!((placed.width, placed.height), (256, 128), "{src}");
        }
    }

    // Zone circuits name the chain `screen_z.xml` and still start it at
    // `Info`, where Pulse's Zone chain is a `Zone` state in `screen_zone.xml`.
    let mut report = Vec::new();
    let (zone, blobs) = oag_game::preview::slideshow(
        &mut archives,
        r"Data\Zone\01_Zone",
        true,
        &globals,
        &StringTable::default(),
        &mut report,
    )
    .expect("01_Zone authors a screen_z.xml chain");
    assert_eq!(zone.at(0.0).name, "Info");
    assert_eq!(blobs.len(), 3);

    // The two files the previews were wrongly wired to until 2026-09-10 do
    // exist - that is why the mistake was plausible - but they are the
    // in-race hull and the full racing circuit, neither of which either
    // screen draws, and neither is what the `screen.xml` chains name.
    assert!(
        archives
            .read_name(r"Data\Environments\01_Vineta_K\track.vex")
            .is_ok(),
        "the racing circuit is on disc, it is simply not the picker's preview"
    );
    assert!(
        archives.read_name(r"Data\Ships\Feisar\Ship.vex").is_ok(),
        "the in-race hull is on disc, it is simply not the picker's preview"
    );
    // And Pulse's own two names are on neither of Pure's entries, which is
    // why a fallthrough was the wrong shape rather than a harmless one.
    assert!(
        archives
            .read_name(r"Data\Ships\Feisar\ship_FE.vex")
            .is_err()
    );
    assert!(
        archives
            .read_name(r"Data\Environments\01_Vineta_K\FE\forward.vex")
            .is_err()
    );
}

/// Wipeout HD/Fury: `Team Selection` reads off `DATA06`'s own
/// `Team_Selection_Definition.xml` (`oag_ui_screens::picker::hd`), with the parent
/// `Team Selection Top Level`'s widgets under the child's name, every
/// heading resolved - `RC_NAV_TEAM` only through `DATA06`'s own
/// `entries.xml` - and each team's per-model ratings in tenths. HD's track
/// screen is read too, see the next test. See `docs/ui/campaign-screens.md`'s
/// "Wipeout HD/Fury: `Team Selection`" section.
/// HD's Ship Select prints the highlighted team's banked loyalty total and sets the bar by
/// `total / 100000` (`docs/ghidra/functions/ps3-hdfury-eu/team-selection-loyalty.md`).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_ship_select_shows_the_highlighted_teams_loyalty_total() {
    let Some(path) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let shell = shell(&path);
    let layout = shell.ship_select.as_ref().expect("Team Selection reads");
    let block = layout
        .screen
        .blocks
        .iter()
        .find(|block| block.name.as_deref() == Some("Slide_4"))
        .expect("the loyalty block");
    let nobble = layout
        .screen
        .images
        .iter()
        .find(|image| image.name.as_deref() == Some("Nobble_4"))
        .expect("the loyalty nobble");
    let teams: Vec<(String, String)> = shell
        .teams
        .iter()
        .take(2)
        .map(|team| (team.id.clone(), team.label(&shell.strings).to_string()))
        .collect();
    assert_eq!(teams.len(), 2);
    let totals = [7u32, 50_000];
    let entries: Vec<Entry> = teams
        .iter()
        .zip(totals)
        .map(|((id, label), total)| Entry {
            id: id.clone(),
            label: label.clone(),
            details: Details::Ship {
                rating: None,
                variants: Vec::new(),
                stats: Vec::new(),
                models: Vec::new(),
                logo: None,
                loyalty: Some(total),
            },
        })
        .collect();
    let face = shell.menu_font.as_ref().unwrap_or(&shell.font);
    let skin = oag_ui::menu::Skin::new(shell.menu_skin, shell.space, face.line_height);
    let read = |selected: &str| -> (Vec<String>, Option<f32>) {
        let picker = Picker::new(Kind::Ship, entries.clone(), Some(selected), None);
        let layers = oag_ui_screens::picker::draw_list(
            &picker,
            layout,
            &skin,
            &shell.frame,
            None,
            false,
            &|src| shell.sprites.get(src),
            &|text| oag_ui::font::measure(face, text),
        );
        let texts = layers
            .body
            .iter()
            .filter_map(|draw| match draw {
                oag_ui::frontend::Draw::Text { text, .. }
                | oag_ui::frontend::Draw::FacedText { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        let nobble_x = layers.body.iter().find_map(|draw| match draw {
            oag_ui::frontend::Draw::Sprite { rect, .. } if rect[1] == nobble.y => Some(rect[0]),
            _ => None,
        });
        (texts, nobble_x)
    };
    let (first_texts, first_x) = read(&teams[0].0);
    let (second_texts, second_x) = read(&teams[1].0);
    assert!(first_texts.contains(&"007".to_string()), "{first_texts:?}");
    assert!(!first_texts.contains(&"50000".to_string()));
    assert!(
        second_texts.contains(&"50000".to_string()),
        "{second_texts:?}"
    );
    let (first_x, second_x) = (first_x.expect("nobble"), second_x.expect("nobble"));
    let moved = second_x - first_x;
    let expected = block.width * (0.5 - 7.0 / 100_000.0);
    assert!(
        (moved - expected).abs() < 0.01,
        "{moved} against {expected}"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_reads_its_own_team_selection() {
    let Some(path) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let shell = shell(&path);
    let ship = shell.ship_select.as_ref().expect("Team Selection reads");
    assert_eq!(ship.title, "SHIP SELECT");
    let extra = ship.hd.as_deref().expect("HD's own layout");
    let labels: Vec<(&str, f32, f32)> = extra
        .labels
        .iter()
        .map(|label| (label.text.as_str(), label.x, label.y))
        .collect();
    assert_eq!(
        labels,
        vec![
            ("CHOOSE TEAM", 160.0, 140.0),
            ("NAVIGATE TEAM", 160.0, 336.0),
            ("SHIP MODEL", 705.0, 140.0),
            ("STATISTICS", 705.0, 833.0),
        ]
    );
    assert_eq!(ship.panel, [160.0, 170.0, 506.0, 156.0]);
    assert_eq!(ship.preview, [705.0, 170.0, 1052.0, 650.0]);
    assert_eq!(extra.logo, Some([160.0, 185.0, 512.0, 128.0]));
    // The disc's `Logo` authors `transitiontype="vwipe"` with `delay="0.5"` and
    // `enebletransition="0.5"`, a key the executable does not know: the 0.7 s class default
    // stands (`docs/ghidra/functions/ps3-hdfury-eu/image-widget.md`).
    assert_eq!(
        extra.logo_wipe,
        Some(oag_ui::screen::Vwipe {
            seconds: 0.7,
            delay: 0.5
        })
    );
    let model = extra.ship_model.expect("ShipModel");
    assert_eq!(model.origin, [1220.0, 412.0]);
    for name in ["Slide_0", "Slide_1", "Slide_2", "Slide_3", "Slide_4"] {
        assert!(
            ship.screen
                .blocks
                .iter()
                .any(|block| block.name.as_deref() == Some(name)),
            "{name}"
        );
    }

    // Feisar's own `<FE>`s: `normal` for the classic hull, `concept1` for
    // `_c1` - the two numbers two RPCS3 frames of this screen print.
    let feisar = shell
        .teams
        .iter()
        .find(|team| team.id == "Feisar")
        .expect("Feisar");
    let stats = feisar.variant_stats(oag_title::VariantJoin::Suffix, ["", "_c1", "_n1"]);
    let values: Vec<Option<[u8; 4]>> = stats.iter().map(|s| s.map(|s| s.values())).collect();
    assert_eq!(
        values,
        vec![
            Some([70, 80, 100, 80]),
            Some([80, 85, 100, 80]),
            Some([80, 85, 100, 80]),
        ]
    );
    // And every team's logo is on the sheet.
    for team in &shell.teams {
        let src = oag_ui_screens::picker::hd::logo_src(&team.location);
        assert!(shell.sprites.get(&src).is_some(), "{src}");
    }

    // The `NAVIGATE TEAM` honeycomb: five team columns of seven models.
    let grid = extra.hex.expect("HexSelection reads");
    assert_eq!((grid.columns, grid.rows), (5, 7));
    assert_eq!(grid.origin, [272.0, 395.0]);
    assert_eq!(
        (
            grid.hex,
            grid.hex_fade,
            grid.selected_column,
            grid.selected_lock,
            grid.selected_lock_fade
        ),
        (
            0x6480_8080,
            0x3280_8080,
            // `HD_Blue` of the Fury style: `SelectedColumnCol` is not a key the widget reads.
            0xffac_0717,
            0xff80_8080,
            0xff24_2424
        )
    );
    // Feisar's seven rows: the fresh profile opens `concept1` and `normal`;
    // this build also opens `nitro`, which its `_n1` variant races.
    let cells = feisar.hex_cells(oag_title::VariantJoin::Suffix, ["", "_c1", "_n1"]);
    let open: Vec<(usize, Option<usize>)> = cells
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.open)
        .map(|(row, cell)| (row, cell.variant))
        .collect();
    assert_eq!(cells.len(), 7);
    assert_eq!(open, vec![(1, Some(2)), (2, Some(1)), (3, Some(0))]);
    assert_eq!(
        cells[2].thumb.as_deref(),
        Some(r"Data\Ships\Feisar_c1\FE\thumb4.gtf")
    );
    // Every model's thumbnail, the cursor ring, the cell and the padlock
    // are on the sheet; the classic hulls' thumbnails are `DATA06`'s
    // 126x64 copy, not `DATA02`'s 256x64 top-down plan.
    for team in &shell.teams {
        for cell in team.hex_cells(oag_title::VariantJoin::Suffix, ["", "_c1", "_n1"]) {
            let thumb = cell.thumb.expect("every model has a thumbnail");
            assert!(shell.sprites.get(&thumb).is_some(), "{thumb}");
        }
    }
    use oag_ui_screens::picker::hd::hex::{HEX_SRC, LOCK_SRC, THICK_OUT_SRC};
    for src in [HEX_SRC, LOCK_SRC, THICK_OUT_SRC] {
        assert!(shell.sprites.get(src).is_some(), "{src}");
    }
    // The cell art is the faded hexagon, alpha 221 inside: the original's selected column reads
    // `HD_Blue` times that (149 of 172 on red), which the opaque `Hexagon_HD.gtf` does not.
    let art = shell.sprites.get(HEX_SRC).expect("the cell art");
    let alpha = shell
        .sprites
        .alpha_at(art, 37.0 / 128.0, 0.5)
        .expect("inside the sheet");
    assert_eq!((alpha * 255.0).round(), 221.0);
    let classic = shell
        .sprites
        .get(r"Data\Ships\Feisar\FE\thumb0.gtf")
        .expect("Feisar thumb0");
    assert_eq!((classic.width, classic.height), (126, 64));
    check_the_padlocks_and_silhouettes(&shell, ship);

    // The authored chrome: the three `corner="true"` brackets draw their
    // marks, the five `ArrowColor` blocks their arrow, and both textures are
    // on the sheet (without them `cell_brackets::draws` returns nothing).
    assert_eq!(ship.screen.brackets.iter().filter(|b| b.corner).count(), 3);
    assert_eq!(
        ship.screen
            .blocks
            .iter()
            .filter(|block| block.arrow_color.is_some() && !block.selectable)
            .count(),
        5
    );
    for src in [
        oag_ui_screens::campaign::hd::cell_brackets::SRC,
        oag_ui_screens::picker::hd::BLOCK_ARROW_SRC,
    ] {
        assert!(shell.sprites.get(src).is_some(), "{src}");
    }
}

/// The `NAVIGATE TEAM` cells as the page draws them off the disc's own teams, art and colours on a
/// fresh profile (`ship-select-ring.md`, "The cells"): every locked cell is `hexlock_HD.gtf`'s own
/// 75x64 texel window on the 92x80 quad over the model's own picture, flat in `SelectedLockCol` on
/// Feisar's column and run out to `SelectedLockColFade` at the grid's outer edges; the pictures are
/// black at 100/255 under Feisar's locked rows and run out to 18/255.
fn check_the_padlocks_and_silhouettes(
    shell: &boot::Shell,
    layout: &oag_ui_screens::picker::Layout,
) {
    use oag_ui::frontend::Draw;
    use oag_ui_screens::picker::hd::hex::LOCK_SRC;
    assert_eq!(LOCK_SRC, r"Data\FE\Images\hexlock_HD.gtf");
    let lock = shell.sprites.get(LOCK_SRC).expect("the widget's padlock");
    assert_eq!((lock.width, lock.height), (128, 64));
    let alpha = |u: f32, v: f32| {
        shell
            .sprites
            .alpha_at(lock, u / 128.0, v / 64.0)
            .expect("inside the sheet")
    };
    // The padlock's body is opaque and centred in the window; its margin is clear.
    assert_eq!((alpha(37.5, 31.5), alpha(10.0, 31.5)), (1.0, 0.0));

    let entries: Vec<Entry> = shell
        .teams
        .iter()
        .map(|team| Entry {
            id: team.id.clone(),
            label: team.id.clone(),
            details: Details::Ship {
                rating: None,
                variants: Vec::new(),
                stats: Vec::new(),
                models: team.hex_cells(oag_title::VariantJoin::Suffix, ["", "_c1", "_n1"]),
                logo: None,
                loyalty: None,
            },
        })
        .collect();
    let picker = Picker::new(Kind::Ship, entries, Some("Feisar"), None).with_entries_across();
    let face = shell.menu_font.as_ref().unwrap_or(&shell.font);
    let skin = oag_ui::menu::Skin::new(shell.menu_skin, shell.space, face.line_height);
    let draws = oag_ui_screens::picker::draw_list(
        &picker,
        layout,
        &skin,
        &shell.frame,
        None,
        false,
        &|src| shell.sprites.get(src),
        &|text| oag_ui::font::measure(face, text),
    )
    .body;
    // Every draw over `uv`, as (rect, left colour, right colour), left column first.
    let over = |uv: [f32; 4]| {
        let mut found: Vec<([f32; 4], [f32; 4], [f32; 4])> = draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Sprite {
                    rect,
                    uv: at,
                    color,
                } if *at == uv => Some((*rect, *color, *color)),
                Draw::GradientSprite {
                    rect,
                    uv: at,
                    left,
                    right,
                } if *at == uv => Some((*rect, *left, *right)),
                _ => None,
            })
            .collect();
        found.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        found
    };
    let byte = |c: [f32; 4]| c.map(|v| (v * 255.0).round() as u32);

    let locks = over(lock.sheet_rect([0.0, 0.0, 75.0, 64.0]));
    assert!(locks.iter().all(|(rect, ..)| rect[2..] == [92.0, 80.0]));
    let leftmost = locks.first().expect("padlocks");
    let rightmost = locks.last().expect("padlocks");
    assert_eq!(byte(leftmost.1), [36, 36, 36, 255], "SelectedLockColFade");
    assert_eq!(byte(rightmost.2), [36, 36, 36, 255]);
    // Feisar's four locked rows, the selected column's, in `SelectedLockCol` flat.
    let flat = locks
        .iter()
        .filter(|(_, l, r)| l == r && byte(*l) == [128, 128, 128, 255])
        .count();
    assert_eq!(flat, 4);

    // Feisar's own seven pictures: open rows white, locked rows black at 100/255.
    let feisar = shell
        .teams
        .iter()
        .find(|team| team.id == "Feisar")
        .expect("Feisar");
    let mut lit = Vec::new();
    for cell in feisar.hex_cells(oag_title::VariantJoin::Suffix, ["", "_c1", "_n1"]) {
        let src = cell.thumb.expect("every model has a thumbnail");
        let thumb = shell.sprites.get(&src).expect("on the sheet");
        let drawn = over(thumb.sheet_rect([0.0, 0.0, thumb.width as f32, thumb.height as f32]));
        let [(_, left, right)] = drawn[..] else {
            panic!("{src}: drawn {} times", drawn.len());
        };
        assert_eq!(left, right, "{src}: flat on the selected column");
        lit.push((cell.open, byte(left)));
    }
    for (open, colour) in lit {
        let want = if open {
            [255, 255, 255, 255]
        } else {
            [0, 0, 0, 100]
        };
        assert_eq!(colour, want, "open {open}");
    }
    // The outer columns' pictures end at 18/255: every shaded black image bar the padlocks.
    let faintest = draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::GradientSprite { left, right, .. } if left[..3] == [0.0; 3] => {
                Some(left[3].min(right[3]) * 255.0)
            }
            _ => None,
        })
        .fold(f32::INFINITY, f32::min);
    assert_eq!(faintest.round(), 18.0);
}

/// Wipeout HD/Fury: `Track Creation` reads off `DATA06`'s own
/// `Track_Selection_Definition.xml` (`oag_ui_screens::picker::hd::track`), merged
/// under the child's name with none of `Tournament C`'s widgets, every
/// heading and the RECORDS row labels resolved, and every circuit's own
/// `TrackSelectEmblem_Fury.gtf` on the sheet. See `docs/ui/campaign-screens.md`'s
/// "Wipeout HD/Fury: `Track Creation`" section.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_reads_its_own_track_creation() {
    let Some(path) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let shell = shell(&path);
    let track = shell.track_select.as_ref().expect("Track Creation reads");
    assert_eq!(track.title, "TRACK SELECT");
    assert!(track.hd.is_none() && track.is_hd());
    let extra = track.hd_track.as_deref().expect("HD's own track layout");
    let labels: Vec<(&str, f32, f32)> = extra
        .common
        .labels
        .iter()
        .map(|label| (label.text.as_str(), label.x, label.y))
        .collect();
    assert_eq!(
        labels,
        vec![
            ("CHOOSE CIRCUIT", 160.0, 140.0),
            ("CIRCUIT MODEL", 857.0, 140.0),
            ("CIRCUIT DIRECTION", 160.0, 422.0),
            ("RACE INFORMATION", 160.0, 690.0),
        ]
    );
    assert_eq!(track.panel, [160.0, 170.0, 680.0, 242.0]);
    assert_eq!(track.preview, [856.0, 170.0, 900.0, 565.0]);
    assert_eq!(extra.emblem, Some([270.0, 178.0, 192.0, 192.0]));
    assert_eq!(extra.model.map(|model| model.origin), Some([1308.0, 440.0]));
    let grid = extra.hex_grid.expect("TrackHexSelection");
    assert_eq!((grid.columns, grid.rows), (9, 2));
    assert!(
        grid.phase_by_entry,
        "the grid's half rows follow the circuit's index, as RAM's +0xb4 does"
    );
    assert_eq!(extra.row_labels, ["PERSONAL", "FRIENDS", "GLOBAL"]);
    assert!(
        track.screen.texts.iter().all(|text| !text
            .name
            .as_deref()
            .is_some_and(|n| n.starts_with("TrackNumber"))),
        "Tournament C's widgets are not merged in"
    );
    // The screen's own path is live: `racebox_definition.xml` only names it.
    assert!(shell.tracks.iter().all(|track| {
        let src = oag_ui_screens::picker::hd::track::emblem_src(&track.location);
        shell.sprites.get(&src).is_some()
    }));
    // The grid names no art: the hexagon, the ring and every circuit's white
    // icon must be on the sheet, or the live screen draws an empty grid while
    // a stubbed unit test passes.
    // The Fury front end takes the first four frames of the direction glyph's strip.
    assert!(extra.fury_style);
    for src in [
        oag_ui_screens::picker::hd::track::DIRECTION_SRC,
        oag_ui_screens::picker::hd::hex::HEX_SRC,
        oag_ui_screens::picker::hd::hex::THICK_OUT_SRC,
        oag_ui_screens::campaign::hd::cell_brackets::SRC,
        oag_ui_screens::picker::hd::BLOCK_ARROW_SRC,
    ] {
        assert!(shell.sprites.get(src).is_some(), "{src} is on the sheet");
    }
    assert_eq!(track.screen.brackets.iter().filter(|b| b.corner).count(), 3);
    assert!(!shell.tracks.is_empty());
    for track in &shell.tracks {
        let src = oag_ui_screens::picker::hd::track::grid_icon_src(&track.location);
        assert!(shell.sprites.get(&src).is_some(), "{src} is on the sheet");
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_kills_row_offers_the_discs_own_eliminations_list() {
    let Some(path) = image() else {
        return;
    };
    // `RaceBox_Definition.xml`'s `Eliminations` list, in authored order.
    assert_eq!(
        shell(&path).race_setup.kill_targets,
        ["5", "10", "15", "20", "25"]
    );
}

/// HD's `Eliminations` is a `Slider` (`minSlide` 200, `maxSlide` 600, `incSlide` 20), and the
/// TARGET row offers its steps. Fails if the file is not read or the steps are a const here.
#[test]
#[ignore = "needs an HD disc image in data/images/"]
fn the_target_row_offers_the_steps_of_hds_eliminations_slider() {
    let Some(path) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let setup = shell(&path).race_setup;
    let want: Vec<String> = (200..=600).step_by(20).map(|n| n.to_string()).collect();
    assert_eq!(setup.score_targets, want);
    // Pulse's FURY rule set offers these same steps (`ScoreTarget::Range`), copied from here.
    let pulse: Vec<String> = oag_pulse::TITLE
        .eliminator_fury
        .expect("Pulse plays FURY")
        .value
        .score_target_steps()
        .iter()
        .map(u32::to_string)
        .collect();
    assert_eq!(pulse, want, "Pulse's FURY TARGET steps are HD's slider");
    assert!(
        setup.kill_targets.is_empty(),
        "a slider is not the KILLS list: {:?}",
        setup.kill_targets
    );
}

/// Omega's `racebox_definition.xml` authors an `Eliminations` slider of its own (50 to 600 by 25,
/// HD's is 200 to 600 by 20) and Omega races an Eliminator on a score, so the TARGET row offers
/// those steps.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_target_row_offers_the_steps_of_omegas_own_eliminations_slider() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let setup = shell(&path).race_setup;
    let want: Vec<String> = (50..=600).step_by(25).map(|n| n.to_string()).collect();
    assert_eq!(setup.score_targets, want);
    assert_eq!(setup.score_target_default.as_deref(), Some("200"));
    assert!(
        setup.kill_targets.is_empty(),
        "a slider is not the KILLS list: {:?}",
        setup.kill_targets
    );
}

/// HD and Omega author the line that asks the second person to join (`FE_GUEST_JOIN`), and the
/// join screen says it for seat 2 in the title's own words: "PLAYER 2 PRESS START TO JOIN" on HD,
/// "... PRESS OPTIONS TO JOIN" on Omega. Dropping the `guest` label fails both.
#[test]
#[ignore = "needs an HD disc and the decrypted PS4 package pair"]
fn hd_and_omega_say_their_own_join_line_for_the_second_seat() {
    for (path, want) in [
        (
            oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
            "PLAYER 2 PRESS START TO JOIN",
        ),
        (
            oag_testdata::exact("data/extracted/ps4"),
            "PLAYER 2 PRESS OPTIONS TO JOIN",
        ),
    ] {
        let Some(path) = path else {
            continue;
        };
        let shell = shell(&path);
        let labels = oag_ui_screens::join::Labels::read(&shell.strings);
        assert_eq!(labels.guest.as_deref(), Some(want));
    }
}

/// Omega authors HD's `Team Selection` in HD's dialect with its own numbers, and the front end
/// reads it as the ship screen: the same title, Omega's own `ShipModel` origin and honeycomb
/// (nine rows at `Scale="0.8"` where HD's is seven at full size), and every team's logo found under
/// Omega's own ship directory (`hdships`, not HD's `Data\Ships`). Dropping `team_select` from
/// `oag_omega` fails the first line.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omega_reads_its_own_team_selection() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let shell = shell(&path);
    let ship = shell.ship_select.as_ref().expect("Team Selection reads");
    assert_eq!(ship.title, "SHIP SELECT");
    let extra = ship.hd.as_deref().expect("HD's dialect");
    let model = extra.ship_model.expect("ShipModel");
    // Omega authors origin [960, 540] and keeps it; the screen's update writes the rest pose
    // over the rest (`FrontEnd::ship_preview_pose`).
    let pose = oag_omega::TITLE
        .front_end
        .and_then(|front_end| front_end.ship_preview_pose)
        .expect("the update's rest pose");
    assert_eq!(model.origin, [960.0, 540.0]);
    assert_eq!([model.rot_x, model.rot_y], pose.rotation);
    let grid = extra.hex.expect("the honeycomb");
    assert_eq!((grid.columns, grid.rows, grid.scale), (5, 9, 0.8));
    // Its cursor ring pulses through the red its update computes inline, and its `_SetCell` writes
    // `0xff808080` over the selected column of both grids where HD's looks up `HD_Blue`
    // (`ship-select-ring.md`, "Omega").
    assert_eq!(grid.ring_peak, Some(0xffee_0707));
    assert_eq!(grid.selected_column, 0xff80_8080);
    let creation = shell
        .track_select
        .as_ref()
        .and_then(|layout| layout.hd_track.as_deref())
        .expect("Track Creation");
    let circuits = creation.hex_grid.expect("Track Creation's grid");
    assert_eq!(circuits.selected_column, 0xff80_8080);
    // Omega's white front end takes the last four frames of the direction glyph's strip.
    assert!(!creation.fury_style);
    let glyph = oag_ui_screens::picker::hd::track::DIRECTION_SRC;
    assert!(shell.sprites.get(glyph).is_some(), "{glyph}");
    // The cell art is the faded hexagon, as the 1x file this build loads has it.
    let art = shell
        .sprites
        .get(oag_ui_screens::picker::hd::hex::HEX_SRC)
        .expect("the cell art");
    let alpha = shell
        .sprites
        .alpha_at(art, 37.0 / 128.0, 0.5)
        .expect("inside the sheet");
    assert_eq!((alpha * 255.0).round(), 215.0);
    // The padlock the shared grid draws is on this sheet too, at the size its 75x64 window needs.
    let lock = shell
        .sprites
        .get(oag_ui_screens::picker::hd::hex::LOCK_SRC)
        .expect("the widget's padlock");
    assert_eq!((lock.width, lock.height), (128, 64));
    // The nineteen declared teams are all offered: the twelve HD-era, the two Tigrons and
    // the five 2048-era, whose `Logo.gtf` sits under their own `Ships\<Team>` directory.
    assert_eq!(shell.teams.len(), 19);
    for team in &shell.teams {
        let src = oag_ui_screens::picker::hd::logo_src(&team.location);
        assert!(shell.sprites.get(&src).is_some(), "{src}");
    }
    let mut era: Vec<&str> = oag_omega::race::ERA_2048_VARIANTS.teams.to_vec();
    era.sort_unstable();
    for id in &era {
        assert!(shell.teams.iter().any(|team| team.id == *id), "{id}");
    }
    // Only those five name no craft under their bare id, so only they leave the opponent pool.
    let mut craftless: Vec<&str> = shell
        .teams
        .iter()
        .map(|team| team.id.as_str())
        .filter(|id| oag_omega::TITLE.race.names_no_craft(id))
        .collect();
    craftless.sort_unstable();
    assert_eq!(craftless, era);
    assert!(
        shell.ship_select_split.is_none(),
        "Omega authors per-player screens as a sequence, not one shared page"
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_weapons_row_offers_the_discs_own_two_states() {
    let Some(path) = image() else {
        return;
    };
    // `RaceBox_Definition.xml`'s `Weapons` list: the string id and the `value`
    // `Race_ReadSetupOptions` compares against `"On"`.
    assert_eq!(
        shell(&path).race_setup.weapons,
        [
            ("FE_ON".to_string(), "On".to_string()),
            ("FE_OFF".to_string(), "Off".to_string())
        ]
    );
}

/// The shared two-person ship page: authored on Pulse's PS2 pressing, **borrowed** by its PSP
/// pressings (the maintainer's rule that anything for Pulse is the same on both), and not
/// built for a title that does not borrow (Pure's PSP). Dropping the title's flag, or the
/// loader's fallback, fails the PSP half.
#[test]
#[ignore = "needs disc images in data/images/"]
fn pulses_psp_pressings_borrow_the_split_ship_page_and_pure_does_not() {
    for (name, expected) in [
        ("pulse-ps2-eu.chd", true),
        ("pulse-psp-usa.chd", true),
        ("pulse-psp-eu.chd", true),
        ("pure-psp-usa.chd", false),
    ] {
        let Some(path) = oag_testdata::image(&format!("data/images/{name}")) else {
            continue;
        };
        let shell = shell(&path);
        lists::check_only_pure_lists(name, &shell);
        match (&shell.ship_select_split, expected) {
            (Some([first, second]), true) => {
                assert!(first.panel[1] < second.panel[1], "{name}: the halves stack");
                assert!(
                    shell.report.iter().any(|line| line.contains("split ship")),
                    "{name}: the loader reports what it did"
                );
                one_livery_arrows_are_dimmed_under_the_strip(name, &shell, [first, second]);
            }
            (None, false) => {}
            (split, _) => panic!(
                "{name}: expected a page {expected}, got {}",
                split.is_some()
            ),
        }
    }
}

/// Each half of the shared page: `Back` alone by its `NavigationButtons`, and with one livery the
/// two `skin` arrows at the original's alpha (`0x1f` of 255) under the strip the page authors
/// after them (`docs/ui/selection-screens.md`, "The original on two pads").
fn one_livery_arrows_are_dimmed_under_the_strip(
    name: &str,
    shell: &boot::Shell,
    halves: [&oag_ui_screens::picker::Layout; 2],
) {
    let face = shell.menu_font.as_ref().unwrap_or(&shell.font);
    let skin = oag_ui::menu::Skin::new(shell.menu_skin, shell.space, face.line_height);
    for layout in halves {
        assert_eq!(layout.screen.navigation_buttons, Some(2), "{name}");
        let entry = Entry {
            id: "Assegai".to_string(),
            label: "ASSEGAI".to_string(),
            details: Details::Ship {
                rating: None,
                variants: vec![(String::new(), "Classic".to_string())],
                stats: Vec::new(),
                models: Vec::new(),
                logo: None,
                loyalty: None,
            },
        };
        let mut picker = Picker::new(Kind::Ship, vec![entry], None, None);
        picker.tick(1.0);
        let body = oag_ui_screens::picker::draw_list(
            &picker,
            layout,
            &skin,
            &shell.frame,
            None,
            false,
            &|src| shell.sprites.get(src),
            &|text| oag_ui::font::measure(face, text),
        )
        .body;
        let dim = f32::from(0x1f_u8) / 255.0;
        let arrows: Vec<usize> = (0..body.len())
            .filter(|&at| {
                matches!(&body[at], oag_ui::frontend::Draw::Sprite { color, .. }
                    if (color[3] - dim).abs() < 1e-4)
            })
            .collect();
        assert_eq!(arrows.len(), 2, "{name}: two dim arrows");
        let strip = layout
            .screen
            .fills
            .iter()
            .find(|fill| fill.name.as_deref() == Some("Infogradient"))
            .expect("the half's strip")
            .draw();
        let strip = body.iter().position(|draw| *draw == strip).expect("drawn");
        assert!(
            arrows.iter().all(|&at| at < strip),
            "{name}: the strip at {strip} shades the arrows at {arrows:?}"
        );
    }
}

/// The Zone relabelling resolves: every id Pulse's `track_zone_labels` names is in the disc's
/// table, and lands on a stat-row title widget of `Track Creation`.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_track_pickers_zone_rows_are_named_off_the_discs_table() {
    let Some(path) = image() else {
        return;
    };
    let shell = shell(&path);
    let labels = oag_pulse::FRONT_END.track_zone_labels;
    assert_eq!(labels.len(), 2);
    let mut layout = shell.track_select.clone().expect("Track Creation reads");
    layout.override_labels(labels, &shell.strings);
    let picker = Picker::new(
        Kind::Track,
        vec![Entry {
            id: "16_Track".into(),
            label: "a".into(),
            details: Details::Track {
                info: ["-".into(), "--".into(), "--".into()],
                emblem: None,
                icon: None,
                reversed: false,
                model_pose: None,
            },
        }],
        None,
        None,
    );
    let face = shell.menu_font.as_ref().unwrap_or(&shell.font);
    let skin = oag_ui::menu::Skin::new(shell.menu_skin, shell.space, face.line_height);
    let layers = oag_ui_screens::picker::draw_list(
        &picker,
        &layout,
        &skin,
        &shell.frame,
        None,
        false,
        &|src| shell.sprites.get(src),
        &|text| oag_ui::font::measure(face, text),
    );
    let texts: Vec<&str> = layers
        .body
        .iter()
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::Text { text, .. }
            | oag_ui::frontend::Draw::FacedText { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for (widget, id) in labels {
        let word = shell.strings.get(id).expect(id);
        assert!(texts.contains(&word), "{widget}: {word:?} in {texts:?}");
    }
    let lap = shell.strings.get("IG_HUD_LAP_REC").expect("the lap label");
    assert!(!texts.contains(&lap), "{texts:?}");
}
