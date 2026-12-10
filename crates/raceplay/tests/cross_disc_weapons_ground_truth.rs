//! A cross-disc race arms the craft's title's weapons: its table, its code laws, its models,
//! its particle effects and its cue banks, whichever disc the circuit is on (ADR-0112).
//!
//! Each direction loads three races, the split one and each disc alone, and holds the split
//! race's weapons to the craft disc's own load.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not
//! ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay \
//!     --run-ignored all -E 'test(/^cross_disc_weapons_ground_truth::/)'
//! ```

use oag_core::Rng;
use oag_gameplay::cue::Cue;
use oag_raceplay::{Loaded, Options, load};

const PULSE: &str = "data/images/pulse-psp-eu.chd";
const PURE: &str = "data/images/pure-psp-eu.chd";

/// An effect both discs ship under one name, which the Rocket flies in.
const FLARE: &str = oag_title::engine_effects::ROCKET_FLARE_EFFECT;

fn race(source: &str, craft_source: Option<&str>) -> Loaded {
    load(&Options {
        source: source.to_string(),
        craft_source: craft_source.map(str::to_string),
        ..Options::default()
    })
    .unwrap_or_else(|e| panic!("loading {source}: {e:#}"))
}

/// What of a loaded race is the weapons'.
fn arsenal(loaded: &Loaded) -> Vec<(&'static str, String)> {
    let setup = &loaded.setup;
    let view = &loaded.view;
    let effect = view
        .effects
        .get(FLARE)
        .unwrap_or_else(|| panic!("{FLARE} not loaded"));
    let sound = view
        .sounds
        .pick(Cue::Rocket, &mut Rng::new(1))
        .map(|(sound, looped)| format!("{sound:?} {looped}"));
    let rocket = loaded
        .rocket_model
        .as_ref()
        .map(|model| format!("{} {}", model.indices.len(), model.radius));
    vec![
        ("weapon table", format!("{:?}", setup.weapons)),
        ("opponent odds", format!("{:?}", setup.weapon_ai)),
        (
            "code laws",
            format!(
                "{:?} {:?} {:?}",
                setup.plasma_fall, setup.launch_normal_is_track_up, setup.own_craft_box_hides_track
            ),
        ),
        ("rocket model", format!("{rocket:?}")),
        ("rocket flare effect", format!("{effect:?}")),
        ("rocket cue", format!("{sound:?}")),
    ]
}

/// `circuit`'s race flown in `craft`'s craft carries `craft`'s weapons, and the two discs'
/// weapons differ in every part, so a part left on the circuit's disc is red.
fn the_split_race_arms_the_craft_disc(circuit: &str, craft: &str) {
    let (Some(circuit), Some(craft)) = (oag_testdata::image(circuit), oag_testdata::image(craft))
    else {
        return;
    };
    let (circuit, craft) = (circuit.display().to_string(), craft.display().to_string());
    let split = arsenal(&race(&circuit, Some(&craft)));
    let own = arsenal(&race(&craft, None));
    let other = arsenal(&race(&circuit, None));
    let mut left_behind = Vec::new();
    for ((name, split), ((_, own), (_, other))) in split.into_iter().zip(own.into_iter().zip(other))
    {
        assert_ne!(
            own, other,
            "{name}: the two discs agree, so this proves nothing"
        );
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
fn pulse_craft_on_a_pure_circuit_fire_pulses_weapons() {
    the_split_race_arms_the_craft_disc(PURE, PULSE);
}

#[test]
#[ignore = "needs disc images in data/images/"]
fn pure_craft_on_a_pulse_circuit_fire_pures_weapons() {
    the_split_race_arms_the_craft_disc(PULSE, PURE);
}
