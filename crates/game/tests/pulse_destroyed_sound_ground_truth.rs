//! A destroyed craft on a real Pulse disc is heard as in the original: `EXPLSMALL` at state 5 and
//! `EXPLBIG` at state 6 on a rival's craft, `EXPLSMALL_PC` and `EXPLBIG_PC` for the player, and in
//! Zone `SHIP_DEST` with the big blast
//! (`docs/ghidra/functions/psp-pulse-usa/emitter-range.md`, "The destroyed craft's cues").
//! PSP EU, PSP USA and PS2 EU.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this project does not ship.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^pulse_destroyed_sound_ground_truth::/)'
//! ```
//!
//! What it pins that the unit tests in `oag-raceplay` cannot: that each name resolves to a
//! waveform in the bank the race loads, and that the mixer opens a voice for it.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_physics::CraftState;
use oag_raceplay as race;

const PLAYER: usize = 0;
const OPPONENT: usize = 3;

const IMAGES: [&str; 3] = [
    "data/images/pulse-psp-eu.chd",
    "data/images/pulse-psp-usa.chd",
    "data/images/pulse-ps2-eu.chd",
];

const EXPLOSIONS: [Cue; 5] = [
    Cue::ShipExplosionSmall,
    Cue::ShipExplosionSmallPlayer,
    Cue::ShipExplosion,
    Cue::ShipExplosionPlayer,
    Cue::ShipDestroyedLine,
];

fn load(image: &str, mode: oag_race::Mode) -> Option<(Vec<String>, race::Race)> {
    let path = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        ..race::Options::default()
    })
    .expect("loading the race");
    let report = loaded.report.clone();
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    Some((report, race))
}

fn resolves(report: &[String], name: &str) -> bool {
    report
        .iter()
        .any(|line| line.starts_with(&format!("sfx: {name} -> ")))
}

fn audio() -> oag_sound::Audio {
    oag_sound::Audio::open(
        &oag_sound::settings::Settings::default(),
        Some(std::path::PathBuf::from("/dev/null")),
        None,
        oag_audio::MIN_BUFFER,
        false,
    )
}

/// One tick with `slot` set to `state`: the explosion cues raised, and the mixer's voice count.
fn step(
    race: &mut race::Race,
    audio: &mut oag_sound::Audio,
    slot: usize,
    state: CraftState,
    timer: f32,
    keep: impl Fn(&oag_gameplay::cue::CueEvent) -> bool,
) -> (Vec<(Cue, usize)>, usize) {
    let physics = &mut race.core.sim.world.ships[slot].physics;
    physics.craft_state = state;
    physics.state_timer = timer;
    race.tick(&PlayerInputs::none());
    let raised = race
        .core
        .sim
        .pending_cues()
        .iter()
        .filter(|event| EXPLOSIONS.contains(&event.cue))
        .map(|event| (event.cue, usize::from(event.slot)))
        .collect();
    oag_game::sound::race_tick_keeping(audio, race, keep);
    audio.tick();
    (
        raised,
        audio.output().with_mixer(|mixer| mixer.active_voices()),
    )
}

/// Destroys `slot` and runs it to past the big blast: the cues in order, with the tick each was
/// raised on relative to state 5, and the mixer's voice count at every tick.
fn destroy(
    race: &mut race::Race,
    audio: &mut oag_sound::Audio,
    slot: usize,
    keep: &dyn Fn(&oag_gameplay::cue::CueEvent) -> bool,
) -> (Vec<(usize, Cue, usize)>, Vec<usize>) {
    let mut cues = Vec::new();
    let mut voices = Vec::new();
    let (raised, _) = step(race, audio, slot, CraftState::Destroyed, 0.5, keep);
    assert_eq!(raised, [], "state 4 plays no explosion");
    for tick in 0..100 {
        let (raised, live) = step(race, audio, slot, CraftState::Eliminated, 20.0, keep);
        cues.extend(raised.into_iter().map(|(cue, slot)| (tick, cue, slot)));
        voices.push(live);
    }
    (cues, voices)
}

fn warm(race: &mut race::Race) {
    for _ in 0..30 {
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
    }
}

#[test]
#[ignore = "needs the Pulse images in data/images/"]
fn a_destroyed_craft_blasts_on_the_state_edges_and_every_name_resolves() {
    for image in IMAGES {
        let Some((report, mut race)) = load(image, oag_race::Mode::SingleRace) else {
            continue;
        };
        for name in ["EXPLSMALL", "EXPLBIG", "EXPLSMALL_PC", "EXPLBIG_PC"] {
            assert!(resolves(&report, name), "{image}: {name}: {report:#?}");
        }
        let mut audio = audio();
        warm(&mut race);
        for (slot, small, big) in [
            (OPPONENT, Cue::ShipExplosionSmall, Cue::ShipExplosion),
            (
                PLAYER,
                Cue::ShipExplosionSmallPlayer,
                Cue::ShipExplosionPlayer,
            ),
        ] {
            let (cues, _) = destroy(&mut race, &mut audio, slot, &|_| true);
            let [(0, a, s), (at, b, t)] = cues[..] else {
                panic!("{image}: slot {slot}: {cues:?}");
            };
            assert_eq!((a, b, s, t), (small, big, slot, slot), "{image}");
            // State 5 is 1.5 s: the big blast is 90 ticks on.
            assert!((89..=91).contains(&at), "{image}: the big blast at {at}");
        }
    }
}

/// The blasts are voices in the mixer: the same ticks with and without the four cues.
#[test]
#[ignore = "needs the Pulse images in data/images/"]
fn the_blasts_open_voices() {
    for image in IMAGES {
        let voices = |slot: usize, dropped: &[Cue]| {
            let (_, mut race) = load(image, oag_race::Mode::SingleRace)?;
            let mut audio = audio();
            warm(&mut race);
            let keep = |event: &oag_gameplay::cue::CueEvent| !dropped.contains(&event.cue);
            Some(destroy(&mut race, &mut audio, slot, &keep).1)
        };
        for (slot, small, big) in [
            (OPPONENT, Cue::ShipExplosionSmall, Cue::ShipExplosion),
            (
                PLAYER,
                Cue::ShipExplosionSmallPlayer,
                Cue::ShipExplosionPlayer,
            ),
        ] {
            let Some(with) = voices(slot, &[]) else {
                continue;
            };
            let without_small = voices(slot, &[small]).expect("the disc");
            let without_big = voices(slot, &[big]).expect("the disc");
            assert!(
                with[0] > without_small[0],
                "{image}: slot {slot}: the small blast opens no voice: {} / {}",
                with[0],
                without_small[0]
            );
            assert!(
                with[92] > without_big[92],
                "{image}: slot {slot}: the big blast opens no voice: {} / {}",
                with[92],
                without_big[92]
            );
        }
    }
}

/// Zone reads `ship_zone.bnk`, which holds no `_PC` name, so the player's blasts are silent there
/// and the loader says so; `SHIP_DEST` comes out of `speech_results.bnk`.
#[test]
#[ignore = "needs the Pulse images in data/images/"]
fn a_zone_craft_says_ship_dest_and_names_what_its_bank_lacks() {
    for image in IMAGES {
        let Some((report, mut race)) = load(image, oag_race::Mode::Zone) else {
            continue;
        };
        for name in ["EXPLSMALL_PC", "EXPLBIG_PC"] {
            assert!(!resolves(&report, name), "{image}: {name} resolved in Zone");
            assert!(
                report
                    .iter()
                    .any(|l| l.starts_with(&format!("sfx: {name} not loaded:"))),
                "{image}: {name} is silent without a report line: {report:#?}"
            );
        }
        assert!(resolves(&report, "SHIP_DEST"), "{image}: {report:#?}");
        let mut mixer = audio();
        warm(&mut race);
        let (cues, _) = destroy(&mut race, &mut mixer, PLAYER, &|_| true);
        let heard: Vec<Cue> = cues.iter().map(|&(_, cue, _)| cue).collect();
        assert_eq!(
            heard,
            [
                Cue::ShipExplosionSmallPlayer,
                Cue::ShipExplosionPlayer,
                Cue::ShipDestroyedLine
            ],
            "{image}"
        );
        let voices = |dropped: &[Cue]| {
            let (_, mut race) = load(image, oag_race::Mode::Zone).expect("the disc");
            let mut audio = audio();
            warm(&mut race);
            let keep = |event: &oag_gameplay::cue::CueEvent| !dropped.contains(&event.cue);
            destroy(&mut race, &mut audio, PLAYER, &keep).1
        };
        let (with, without) = (voices(&[]), voices(&[Cue::ShipDestroyedLine]));
        assert!(
            with[92] > without[92],
            "{image}: SHIP_DEST opens no voice: {} / {}",
            with[92],
            without[92]
        );
    }
}
