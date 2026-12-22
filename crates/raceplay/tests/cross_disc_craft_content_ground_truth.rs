//! A cross-disc race reads the countdown's models, how its craft fly and the mod modules by the
//! craft's title, not the circuit's disc (ADR-0112, ADR-0113). Detonator's medal models follow the same way, but no Pulse or
//! Pure disc can race Detonator (Pulse's data is a mod's, Pure has none), so no test here
//! reaches them.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --features extensions \
//!     --run-ignored all -E 'test(/^cross_disc_craft_content_ground_truth::/)'
//! ```

use oag_raceplay::{Loaded, Options, load};

const PULSE: &str = "data/images/pulse-psp-eu.chd";
const PURE: &str = "data/images/pure-psp-eu.chd";
const HD: &str = "data/images/hdfury-ps3-eu-dec.iso";

fn race(source: &str, craft_source: Option<&str>) -> Loaded {
    load(&Options {
        source: source.to_string(),
        craft_source: craft_source.map(str::to_string),
        no_effects: true,
        ..Options::default()
    })
    .unwrap_or_else(|e| panic!("loading {source}: {e:#}"))
}

/// What a loaded race's start countdown is made of.
fn countdown_of(loaded: &Loaded) -> Vec<(&'static str, String)> {
    let start = &loaded.start_art;
    let shape = |model: &Option<(oag_mesh::mesh::Model, oag_hud::Model)>| {
        format!(
            "{:?}",
            model
                .as_ref()
                .map(|(model, _)| (model.indices.len(), model.radius))
        )
    };
    vec![
        ("countdown digits", shape(&start.digits)),
        ("countdown ring", shape(&start.ring)),
    ]
}

/// `circuit`'s race flown in `craft`'s craft draws `craft`'s countdown. `must_differ`
/// names the parts the two discs must disagree on for the check to prove anything.
fn the_split_race_draws_the_craft_discs_countdown(
    circuit: &str,
    craft: &str,
    must_differ: &[&str],
) {
    let (Some(circuit), Some(craft)) = (oag_testdata::image(circuit), oag_testdata::image(craft))
    else {
        return;
    };
    let (circuit, craft) = (circuit.display().to_string(), craft.display().to_string());
    let split = countdown_of(&race(&circuit, Some(&craft)));
    let own = countdown_of(&race(&craft, None));
    let other = countdown_of(&race(&circuit, None));
    let mut left_behind = Vec::new();
    for ((name, split), ((_, own), (_, other))) in split.into_iter().zip(own.into_iter().zip(other))
    {
        if must_differ.contains(&name) {
            assert_ne!(
                own, other,
                "{name}: the two discs agree, so this proves nothing"
            );
        }
        if split != own {
            left_behind.push(name);
        }
    }
    assert!(
        left_behind.is_empty(),
        "not the craft disc's: {left_behind:?}"
    );
}

#[test]
#[ignore = "needs disc images in data/images/"]
fn pulse_craft_on_a_pure_circuit_draws_pulses_countdown() {
    the_split_race_draws_the_craft_discs_countdown(PURE, PULSE, &["countdown digits"]);
}

#[test]
#[ignore = "needs disc images in data/images/"]
fn pure_craft_on_a_pulse_circuit_draws_pures_countdown() {
    the_split_race_draws_the_craft_discs_countdown(PULSE, PURE, &["countdown digits"]);
}

/// What the craft's title and disc decide about how a loaded race's craft fly (ADR-0113).
fn flight_of(loaded: &Loaded) -> Vec<(&'static str, String)> {
    let setup = &loaded.setup;
    vec![
        ("craft laws", format!("{:?}", setup.craft_laws)),
        ("launch hover", format!("{:?}", setup.launch_hover)),
        ("hover rig", format!("{:?}", setup.hover_rig)),
        ("autopilot engine", format!("{:?}", setup.autopilot_engine)),
        (
            "opponent autopilot",
            format!("{:?}", setup.opponent_autopilot),
        ),
        ("class gravity", format!("{:?}", setup.class_gravity_scale)),
        ("launch boost", format!("{:?}", setup.start_boost)),
        ("pilot assist", format!("{:?}", setup.pilot_assist)),
        ("wall restitution", format!("{:?}", setup.wall_restitution)),
        ("chase camera", format!("{:?}", setup.chase)),
    ]
}

/// What the craft's title decides about how a loaded race's craft look and are reported.
fn look_of(loaded: &Loaded) -> Vec<(&'static str, String)> {
    let view = &loaded.view;
    // The layout alone: the view also holds the string table, a map whose `Debug` order differs
    // from load to load.
    let now_playing = format!("{:?}", view.now_playing);
    let layout = now_playing.split(", font:").next().unwrap_or_default();
    vec![
        ("screen flash", format!("{:?}", view.screen_flash)),
        (
            "hull shine colour",
            format!("{}", view.hull_points.pass.is_some()),
        ),
        ("now playing", layout.to_string()),
    ]
}

#[test]
#[ignore = "needs disc images in data/images/"]
fn pulse_craft_on_a_pure_circuit_look_as_pulses_do() {
    let (Some(pure), Some(pulse)) = (oag_testdata::image(PURE), oag_testdata::image(PULSE)) else {
        return;
    };
    let (pure, pulse) = (pure.display().to_string(), pulse.display().to_string());
    let split = look_of(&race(&pure, Some(&pulse)));
    let own = look_of(&race(&pulse, None));
    let other = look_of(&race(&pure, None));
    for ((name, split), ((_, own), (_, other))) in split.into_iter().zip(own.into_iter().zip(other))
    {
        assert_ne!(
            own, other,
            "{name}: the two discs agree, so this proves nothing"
        );
        assert_eq!(split, own, "{name}: not the craft's");
    }
}

/// `circuit`'s race flown in `craft`'s craft flies as `craft`'s own race does. `must_differ`
/// names the parts the two discs must disagree on for the check to prove anything.
fn the_split_race_flies_as_the_craft_discs_does(circuit: &str, craft: &str, must_differ: &[&str]) {
    let (Some(circuit), Some(craft)) = (oag_testdata::image(circuit), oag_testdata::image(craft))
    else {
        return;
    };
    let (circuit, craft) = (circuit.display().to_string(), craft.display().to_string());
    let split = flight_of(&race(&circuit, Some(&craft)));
    let own = flight_of(&race(&craft, None));
    let other = flight_of(&race(&circuit, None));
    let mut left_behind = Vec::new();
    for ((name, split), ((_, own), (_, other))) in split.into_iter().zip(own.into_iter().zip(other))
    {
        if must_differ.contains(&name) {
            assert_ne!(
                own, other,
                "{name}: the two discs agree, so this proves nothing"
            );
        }
        if split != own {
            left_behind.push(name);
        }
    }
    assert!(
        left_behind.is_empty(),
        "not the craft disc's: {left_behind:?}"
    );
}

#[test]
#[ignore = "needs disc images in data/images/"]
fn pulse_craft_on_a_pure_circuit_fly_as_pulses_do() {
    the_split_race_flies_as_the_craft_discs_does(PURE, PULSE, &["craft laws", "launch boost"]);
}

#[test]
#[ignore = "needs disc images in data/images/"]
fn pure_craft_on_a_pulse_circuit_fly_as_pures_do() {
    the_split_race_flies_as_the_craft_discs_does(PULSE, PURE, &["craft laws", "launch boost"]);
}

#[test]
#[ignore = "needs disc images in data/images/"]
fn hd_craft_on_a_pulse_circuit_fly_as_hds_do() {
    the_split_race_flies_as_the_craft_discs_does(
        PULSE,
        HD,
        &[
            "craft laws",
            "hover rig",
            "pilot assist",
            "wall restitution",
        ],
    );
}

#[cfg(feature = "extensions")]
mod modules {
    use super::*;
    use std::sync::Arc;

    /// A module that does nothing, for `titles`.
    fn module(titles: &[&str]) -> oag_raceplay::extensions::Source {
        let wasm = wat::parse_str(format!(
            r#"(module
                (memory (export "memory") 1)
                (func (export "oag_abi") (result i32) i32.const {word})
                (func (export "oag_io") (result i32) i32.const 1024)
                (func (export "tick") (result i32) i32.const 0))"#,
            word = oag_ext_abi::ABI_WORD,
        ))
        .unwrap();
        oag_raceplay::extensions::Source {
            mod_id: "cross-disc-probe".to_string(),
            version: "1.0.0".to_string(),
            module: "probe.wasm".to_string(),
            titles: titles.iter().map(|t| t.to_string()).collect(),
            api: 1,
            memory_pages: 1,
            state_bytes: 8,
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

    fn runs(circuit: &str, craft: &str, titles: &[&str]) -> bool {
        let options = Options {
            source: circuit.to_string(),
            craft_source: Some(craft.to_string()),
            extensions: vec![module(titles)],
            no_effects: true,
            ..Options::default()
        };
        let loaded = load(&options).unwrap_or_else(|e| panic!("loading {circuit}: {e:#}"));
        oag_raceplay::Race::start(
            loaded.setup,
            oag_raceplay::ViewSetup::headless(),
            loaded.modules,
        )
        .core
        .sim
        .is_modded()
    }

    fn a_module_follows_the_craft(
        circuit: &str,
        craft: &str,
        circuit_slug: &str,
        craft_slug: &str,
    ) {
        let (Some(circuit), Some(craft)) =
            (oag_testdata::image(circuit), oag_testdata::image(craft))
        else {
            return;
        };
        let (circuit, craft) = (circuit.display().to_string(), craft.display().to_string());
        assert!(
            runs(&circuit, &craft, &[craft_slug]),
            "a module for the craft's title {craft_slug} is off"
        );
        assert!(
            !runs(&circuit, &craft, &[circuit_slug]),
            "a module for the circuit's title {circuit_slug} runs on another title's craft"
        );
    }

    #[test]
    #[ignore = "needs disc images in data/images/"]
    fn a_pulse_craft_module_runs_on_a_pure_circuit() {
        a_module_follows_the_craft(PURE, PULSE, "wipeout-pure", "wipeout-pulse");
    }

    #[test]
    #[ignore = "needs disc images in data/images/"]
    fn a_pure_craft_module_runs_on_a_pulse_circuit() {
        a_module_follows_the_craft(PULSE, PURE, "wipeout-pulse", "wipeout-pure");
    }
}
