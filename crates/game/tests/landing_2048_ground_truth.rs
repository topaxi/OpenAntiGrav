//! 2048's `Land_antigrav` over a lap of Mall on the Vita package: a craft that comes down from a
//! jump posts it, one that rides level does not
//! (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "The landing cues").
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^landing_2048_ground_truth::/)' --no-capture
//! ```
//!
//! The race is our simulation flown by the Autopilot's driver. Each tick's frame is the one the
//! game builds, and the player's box is stepped from it over the loaded bank.

use oag_core::buttons::{Button, Input};
use oag_core::rng::Rng;
use oag_gameplay::{ControlScheme, InputSnapshot, PlayerInputs};
use oag_raceplay as race;
use oag_sound::sfx::{
    GearboxAction, GearboxCraft, GearboxInputs, GearboxPlace, GearboxShot, gearbox_ship_number,
};

const SOURCE: &str = "data/extracted/vita/PCSF00007";
const TRACK: &str = r"Data\art\published\environments\mall\track.vex";
/// A lap and the grid before it.
const TICKS: u64 = 4500;
/// Posts this close together are one landing.
const SAME_LANDING: u64 = 30;
/// The road under the craft is level where it rises or falls no more than this over a second.
const LEVEL_RISE: f32 = 0.25;

#[derive(Default)]
struct Lap {
    /// Every tick that posted the cue.
    posts: Vec<u64>,
    /// The height and the road's height under the craft, each tick.
    ride: Vec<(f32, f32)>,
}

impl Lap {
    /// The first tick of each landing.
    fn landings(&self) -> Vec<u64> {
        let mut out: Vec<u64> = Vec::new();
        let mut last = 0;
        for &tick in &self.posts {
            if out.is_empty() || tick > last + SAME_LANDING {
                out.push(tick);
            }
            last = tick;
        }
        out
    }

    /// The ticks inside a second of level road.
    fn level(&self) -> Vec<bool> {
        let mut level = vec![false; self.ride.len()];
        for from in 0..self.ride.len().saturating_sub(60) {
            let road = self.ride[from..from + 60].iter().map(|r| r.1);
            let low = road.clone().fold(f32::MAX, f32::min);
            let high = road.fold(f32::MIN, f32::max);
            if high - low <= LEVEL_RISE {
                level[from..from + 60].fill(true);
            }
        }
        level
    }
}

fn lap() -> Option<Lap> {
    let image = oag_testdata::exact(SOURCE)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        seed: Some(1),
        track: Some(TRACK.to_owned()),
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_control_scheme(ControlScheme::Veteran);
    race.core.sim.set_autopilot(true);

    let slot = race.core.player_slot();
    let number = race
        .core
        .slot_team(slot)
        .and_then(gearbox_ship_number)
        .expect("the player flies a 2048 team");
    let set = race.sounds().gearbox();
    assert!(set.has_shot(GearboxShot::Land), "Land_antigrav loads");
    assert!(set.has_shot(GearboxShot::LandCockpit));
    let mut craft = GearboxCraft::new(set, number).expect("a gearbox");
    let mut mixer = oag_audio::Mixer::new(48_000);
    let mut rng = Rng::new(1);

    let mut lap = Lap::default();
    let mut buttons = Input::new();
    for tick in 1..=TICKS {
        buttons.begin_frame(1 << Button::Cross as u32);
        race.tick(&PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::EMPTY
        }));
        let frame =
            oag_game::sound::frame_of(&race, Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (position, speed) = frame.craft[slot].expect("the player is on the grid");
        let actions = craft.tick(
            &mut mixer,
            &mut rng,
            GearboxInputs {
                speed_field: speed
                    * oag_core::math::SPEED_TO_KMH
                    * oag_core::math::SPEED_FIELD_GAIN,
                pedal: frame.thrusts[slot],
                lean: frame.leans[slot],
                player: true,
                racing: !frame.thrust_gated,
                finished: false,
                zone: 0,
                internal: frame.internal_view,
                reversing: frame.reversing,
                height: frame.ground_heights[slot],
                lands: frame.landing_cue,
                accel_over: false,
                decel_over: false,
            },
            frame.running,
            GearboxPlace {
                position: position.to_array(),
                bus: oag_audio::Bus::Sfx,
                range: None,
            },
            &oag_audio::Listener::at_origin(),
        );
        if actions.iter().any(|a| {
            matches!(
                a,
                GearboxAction::Shot(GearboxShot::Land | GearboxShot::LandCockpit)
            )
        }) {
            lap.posts.push(tick);
        }
        lap.ride.push((
            frame.ground_heights[slot],
            position.y - frame.ground_heights[slot],
        ));
    }
    Some(lap)
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_lap_of_mall_posts_its_landings_and_nothing_on_level_road() {
    let Some(lap) = lap() else {
        return;
    };
    let level = lap.level();
    let on_level = lap
        .posts
        .iter()
        .filter(|&&tick| level[tick as usize - 1])
        .count();
    let heights = lap.ride.iter().map(|r| r.0);
    println!(
        "landings {:?}; {} post(s), {on_level} of them on {} level tick(s); height {:.2} to {:.2}",
        lap.landings(),
        lap.posts.len(),
        level.iter().filter(|&&l| l).count(),
        heights.clone().fold(f32::MAX, f32::min),
        heights.fold(f32::MIN, f32::max),
    );
    assert_eq!(lap.landings(), LANDINGS);
    assert!(
        level.iter().filter(|&&l| l).count() > 600,
        "a level stretch"
    );
    assert_eq!(on_level, 0);
}

/// The first tick of each landing. The first is the hover rising through the window as the grid
/// is released, which the law posts too; the two jumps of this lap end at ticks 2387 and 3975. At
/// 2271 and 3399 the road steepens under the craft and presses it down to the law's 3.5 units.
const LANDINGS: [u64; 8] = [353, 897, 1643, 2271, 2387, 3399, 3755, 3975];
