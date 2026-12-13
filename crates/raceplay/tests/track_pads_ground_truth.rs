//! Which of a track file's pads a race arms, and what a simulation mod reads of them.
//!
//! **`#[ignore]`d and never run in CI.** It needs `data/images/pulse-psp-eu.chd` or the
//! extracted Vita package under `data/extracted/vita/`.
//!
//! `docs/formats/track-file.md`, "Pads per race mode".

use std::path::PathBuf;

use oag_trackfile::fixture::oval;
use oag_trackfile::props::Props;
use oag_vex::pads::{PadClass, PadSet, PadVolume};

const VITA: &str = "data/extracted/vita/PCSF00007";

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
