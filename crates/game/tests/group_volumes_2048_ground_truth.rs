//! 2048's authored group volumes on a real race: the row per state on the buses, and each
//! cue's own group on its sounds
//! (`docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md`).
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^group_volumes_2048_ground_truth::/)'
//! ```

use oag_audio::Bus;
use oag_core::Rng;
use oag_gameplay::cue::Cue;
use oag_gameplay::{InputSnapshot, PlayerInputs};
use oag_raceplay as race;
use oag_sound::sfx::CueTables;

const SOURCE: &str = "data/extracted/vita/PCSF00007";

/// Past the countdown's release (about tick 420) by far more than the groups take to ease.
const TICKS: u64 = 1300;
/// Still on the grid.
const GRID: u64 = 100;

#[derive(Debug, Clone, Copy)]
struct Mix {
    music: f32,
    effects: f32,
    speech: f32,
    /// `user1` to `user16`.
    groups: [f32; 16],
}

impl Mix {
    /// `userN` as a share of the effects slider.
    fn share(&self, n: usize) -> f32 {
        self.groups[n - 1] / self.effects
    }
}

struct Run {
    grid: Mix,
    end: Mix,
}

fn run(loaded: Box<race::Loaded>) -> Run {
    let loaded = *loaded;
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let settings = oag_sound::settings::Settings::default();
    let mut audio = oag_sound::Audio::open(&settings, None, None, std::time::Duration::ZERO, true);
    let read = |audio: &oag_sound::Audio| {
        audio.output().with_mixer(|mixer| Mix {
            music: mixer.bus_gain(Bus::Music),
            effects: mixer.bus_gain(Bus::Sfx),
            speech: mixer.bus_gain(Bus::Speech),
            groups: std::array::from_fn(|n| mixer.bus_gain(Bus::Group(n as u8 + 1))),
        })
    };
    let mut grid = None;
    for tick in 1..=TICKS {
        race.tick(&PlayerInputs::single(InputSnapshot::EMPTY));
        oag_game::sound::race_tick(&mut audio, &mut race);
        if tick == 1 {
            assert!(
                audio
                    .output()
                    .with_mixer(|mixer| mixer.volume_group_routing()),
                "the first tick's cues start on a plain bus and stay there"
            );
        }
        audio.tick();
        if tick == GRID {
            grid = Some(read(&audio));
        }
    }
    Run {
        grid: grid.expect("the grid tick ran"),
        end: read(&audio),
    }
}

fn options(mode: oag_race::Mode) -> Option<race::Options> {
    let image = oag_testdata::exact(SOURCE)?;
    Some(race::Options {
        source: image.display().to_string(),
        mode,
        seed: Some(1),
        ..race::Options::default()
    })
}

#[track_caller]
fn near(value: f32, expected: f32, what: &str) {
    assert!(
        (value - expected).abs() < 0.005,
        "{what}: {value} against {expected}"
    );
}

/// The rows the disc authors, `Data\audio\sound\GlobalAudioConfig.xml`: a named mode's
/// `RaceNormalCrossPlay`, a Zone race's `RaceNormalZone`, an event's `RaceNormal`, and the
/// `Countdown` row on the grid of each.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn each_2048_race_plays_its_own_authored_row() {
    let Some(named) = options(oag_race::Mode::SingleRace) else {
        return;
    };
    let zone = options(oag_race::Mode::Zone).expect("the same package");
    let music = oag_sound::settings::Settings::default().music_volume.gain();
    for (what, load, user4, user7, user8, user10) in [
        (
            "single race",
            (&|| race::load(&named)) as &dyn Fn() -> _,
            0.6,
            0.42,
            0.4,
            0.35,
        ),
        ("zone", &|| race::load(&zone), 0.55, 0.42, 0.3, 0.0),
        (
            "event",
            &|| race::load_event(&named, "2048 - Event 4"),
            0.55,
            0.42,
            0.4,
            0.35,
        ),
    ] {
        let run = run(Box::new(load().expect("loads")));
        near(run.grid.share(7), 0.7, &format!("{what}: countdown engine"));
        near(run.grid.music, 0.0, &format!("{what}: countdown music"));
        let end = run.end;
        near(end.music, music * 0.7, &format!("{what}: music"));
        near(end.share(4), user4, &format!("{what}: turbo and pads"));
        near(end.share(7), user7, &format!("{what}: engine"));
        near(end.share(8), user8, &format!("{what}: environment"));
        near(end.share(10), user10, &format!("{what}: ship idle"));
        near(end.groups[0], end.speech, &format!("{what}: speech"));
    }
}

/// Every cue a race loads carries the group of its own bank record, and the families land on
/// the group the file's comment names: speech `user1`, weapons `user3`, pads `user4`,
/// collisions `user6`.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_2048_races_sounds_carry_their_cues_group() {
    let Some(options) = options(oag_race::Mode::SingleRace) else {
        return;
    };
    let loaded = race::load(&options).expect("loads");
    let banks = &loaded.view.sounds;
    let mut rng = Rng::new(1);
    let mut groups = std::collections::BTreeMap::new();
    for cue in Cue::ALL.into_iter().chain([Cue::Go, Cue::Ready]) {
        if let Some(voices) = banks.voices(cue, &mut rng) {
            let mut found: Vec<u8> = voices.iter().map(|v| v.sound.volume_group()).collect();
            found.sort_unstable();
            found.dedup();
            groups.insert(cue.name(), found);
        }
    }
    for (name, found) in &groups {
        println!("{name}: {found:?}");
        assert!(
            found.iter().all(|g| (3..=16).contains(g)),
            "{name} carries {found:?}"
        );
    }
    for (cue, group) in [
        (Cue::Go, 3),
        (Cue::SpeedupPad, 6),
        (Cue::Absorb, 5),
        (Cue::Collision, 8),
    ] {
        assert_eq!(groups.get(cue.name()), Some(&vec![group]), "{}", cue.name());
    }
}

/// Each cue's group byte across the race banks, streamed speech included: the census the
/// doc page's table is read from.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn every_2048_race_bank_files_its_cues_in_the_authored_groups() {
    let Some(root) = oag_testdata::exact(SOURCE) else {
        return;
    };
    let mut archives = oag_2048::open(&root.display().to_string()).expect("open 2048");
    let mut census = Vec::new();
    for bank_name in [
        "Ship_NGP",
        "Ship_NGP_Zone",
        "shipHD",
        "Weapons_NGP",
        "speech",
        "speech_zone_NGP",
        "Speech_NGP",
        "frontend",
        "crowd_NGP",
        "generaltrack",
    ] {
        let path = format!(r"Data\audio\sound\{bank_name}.bnk");
        let blob = archives.read_name(&path).expect("the bank reads");
        let bank = oag_formats::sblk::Bank::parse(&blob)
            .or_else(|_| oag_formats::sblk::Bank::parse_streams(&blob))
            .expect("the bank parses");
        let mut counts = std::collections::BTreeMap::<u8, usize>::new();
        for cue in bank.cues() {
            *counts.entry(cue.group).or_default() += 1;
        }
        println!("{bank_name}: {counts:?}");
        census.push((bank_name, counts.into_keys().collect::<Vec<_>>()));
    }
    let expected: [(&str, &[u8]); 10] = [
        ("Ship_NGP", &[0, 6, 8, 9, 12]),
        ("Ship_NGP_Zone", &[0, 3, 4, 8, 9, 12]),
        ("shipHD", &[0, 3, 4, 8, 9, 12]),
        ("Weapons_NGP", &[0, 4, 5, 6, 7, 11]),
        ("speech", &[3, 11]),
        ("speech_zone_NGP", &[0, 3]),
        ("Speech_NGP", &[3, 15]),
        ("frontend", &[16]),
        ("crowd_NGP", &[12]),
        ("generaltrack", &[10]),
    ];
    for ((name, found), (want_name, want)) in census.iter().zip(expected) {
        assert_eq!(*name, want_name);
        assert_eq!(found, want, "{name}");
    }
}

/// Critical energy (`[10, 20)` percent, never in Zone) and the finish take the rows
/// `FUN_8115dc4c` and `FUN_811743e4` set.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn critical_energy_and_the_finish_take_their_own_rows() {
    use oag_sound::hd_mix::State;
    let Some(named) = options(oag_race::Mode::SingleRace) else {
        return;
    };
    let zone = options(oag_race::Mode::Zone).expect("the same package");
    for (what, load, base) in [
        (
            "single race",
            (&|| race::load(&named)) as &dyn Fn() -> _,
            State::RaceNormalCrossPlay,
        ),
        ("zone", &|| race::load(&zone), State::RaceNormalZone),
        (
            "event",
            &|| race::load_event(&named, "2048 - Event 4"),
            State::RaceNormal,
        ),
    ] {
        let loaded = Box::new(load().expect("loads"));
        let loaded = *loaded;
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        // Past the countdown's release.
        for _ in 0..600 {
            race.tick(&PlayerInputs::single(InputSnapshot::EMPTY));
        }
        let slot = race.core.player_slot();
        let max = race.core.sim.world.ships[slot].handling.dimensions.shield;
        let mut states = |energies: &[f32], finished: bool| {
            let settings = oag_sound::settings::Settings::default();
            let mut audio =
                oag_sound::Audio::open(&settings, None, None, std::time::Duration::ZERO, true);
            race.core.sim.world.race[slot].finished = finished;
            for &percent in energies {
                race.core.sim.world.ships[slot].physics.shield = max * percent / 100.0;
                oag_game::sound::race_tick(&mut audio, &mut race);
            }
            audio.mix_state()
        };
        let critical = if base == State::RaceNormalZone {
            base
        } else {
            State::CriticalEnergy
        };
        for (energies, expected) in [
            (&[20.0][..], base),
            (&[19.9], critical),
            (&[10.0], critical),
            (&[9.9], base),
            (&[15.0, 5.0], critical),
            (&[15.0, 20.0], base),
        ] {
            assert_eq!(states(energies, false), expected, "{what}: {energies:?}");
        }
        assert_eq!(states(&[50.0], true), State::PostRace, "{what}: finished");
        assert_eq!(
            states(&[15.0], true),
            State::PostRace,
            "{what}: finished low"
        );
        assert_eq!(states(&[0.0], true), base, "{what}: a wreck");
    }
}
