//! A made-up track with water, a big screen, a start board, trackside cameras, sparks in bursts and a visibility
//! table, raced on a disc: each reaches the race, the report names what is drawn, and the
//! simulation is the bare track's.
//!
//! **`#[ignore]`d and never run in CI.** It needs `data/images/pulse-psp-eu.chd`.
//!
//! `docs/formats/track-file.md`, "Trackside cameras and a screen" and the sections after it.

use oag_gameplay::PlayerInputs;
use oag_trackfile::art::broadcast::{Camera, Screen, StartBoard};
use oag_trackfile::art::effect::{Bursts, Effect, Glow};
use oag_trackfile::art::visibility::Section;
use oag_trackfile::art::{Art, ArtMaterial, ArtMesh, Blend, ShadowRole, TextureSource};
use oag_trackfile::fixture::oval;

const PULSE: &str = "data/images/pulse-psp-eu.chd";
/// A particle effect a Pulse circuit places itself.
const SPARKS: &str = "WO_BLUE_WELDER";

/// A rectangle `across` by `up` about `at`, with the first texture.
fn sheet(name: &str, at: [f32; 3], across: [f32; 3], up: [f32; 3]) -> ArtMesh {
    let corner =
        |u: f32, v: f32| std::array::from_fn(|i| at[i] + across[i] * (u - 0.5) + up[i] * (0.5 - v));
    ArtMesh {
        name: name.into(),
        positions: vec![
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(1.0, 1.0),
            corner(0.0, 1.0),
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        texcoords: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        colours: vec![[1.0; 4]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        material: ArtMaterial {
            texture: Some(0),
            blend: Blend::Opaque,
            culled: false,
            lit: false,
            alpha_ref: None,
            glow: None,
            shine: None,
            water: None,
        },
        shadow: ShadowRole::Both,
        layer: 0,
        scroll: None,
        transform: None,
        pad: None,
        pad_index: None,
        section: None,
        shader: None,
    }
}

fn scenery(start: [f32; 3]) -> Art {
    let by = |x: f32, y: f32, z: f32| [start[0] + x, start[1] + y, start[2] + z];
    let mut pool = sheet(
        "pool",
        by(0.0, -8.0, 0.0),
        [400.0, 0.0, 0.0],
        [0.0, 0.0, 400.0],
    );
    pool.material.water = Some(60.0);
    pool.material.texture = Some(1);
    pool.section = Some(0);
    let screen = sheet(
        "screen",
        by(0.0, 60.0, 90.0),
        [64.0, 0.0, 0.0],
        [0.0, 36.0, 0.0],
    );
    let board = sheet(
        "board",
        by(0.0, 25.0, 60.0),
        [40.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
    );
    let mut wall = sheet(
        "wall",
        by(-60.0, 0.0, 0.0),
        [0.0, 0.0, 300.0],
        [0.0, 40.0, 0.0],
    );
    wall.section = Some(1);
    let picture = |name: &str| TextureSource::Image(name.into());
    let section = |id: u8, sees: &[u8]| Section {
        id,
        min: by(-500.0, -100.0, -500.0),
        max: by(500.0, 200.0, 500.0),
        sees: sees.to_vec(),
    };
    Art {
        meshes: vec![pool, screen, wall, board],
        textures: vec![picture("board.png"), picture("pool.png")],
        cameras: vec![
            Camera {
                eye: by(30.0, 20.0, 30.0),
                aim: start,
            },
            Camera {
                eye: by(-30.0, 20.0, -30.0),
                aim: by(0.0, 0.0, 40.0),
            },
        ],
        screen: Some(Screen {
            mesh: "screen".into(),
        }),
        start_board: Some(StartBoard {
            mesh: "board".into(),
        }),
        effects: vec![Effect {
            name: SPARKS.into(),
            position: by(0.0, 30.0, 20.0),
            up: [0.0, -1.0, 0.0],
            bursts: Some(Bursts {
                every: 4.0,
                at: vec![[0.5, 0.3], [2.0, 0.4]],
            }),
            light: Some(Glow {
                colour: [0.5, 0.75, 1.0],
                inner: 10.0,
                outer: 80.0,
            }),
        }],
        sections: vec![section(0, &[1]), section(1, &[])],
        ..Art::default()
    }
}

fn load(source: &str, manifest: &std::path::Path) -> oag_raceplay::Loaded {
    oag_raceplay::load(&oag_raceplay::Options {
        source: source.to_string(),
        foreign_track: Some(manifest.to_path_buf()),
        class: "VENOM".to_string(),
        seed: Some(1),
        ..oag_raceplay::Options::default()
    })
    .expect("the oval loads")
}

/// The state hash after ten seconds, two whole rounds of the sparks among them.
fn raced(loaded: oag_raceplay::Loaded) -> u64 {
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let placed = !race.scenery_fx().bursts().is_empty();
    let mut lit = 0;
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
        lit += usize::from(race.scenery_fx().bursts().stage().playing_count() > 0);
    }
    assert_eq!(lit > 0, placed, "sparks fly where the track places them");
    assert!(lit < 600, "and between two bursts none do");
    race.core.sim.state_hash()
}

#[test]
#[ignore = "needs a Pulse disc image"]
fn a_tracks_water_screen_cameras_sparks_and_sections_reach_the_race_and_leave_it_alone() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    let source = image.display().to_string();
    let dir = oag_testdata::scratch::dir("track-scenery");
    let mut track = oval();
    let bare = dir.join("bare.track.toml");
    oag_trackfile::write(&track, &bare).expect("writable");
    track.art = Some(scenery(track.start.position));
    let dressed = dir.join("dressed.track.toml");
    oag_trackfile::write(&track, &dressed).expect("writable");
    for (name, colour) in [
        ("board.png", [200, 60, 20, 255]),
        ("pool.png", [10, 60, 70, 255]),
    ] {
        let png = oag_texture::png::encode_rgba(4, 4, &colour.repeat(16));
        std::fs::write(dir.join(name), png).expect("written");
    }

    let loaded = load(&source, &dressed);
    let report = loaded.report.join("\n");
    assert!(
        oag_mesh::mesh::vex_water::is_tagged(&loaded.track_model),
        "the pool is water: {report}"
    );
    assert_eq!(loaded.view.destroy_stations.len(), 2, "{report}");
    let scenery = &loaded.view.scenery_fx;
    assert!(scenery.big_screen.is_some(), "{report}");
    assert_eq!(scenery.bursts.effects.len(), 1);
    assert!(
        report.contains(&format!("art effect: {SPARKS}, played")),
        "{report}"
    );
    let slots: Vec<u32> = loaded
        .billboards
        .adverts
        .iter()
        .map(|card| card.slot)
        .collect();
    assert_eq!(slots, [8], "the counting card alone: {report}");
    let sections = loaded.view.track_sections.as_ref();
    assert!(sections.is_some(), "the table is the race's: {report}");

    let plain = load(&source, &bare);
    assert!(plain.view.destroy_stations.is_empty());
    assert!(plain.view.scenery_fx.big_screen.is_none());
    assert!(plain.view.track_sections.is_none());
    assert_eq!(raced(loaded), raced(plain), "none of it is the race's");
}

/// The slot 8 cards of a race on a track file that has a start board and nothing else, and the
/// loader's report. `None` without the image.
fn board_alone(source: Option<std::path::PathBuf>, label: &str) -> Option<(usize, String)> {
    let source = source?.display().to_string();
    let dir = oag_testdata::scratch::dir(label);
    let mut track = oval();
    let mut art = scenery(track.start.position);
    art.meshes.retain(|mesh| mesh.name == "board");
    track.art = Some(Art {
        meshes: art.meshes,
        textures: art.textures,
        start_board: art.start_board,
        ..Art::default()
    });
    let path = dir.join("board.track.toml");
    oag_trackfile::write(&track, &path).expect("writable");
    for name in ["board.png", "pool.png"] {
        let png = oag_texture::png::encode_rgba(4, 4, &[90, 90, 90, 255].repeat(16));
        std::fs::write(dir.join(name), png).expect("written");
    }
    let loaded = load(&source, &path);
    let cards = &loaded.billboards.adverts;
    assert!(cards.iter().all(|card| card.slot == 8), "no other slot");
    Some((cards.len(), loaded.report.join("\n")))
}

fn counts_down(source: Option<std::path::PathBuf>, label: &str) {
    if let Some((cards, report)) = board_alone(source, label) {
        assert_eq!(cards, 1, "{report}");
    }
}

#[test]
#[ignore = "needs a Pulse PS2 disc image"]
fn a_start_board_counts_down_on_pulse_ps2() {
    counts_down(
        oag_testdata::image("data/images/pulse-ps2-eu.chd"),
        "board-ps2",
    );
}

#[test]
#[ignore = "needs an HD/Fury disc image"]
fn a_start_board_counts_down_on_hd() {
    counts_down(
        oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso"),
        "board-hd",
    );
}

#[test]
#[ignore = "needs the 2048 packages"]
fn a_start_board_counts_down_on_2048() {
    counts_down(
        oag_testdata::exact("data/extracted/vita/PCSF00007"),
        "board-2048",
    );
}

#[test]
#[ignore = "needs the Omega packages"]
fn a_start_board_counts_down_on_omega() {
    counts_down(
        oag_testdata::image("data/images/omega-ps4-eu.pkg"),
        "board-omega",
    );
}

/// Pure's gantry is a model with a place of its own in the world, not a card.
#[test]
#[ignore = "needs a Pure disc image"]
fn a_start_board_draws_nothing_on_pure_and_the_report_says_so() {
    let image = oag_testdata::image("data/images/pure-psp-eu.chd");
    if let Some((cards, report)) = board_alone(image, "board-pure") {
        assert_eq!(cards, 0, "{report}");
        assert!(report.contains("counts down on no card"), "{report}");
    }
}
