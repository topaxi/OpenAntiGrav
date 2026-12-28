//! Which of a track file's pads a race arms, and what a simulation mod reads of them.
//!
//! **`#[ignore]`d and never run in CI.** It needs `data/images/pulse-psp-eu.chd`, the
//! extracted Vita package under `data/extracted/vita/` or the Omega one under
//! `data/extracted/ps4/`.
//!
//! `docs/formats/track-file.md`, "Pads per race mode".

use oag_race::Mode;
use oag_trackfile::art::{Art, ArtMaterial, ArtMesh, Blend, PadPlate, ShadowRole, TextureSource};
use oag_trackfile::fixture::oval;
use oag_trackfile::props::Props;
use oag_trackfile::{PadRule, PadRules};
use oag_vex::pads::{PadClass, PadSet, PadVolume};

const VITA: &str = "data/extracted/vita/PCSF00007";
const PULSE: &str = "data/images/pulse-psp-eu.chd";
const OMEGA: &str = "data/extracted/ps4";

/// One pad of each classed set, in this order.
const FOUR: [(PadClass, bool); 4] = [
    (PadClass::Offensive, false),
    (PadClass::Defensive, false),
    (PadClass::Offensive, true),
    (PadClass::Defensive, true),
];

fn set(class: PadClass, elimination: bool) -> PadSet {
    PadSet { class, elimination }
}

/// The oval with its one weapon pad repeated as `sets`, the pad at index `i` carrying the
/// property `id = i + 1`.
fn oval_with_pads(sets: &[PadSet]) -> oag_trackfile::Track {
    let mut track = oval();
    let template = track.weapon_pads[0];
    track.weapon_pads = sets
        .iter()
        .map(|&set| PadVolume { set, ..template })
        .collect();
    track.weapon_pad_props = (0..sets.len())
        .map(|i| Props::from([("id".to_string(), i as f32 + 1.0)]))
        .collect();
    track
}

fn written(track: &oag_trackfile::Track, label: &str) -> oag_testdata::scratch::TempDir {
    let dir = oag_testdata::scratch::dir(label);
    let manifest = dir.child("t.track.toml");
    oag_trackfile::write(track, &manifest).expect("writable");
    manifest
}

fn rule(mode: Mode, weapon_sets: Option<u8>, speed: Option<bool>) -> (String, PadRule) {
    (mode.name().to_string(), PadRule { weapon_sets, speed })
}

/// The oval with [`FOUR`] pads and `rules`.
fn track(rules: Vec<(String, PadRule)>) -> oag_trackfile::Track {
    let mut track = oval_with_pads(&FOUR.map(|(class, elimination)| set(class, elimination)));
    track.pads = PadRules(rules.into_iter().collect());
    track
}

/// What a race of `mode` on `manifest` arms: the armed pads' positions in [`FOUR`], and the
/// count of speed pads.
fn armed(source: &str, manifest: &std::path::Path, mode: Mode) -> (Vec<usize>, usize) {
    armed_as(oag_raceplay::Options {
        source: source.to_string(),
        foreign_track: Some(manifest.to_path_buf()),
        class: "VENOM".to_string(),
        mode,
        ..oag_raceplay::Options::default()
    })
}

fn armed_as(options: oag_raceplay::Options) -> (Vec<usize>, usize) {
    let sim = oag_raceplay::load_sim(&options).expect("loading the race");
    let pads = sim
        .setup
        .weapon_pads
        .iter()
        .map(|pad| {
            FOUR.iter()
                .position(|&(class, elimination)| pad.set == set(class, elimination))
                .expect("a pad of the fixture")
        })
        .collect();
    (pads, sim.setup.speedup_pads.len())
}

/// Pulse arms every pad of its own, so only the track's table switches one off.
#[test]
#[ignore = "needs a Pulse disc image"]
fn a_pulse_race_arms_what_the_track_says_of_its_mode() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    let source = image.display().to_string();
    let bare = written(&track(Vec::new()), "pads-pulse-bare");
    let ruled = written(
        &track(vec![rule(Mode::Eliminator, Some(12), Some(false))]),
        "pads-pulse-ruled",
    );
    for mode in [Mode::SingleRace, Mode::Eliminator] {
        assert_eq!(
            armed(&source, &bare, mode),
            (vec![0, 1, 2, 3], 1),
            "{mode:?}"
        );
    }
    assert_eq!(armed(&source, &ruled, Mode::Eliminator), (vec![2, 3], 0));
    assert_eq!(
        armed(&source, &ruled, Mode::SingleRace),
        (vec![0, 1, 2, 3], 1)
    );
    // A campaign event's own values win over the track's.
    let event = oag_raceplay::Options {
        source,
        foreign_track: Some(ruled.to_path_buf()),
        class: "VENOM".to_string(),
        mode: Mode::Eliminator,
        active_weapon_pads: Some(1),
        speed_pads: Some(true),
        ..oag_raceplay::Options::default()
    };
    assert_eq!(armed_as(event), (vec![0], 1));
}

/// 2048's own default masks, `3` for a race and `12` without speed pads for an Eliminator,
/// stand where the track says nothing of a mode; once it has a table, the elimination pad sets
/// no longer switch the speed pads off.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn a_2048_race_takes_the_tracks_table_over_the_title_defaults() {
    let Some(source) = oag_testdata::exact(VITA) else {
        return;
    };
    let source = source.display().to_string();
    let bare = written(&track(Vec::new()), "pads-2048-bare");
    assert_eq!(armed(&source, &bare, Mode::SingleRace), (vec![0, 1], 1));
    assert_eq!(armed(&source, &bare, Mode::Eliminator), (vec![2, 3], 0));
    let ruled = written(
        &track(vec![rule(Mode::SingleRace, Some(1), Some(false))]),
        "pads-2048-ruled",
    );
    assert_eq!(armed(&source, &ruled, Mode::SingleRace), (vec![0], 0));
    assert_eq!(armed(&source, &ruled, Mode::Eliminator), (vec![2, 3], 1));
}

/// A small textured quad standing for the plate of pad `index` of `pad`'s kind.
fn plate(pad: PadPlate, index: u32) -> ArtMesh {
    let at = index as f32 * 3.0;
    ArtMesh {
        name: format!("plate {index}"),
        positions: vec![
            [at, 0.0, 0.0],
            [at + 1.0, 0.0, 0.0],
            [at + 1.0, 0.0, 1.0],
            [at, 0.0, 1.0],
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
        pad: Some(pad),
        pad_index: Some(index),
        section: None,
        shader: None,
    }
}

/// The triangles a Pulse Single Race draws as (speed plates, weapon plates).
fn plates_drawn(source: &str, manifest: &std::path::Path) -> (usize, usize) {
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.to_string(),
        foreign_track: Some(manifest.to_path_buf()),
        class: "VENOM".to_string(),
        mode: Mode::SingleRace,
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    let triangles =
        |model: &Option<oag_mesh::mesh::Model>| model.as_ref().map_or(0, |m| m.indices.len() / 3);
    (
        triangles(&loaded.pad_model),
        triangles(&loaded.weapon_pad_model),
    )
}

/// The author's plates of a disarmed weapon pad and of switched-off speed pads are not drawn.
#[test]
#[ignore = "needs a Pulse disc image"]
fn an_authored_plate_is_drawn_only_where_its_pad_is_armed() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    let source = image.display().to_string();
    let with_plates = |rules| {
        let mut track = track(rules);
        track.host = Some("wipeout-pulse".to_string());
        let mut meshes: Vec<ArtMesh> = (0..4).map(|i| plate(PadPlate::Weapon, i)).collect();
        meshes.push(plate(PadPlate::Speedup, 0));
        track.art = Some(Art {
            meshes,
            textures: vec![TextureSource::Image("plate.png".into())],
            ..Art::default()
        });
        track
    };
    let written_with_picture = |track: &oag_trackfile::Track, label: &str| {
        let manifest = written(track, label);
        let png = oag_texture::png::encode_rgba(1, 1, &[255, 0, 0, 255]);
        std::fs::write(manifest.with_file_name("plate.png"), png).expect("writable");
        manifest
    };
    let bare = written_with_picture(&with_plates(Vec::new()), "plates-bare");
    assert_eq!(plates_drawn(&source, &bare), (2, 8));
    let ruled = written_with_picture(
        &with_plates(vec![rule(Mode::SingleRace, Some(1), Some(false))]),
        "plates-ruled",
    );
    assert_eq!(plates_drawn(&source, &ruled), (0, 2));
}

/// The host's own pad art goes on the armed volumes alone.
#[test]
#[ignore = "needs a Pulse disc image"]
fn host_placed_plates_follow_the_armed_pads() {
    let Some(image) = oag_testdata::image(PULSE) else {
        return;
    };
    let source = image.display().to_string();
    let bare = written(&track(Vec::new()), "host-plates-bare");
    let ruled = written(
        &track(vec![rule(Mode::SingleRace, Some(1), Some(false))]),
        "host-plates-ruled",
    );
    let (speed, weapon) = plates_drawn(&source, &bare);
    assert!(
        speed > 0 && weapon > 0,
        "the host's art is drawn: {speed} {weapon}"
    );
    // One offensive pad of the four classed ones, the same shape on each.
    assert_eq!(plates_drawn(&source, &ruled), (0, weapon / 4));
}

/// Omega's masks are 2048's, but its free Eliminator keeps the speed pads, so only a track's
/// `speed = false` takes them.
#[test]
#[ignore = "needs the Omega package extracted under data/extracted/ps4/"]
fn an_omega_eliminator_keeps_its_speed_pads_until_the_track_says_otherwise() {
    let Some(source) = oag_testdata::exact(OMEGA) else {
        return;
    };
    let source = source.display().to_string();
    let bare = written(&track(Vec::new()), "pads-omega-bare");
    assert_eq!(armed(&source, &bare, Mode::Eliminator), (vec![2, 3], 1));
    let ruled = written(
        &track(vec![rule(Mode::Eliminator, None, Some(false))]),
        "pads-omega-ruled",
    );
    assert_eq!(armed(&source, &ruled, Mode::Eliminator), (vec![2, 3], 0));
}

#[cfg(feature = "extensions")]
mod mods {
    use super::*;
    use oag_ext_abi::STATE_AT;
    use oag_ext_abi::track::{
        ENTITIES_AT, ENTITY_FIRST_PROP, ENTITY_LEN, ENTITY_PROP_COUNT, PROP_LEN, PROPS_AT,
    };
    use std::sync::Arc;

    const IO: usize = 1024;
    const TRACK: usize = 8192;

    /// Keeps the bits of entity `entity`'s first property in its state.
    fn reader(entity: usize) -> oag_raceplay::extensions::Source {
        let at = TRACK + ENTITIES_AT + entity * ENTITY_LEN;
        let wasm = wat::parse_str(format!(
            r#"(module
                (memory (export "memory") 1)
                (func (export "oag_abi") (result i32) i32.const {word})
                (func (export "oag_io") (result i32) i32.const {IO})
                (func (export "oag_track") (result i32) i32.const {TRACK})
                (func (export "tick") (result i32)
                  (if (i32.load16_u (i32.const {count}))
                    (then (i32.store (i32.const {state})
                      (i32.load (i32.add (i32.const {props_value})
                        (i32.mul (i32.load16_u (i32.const {first})) (i32.const {PROP_LEN})))))))
                  i32.const 0))"#,
            word = oag_ext_abi::ABI_WORD,
            count = at + ENTITY_PROP_COUNT,
            first = at + ENTITY_FIRST_PROP,
            props_value = TRACK + PROPS_AT + 4,
            state = IO + STATE_AT,
        ))
        .unwrap();
        oag_raceplay::extensions::Source {
            mod_id: "test.pad-reader".into(),
            version: "1.0.0".to_string(),
            module: "test.wasm".into(),
            titles: Vec::new(),
            api: oag_ext_abi::ABI,
            memory_pages: 1,
            state_bytes: 4,
            drives_ai_pickup: false,
            scope: oag_raceplay::extensions::Scope::Rules,
            read: Arc::new(move || Ok(wasm.clone())),
            strings: Arc::new(|_| Default::default()),
            icons: Vec::new(),
            effects: Vec::new(),
            shaders: Vec::new(),
            sounds: Vec::new(),
            files: Arc::new(|_| Err("no files".into())),
            pickup: None,
            pickup_titles: Vec::new(),
            pickup_odds: Vec::new(),
            options: Default::default(),
            channels: oag_raceplay::extensions::Declared::default(),
        }
    }

    /// A pad the race mask leaves out takes its properties with it: the mod reads the armed
    /// pad's own, not the dropped pad's.
    #[test]
    #[ignore = "needs the extracted package under data/extracted/vita/"]
    fn a_filtered_pad_list_keeps_each_pads_own_properties() {
        let Some(source) = oag_testdata::exact(VITA) else {
            return;
        };
        let track = oval_with_pads(&[
            set(PadClass::Offensive, true),
            set(PadClass::Offensive, false),
        ]);
        let manifest = written(&track, "pad-props");
        let loaded = oag_raceplay::load(&oag_raceplay::Options {
            source: source.display().to_string(),
            foreign_track: Some(manifest.to_path_buf()),
            class: "VENOM".to_string(),
            mode: oag_race::Mode::SingleRace,
            no_driver_for_class: true,
            no_effects: true,
            extensions: vec![reader(1 + track.speedup_pads.len())],
            ..oag_raceplay::Options::default()
        })
        .expect("loading the race");
        assert_eq!(
            loaded.setup.weapon_pads.len(),
            1,
            "the free race mask arms one"
        );
        let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
        race.tick(&oag_gameplay::PlayerInputs::none());
        let state = race.core.sim.extension_state(0).expect("the module ran");
        let id = f32::from_le_bytes(state[..4].try_into().unwrap());
        assert_eq!(id, 2.0, "the armed pad is the second one");
    }
}
