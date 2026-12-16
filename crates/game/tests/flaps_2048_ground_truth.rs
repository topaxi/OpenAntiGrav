//! 2048's air-brake cues on the Vita package: a press of either air brake posts `flaps_l` or
//! `flaps_r` once on a team craft, `ZONE_Airbrake` on a Zone craft, dry and for the player alone
//! (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "The flap cues").
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^flaps_2048_ground_truth::/)'
//! ```
//!
//! Each race is run twice from the same inputs, once with the flap cues handed to the mixer and
//! once with them held back, and the two dumps are compared: what the cue added, and how loud
//! the mix is with and without it.

use oag_core::buttons::{Button, Input};
use oag_gameplay::cue::{Cue, CueEvent};
use oag_gameplay::{ControlScheme, InputSnapshot, PlayerInputs};
use oag_raceplay as race;

const SOURCE: &str = "data/extracted/vita/PCSF00007";

/// The last tick: after the countdown's release at about tick 420.
const TICKS: u64 = 1800;

/// `(tick pressed, button)`, each held for [`HELD`] ticks. The first is on the grid.
const PRESSES: [(u64, Button); 6] = [
    (200, Button::L),
    (600, Button::L),
    (840, Button::R),
    (1080, Button::L),
    (1320, Button::R),
    (1560, Button::R),
];

const HELD: u64 = 40;

fn load(mode: oag_race::Mode) -> Option<race::Race> {
    let image = oag_testdata::exact(SOURCE)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode,
        seed: Some(1),
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_control_scheme(ControlScheme::Veteran);
    Some(race)
}

fn held(tick: u64) -> u32 {
    let mut mask = 1 << Button::Cross as u32;
    for (at, button) in PRESSES {
        if (at..at + HELD).contains(&tick) {
            mask |= 1 << button as u32;
        }
    }
    mask
}

struct Run {
    /// Every flap cue raised, with the tick.
    raised: Vec<(u64, Cue)>,
    samples: Vec<f32>,
}

fn is_flap(cue: Cue) -> bool {
    matches!(cue, Cue::FlapLeft | Cue::FlapRight)
}

fn run(mode: oag_race::Mode, keep_flaps: bool, name: &str) -> Option<Run> {
    let mut race = load(mode)?;
    assert!(!race.sounds().flaps().is_empty(), "the flap cues load");
    let dir = oag_testdata::scratch::dir("flaps-2048");
    let wav = std::env::var_os("OAG_FLAPS_WAV").map_or_else(
        || dir.path().join(format!("{name}.wav")),
        |to| std::path::Path::new(&to).join(format!("{name}.wav")),
    );
    let mut audio = oag_sound::Audio::open(
        &oag_sound::settings::Settings::default(),
        Some(wav.clone()),
        None,
        std::time::Duration::ZERO,
        true,
    );
    let mut raised = Vec::new();
    let mut buttons = Input::new();
    for tick in 1..=TICKS {
        buttons.begin_frame(held(tick));
        race.tick(&PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::EMPTY
        }));
        for event in race.core.sim.pending_cues() {
            if is_flap(event.cue) {
                assert_eq!(usize::from(event.slot), race.core.player_slot());
                raised.push((tick, event.cue));
            }
        }
        oag_game::sound::race_tick_keeping(&mut audio, &mut race, |e: &CueEvent| {
            keep_flaps || !is_flap(e.cue)
        });
        audio.tick();
    }
    audio.finish().expect("writing the dump");
    let file = std::fs::read(&wav).expect("the dump");
    let samples = file[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32_768.0)
        .collect();
    Some(Run { raised, samples })
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, s| m.max(s.abs()))
}

/// The samples one run differs from the other by, and the report line a reader takes the
/// levels from.
fn added(name: &str, with: &Run, without: &Run) -> Vec<f32> {
    assert_eq!(with.samples.len(), without.samples.len());
    let added: Vec<f32> = with
        .samples
        .iter()
        .zip(&without.samples)
        .map(|(a, b)| a - b)
        .collect();
    let sounding = added.iter().filter(|s| s.abs() > 1.0 / 32_768.0).count();
    println!(
        "{name}: {} cue(s), added peak {:.4} over {} sample(s); mix peak {:.4} -> {:.4}, rms {:.5} -> {:.5}",
        with.raised.len(),
        peak(&added),
        sounding,
        peak(&without.samples),
        peak(&with.samples),
        rms(&without.samples),
        rms(&with.samples),
    );
    added
}

/// One cue for each press and none while a brake is held, the grid's press among them, and
/// each cue is heard.
fn every_press_posts_one_cue_and_is_heard(mode: oag_race::Mode, name: &str) {
    let Some(with) = run(mode, true, &format!("{name}-with")) else {
        return;
    };
    let want: Vec<(u64, Cue)> = PRESSES
        .iter()
        .map(|&(at, button)| {
            let cue = if button == Button::L {
                Cue::FlapLeft
            } else {
                Cue::FlapRight
            };
            (at, cue)
        })
        .collect();
    assert_eq!(with.raised, want);
    let Some(without) = run(mode, false, &format!("{name}-without")) else {
        return;
    };
    let added = added(name, &with, &without);
    // Stereo, at the dump's rate: the window from each press to the next.
    let per_tick = added.len() / TICKS as usize;
    let window = |tick: u64| {
        let from = (tick as usize - 1) * per_tick;
        &added[from..from + 60 * per_tick]
    };
    assert!(
        peak(&added[..199 * per_tick]) == 0.0,
        "nothing before the first press"
    );
    for (at, _) in PRESSES {
        assert!(peak(window(at)) > 0.01, "the press at tick {at} is silent");
    }
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_team_craft_posts_its_flap_cue_once_per_air_brake_press() {
    every_press_posts_one_cue_and_is_heard(oag_race::Mode::SingleRace, "team");
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_zone_craft_posts_its_airbrake_cue_once_per_air_brake_press() {
    every_press_posts_one_cue_and_is_heard(oag_race::Mode::Zone, "zone");
}

/// The original's craft update skips its cue block in Detonator (mode id 14), so no press
/// posts there.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_detonator_race_posts_no_flap_cue() {
    let Some(with) = run(oag_race::Mode::Detonator, true, "detonator") else {
        return;
    };
    assert_eq!(with.raised, []);
}

/// Each side's cue is heard on its own side: its list keys one voice at 270 degrees
/// (`flaps_l`) or 90 (`flaps_r`), the post handing it no cue variables.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn each_flap_cue_is_heard_on_its_own_side() {
    let Some(race) = load(oag_race::Mode::SingleRace) else {
        return;
    };
    for cue in [Cue::FlapLeft, Cue::FlapRight] {
        let mut mixer = oag_audio::Mixer::new(48_000);
        let mut rng = oag_core::rng::Rng::new(1);
        let ids = race.sounds().flaps().play(&mut mixer, &mut rng, cue, 200.0);
        let mut out = Vec::new();
        let playing = mixer.active_modulators();
        for _ in 0..20 {
            mixer.render_tick(60, &mut out);
        }
        for &id in &ids {
            mixer.stop(id);
        }
        for _ in 0..20 {
            mixer.render_tick(60, &mut Vec::new());
        }
        let modulators = (playing, mixer.active_modulators());
        let channel = |c: usize| out.iter().skip(c).step_by(2).copied().collect::<Vec<_>>();
        let (left, right) = (rms(&channel(0)), rms(&channel(1)));
        let (near, far) = if cue == Cue::FlapLeft {
            (left, right)
        } else {
            (right, left)
        };
        assert!(!ids.is_empty() && near > 0.01, "{cue:?} is silent");
        assert_eq!(
            modulators,
            (1, 0),
            "{cue:?} wobbles and leaves nothing behind"
        );
        assert!(near > 2.0 * far, "{cue:?}: {left} left, {right} right");
    }
}

/// What the cue does to the mix over a whole lap, air brakes pressed every four seconds:
/// printed, not asserted, for the numbers on `gearbox.md`.
///
/// ```sh
/// OAG_SWEEP=1 OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
///     -E 'test(/^flaps_2048_ground_truth::the_mix_over_a_lap/)' --no-capture
/// ```
#[test]
#[ignore = "a sweep: prints the lap mix numbers when OAG_SWEEP is set"]
fn the_mix_over_a_lap_with_air_brakes() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    for mode in [oag_race::Mode::SingleRace, oag_race::Mode::Zone] {
        let runs: Vec<_> = [false, true]
            .into_iter()
            .filter_map(|keep| lap(mode, keep))
            .collect();
        let [without, with] = runs.as_slice() else {
            return;
        };
        for (label, run) in [("without", without), ("with", with)] {
            println!(
                "{mode:?} {label}: {} tick(s), {} cue(s), peak {:.3}, deepest gain {:.3}, limited {}, rms {:.5}, press windows rms {:.5}",
                run.ticks,
                run.presses.len(),
                run.limiter.0,
                run.limiter.1,
                run.limiter.2,
                rms(&run.samples),
                rms(&run.windows()),
            );
        }
    }
}

struct Lap {
    ticks: u64,
    presses: Vec<u64>,
    /// Pre-limiter peak, deepest gain, limited frames.
    limiter: (f32, f32, u64),
    samples: Vec<f32>,
}

impl Lap {
    /// The samples of the second after each press.
    fn windows(&self) -> Vec<f32> {
        let per_tick = self.samples.len() / self.ticks as usize;
        self.presses
            .iter()
            .flat_map(|&at| {
                let from = (at as usize - 1) * per_tick;
                let to = (from + 60 * per_tick).min(self.samples.len());
                self.samples[from..to].to_vec()
            })
            .collect()
    }
}

/// From the countdown to the first completed lap, flown by the Autopilot's driver (the buttons
/// are still read for the cue), alternating sides every 240 ticks.
fn lap(mode: oag_race::Mode, keep_flaps: bool) -> Option<Lap> {
    let mut race = load(mode)?;
    race.core.sim.set_autopilot(true);
    let dir = oag_testdata::scratch::dir("flaps-2048-lap");
    let wav = dir.path().join("lap.wav");
    let mut audio = oag_sound::Audio::open(
        &oag_sound::settings::Settings::default(),
        Some(wav.clone()),
        None,
        std::time::Duration::ZERO,
        true,
    );
    let mut buttons = Input::new();
    let mut presses = Vec::new();
    let mut tick = 0;
    let first = race.core.sim.world.race[0].lap;
    // The counter steps once as the grid crosses the line and once more a lap later.
    let mut steps = 0;
    let mut last = first;
    while steps < 2 && tick < 12_000 {
        tick += 1;
        let mut mask = 1 << Button::Cross as u32;
        if tick % 240 < 40 && tick > 240 {
            let button = if (tick / 240) % 2 == 0 {
                Button::L
            } else {
                Button::R
            };
            mask |= 1 << button as u32;
            if tick % 240 == 0 {
                presses.push(tick);
            }
        }
        buttons.begin_frame(mask);
        race.tick(&PlayerInputs::single(InputSnapshot {
            buttons,
            ..InputSnapshot::EMPTY
        }));
        oag_game::sound::race_tick_keeping(&mut audio, &mut race, |e: &CueEvent| {
            keep_flaps || !is_flap(e.cue)
        });
        audio.tick();
        let now = race.core.sim.world.race[0].lap;
        if now != last {
            println!("{mode:?}: lap counter {last} -> {now} at tick {tick}");
            steps += 1;
            last = now;
        }
    }
    let limiter = audio
        .output()
        .with_mixer(|m| (m.peak(), m.deepest_limit(), m.limited()));
    audio.finish().expect("writing the dump");
    let samples = std::fs::read(&wav).expect("the dump")[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32_768.0)
        .collect();
    Some(Lap {
        ticks: tick,
        presses,
        limiter,
        samples,
    })
}
