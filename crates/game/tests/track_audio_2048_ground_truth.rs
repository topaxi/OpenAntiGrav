//! 2048's circuit emitters: which authored `sound` nodes resolve to a cue, and
//! that what resolves is heard.
//!
//! **`#[ignore]`d and never run in CI.** They need the decrypted Vita package
//! under `data/extracted/vita/`. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! Evidence: `docs/formats/2048-audio.md`. The bank location is
//! `oag_title::TrackBanks::circuit`, the shared labels its `shared`
//! list, and the lookup is `sblk::Bank::cue_named_or_hashed`.

use std::path::Path;

use oag_game::sound::listener_of;
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_sound::sfx::TrackEmitters;
use oag_tables::handling::SpeedClass;

const IMAGE: &str = "data/extracted/vita/PCSF00007";

fn track(circuit: &str) -> String {
    format!(r"Data\art\published\{circuit}\track.vex")
}

fn load(circuit: &str) -> Option<TrackEmitters> {
    let path = oag_testdata::exact(IMAGE)?;
    let mut archives = oag_2048::open(&path.display().to_string()).expect("opening 2048");
    let track = track(circuit);
    let blob = archives.read_name(&track).expect("the circuit");
    let loaded = TrackEmitters::load(&mut archives, oag_2048::race::SOUND_BANKS, &track, &blob);
    for line in &loaded.report {
        println!("{circuit}: {line}");
    }
    Some(loaded)
}

/// `(circuit, emitters, resolved, unresolved references)`, every circuit with a
/// `track.vex` in the base package.
///
/// The unresolved ones are authored against a cue the named bank does not
/// hold: the circuit's bank spells every name it owns (the hashed name pool,
/// `Bank::hashed_names`) and none is the missing one, so these are the disc's
/// own dangling references, as Pulse's five are. `mall` is the odd one: its
/// manifest loads `env_tower.bnk` (label `env_tow`) while its two `startline`
/// nodes spell `env_mal`, a bank that ships nowhere.
const CIRCUITS: [(&str, usize, usize, &[&str]); 10] = [
    (r"environments\altima", 41, 40, &["env_alt~boat"]),
    (r"environments\arena", 3, 3, &[]),
    (r"environments\bridge", 4, 4, &[]),
    (r"environments\cathedral", 12, 12, &[]),
    (r"environments\mall", 5, 3, &["env_mal~startline"]),
    (r"environments\park", 2, 2, &[]),
    (r"environments\sol", 57, 57, &[]),
    (
        r"environments\square",
        45,
        0,
        &["crowd~crowdf", "env_squ~neoon_small"],
    ),
    (r"environments\subway", 9, 9, &[]),
    (
        r"environments\tower",
        48,
        44,
        &[
            "env_tow~NGP_Tannoy_1",
            "env_tow~NGP_Tannoy_3",
            "env_tow~NGP_Tannoy_4",
        ],
    ),
];

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn altima_resolves_forty_of_its_forty_one_emitters_and_the_rest_match_the_table() {
    for (circuit, total, resolved, dangling) in CIRCUITS {
        let Some(loaded) = load(circuit) else {
            return;
        };
        let got = loaded.omni.len() + loaded.directional.len();
        let playing = loaded
            .omni
            .iter()
            .chain(&loaded.directional)
            .filter(|n| n.sound.is_some())
            .count();
        assert_eq!((got, playing), (total, resolved), "{circuit}");
        let unplayed: Vec<&String> = loaded
            .report
            .iter()
            .filter(|l| {
                l.contains("node(s) dangle")
                    || l.contains("node(s) play nothing")
                    || l.contains("control only")
            })
            .collect();
        assert_eq!(unplayed.len(), dangling.len(), "{circuit}: {unplayed:#?}");
        for reference in dangling {
            assert!(
                unplayed
                    .iter()
                    .any(|l| l.starts_with(&format!("track audio {reference}"))),
                "{circuit}: {reference} was not reported"
            );
        }
        for node in loaded.omni.iter().chain(&loaded.directional) {
            if let Some(sound) = &node.sound {
                assert!(
                    sound.waveforms.iter().any(|(w, _)| w.seconds() > 0.0),
                    "{circuit}: {} plays an empty waveform",
                    node.emitter.cue
                );
            }
        }
        assert!(
            !loaded
                .report
                .iter()
                .any(|l| l.contains("not read") || l.contains("not a sound bank")),
            "{circuit}: a bank was not read"
        );
    }
}

struct Render {
    pcm: Vec<i16>,
    peak_voices: usize,
    clipped: u64,
    in_range_ticks: usize,
    in_range: Vec<bool>,
    wav: std::path::PathBuf,
}

/// One 40 s Altima lap rendered through the real mixer to `name`, with the
/// circuit's emitters kept or dropped, as the PCM and the ticks one was in range.
fn render(image: &Path, name: &str, keep: bool) -> Render {
    let mut loaded = race::load(&race::Options {
        source: image.display().to_string(),
        track: Some(track(r"environments\altima")),
        ..race::Options::default()
    })
    .expect("loading the race");
    let emitters = loaded.view.track_emitters.clone();
    if !keep {
        loaded.view.track_emitters = TrackEmitters::default();
    }
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    let wav = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/shots")
        .join(name);
    std::fs::create_dir_all(wav.parent().expect("a parent")).expect("the shots directory");
    let mut audio = oag_sound::Audio::open(
        &oag_sound::settings::Settings::default(),
        Some(wav.clone()),
        None,
        oag_audio::MIN_BUFFER,
        false,
    );
    let mut peak_voices = 0;
    let mut in_range_ticks = 0;
    let mut in_range = Vec::new();
    for tick in 0..60 * 40 {
        race.tick(&PlayerInputs::none());
        oag_game::sound::race_tick(&mut audio, &mut race);
        audio.tick();
        peak_voices = peak_voices.max(audio.ambient_voices());
        in_range.push(emitters.in_range(&listener_of(&race)) > 0);
        in_range_ticks += usize::from(in_range[tick]);
    }
    let clipped = audio.output().with_mixer(|mixer| mixer.clipped());
    audio.finish().expect("writing the dump");
    let file = std::fs::read(&wav).expect("the dump");
    let pcm = file[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c))
        .collect();
    Render {
        pcm,
        peak_voices,
        clipped,
        in_range_ticks,
        in_range,
        wav,
    }
}

/// The same lap with and without the circuit's emitters: the ambience is on the
/// same bus as the engine, so it cannot be separated at the output, but the
/// difference of two renders of one deterministic lap is exactly what the
/// emitters add. Where none is in range the two are identical.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_headless_lap_of_altima_hears_its_ambience_where_an_emitter_is_in_range() {
    let Some(image) = oag_testdata::exact(IMAGE) else {
        return;
    };
    let with = render(&image, "altima-ambience.wav", true);
    let without = render(&image, "altima-no-emitters.wav", false);
    assert_eq!(
        without.peak_voices, 0,
        "the control lap opened an ambient voice"
    );
    assert!(with.in_range_ticks > 0, "no emitter was ever in range");
    assert!(
        with.peak_voices > 0,
        "an emitter was in range and no voice opened"
    );
    assert_eq!(with.pcm.len(), without.pcm.len());
    // 48 kHz stereo at 60 ticks a second is 1,600 samples a tick. A tick with no
    // emitter in range now or in the ten before it renders the same in both laps,
    // which is what makes the other ticks' difference the emitters'. "The same"
    // is within one step of the 16-bit dump: the mixer sums its voices in slot
    // order, the ambient voices move which slot another cue takes, and the `f32`
    // sum then rounds differently.
    let tick = |r: &Render, t: usize| r.pcm[t * 1600..(t + 1) * 1600].to_vec();
    let (mut quiet, mut heard, mut differing) = (0, 0, 0);
    for t in 0..with.in_range.len() {
        let near = with.in_range[t.saturating_sub(10)..=t].iter().any(|&r| r);
        if near {
            heard += 1;
            differing += usize::from(tick(&with, t) != tick(&without, t));
        } else {
            quiet += 1;
            let apart = tick(&with, t)
                .iter()
                .zip(tick(&without, t))
                .map(|(&a, b)| i32::from(a).abs_diff(i32::from(b)))
                .max()
                .unwrap_or(0);
            assert!(
                apart <= 1,
                "tick {t}: no emitter in range and the laps differ by {apart}"
            );
        }
    }
    let loudest = with
        .pcm
        .iter()
        .zip(&without.pcm)
        .map(|(a, b)| i32::from(*a).abs_diff(i32::from(*b)))
        .max()
        .unwrap_or(0);
    println!(
        "{} - {} samples, {} ambient voice(s) at most, {quiet} tick(s) with none in range \
         (the same in both laps), {heard} near one, of which {differing} differ, by up to {loudest}; \
         clipped {} sample(s) with the emitters, {} without",
        with.wav.display(),
        with.pcm.len(),
        with.peak_voices,
        with.clipped,
        without.clipped,
    );
    assert!(
        differing > 0 && loudest > 0,
        "the emitters added nothing audible"
    );
    assert!(
        quiet > 0,
        "an emitter was in range for the whole lap, so nothing was compared"
    );
}

/// `(circuit, emitters, resolved, directory its bank is read from)` for the
/// twelve downloadable circuits. The `resolved` column rose on 2026-11-02 when
/// the hashed lookup began returning the record's cue instead of its hash
/// bucket (`docs/formats/2048-audio.md`): the old counts were emitters whose
/// bucket happened to hold a sound.
///
/// The executable's loader (`FUN_8121b688`, `docs/formats/2048-audio.md`)
/// formats `data/audio/sound/%s` and, if that file does not exist,
/// `data/audio/DLC1/%s`: the copies shipped beside these circuits' `track.vex`
/// are never read. Four of the twelve (`Vineta_K`, `Anulpha_Pass`,
/// `Chenghou_Project`, `Moa_Therma`) have their bank under `sound`, so the
/// base copy wins; the other eight read `DLC1`. Their emitters come from the
/// package's `.vex` (`oag_title::AddOn::shadows_base`); the base's `Vineta_K` holds 48
/// that spell the Pulse-era labels `VINETTA` and `GENTRAK` and resolve none.
const DLC: [(&str, usize, usize, &str); 12] = [
    ("Metropia", 13, 13, "DLC1"),
    ("Sebenco_Climb", 37, 37, "DLC1"),
    ("Sol_2", 20, 20, "DLC1"),
    ("Ubermall", 131, 29, "DLC1"),
    ("amphiseum", 25, 25, "DLC1"),
    ("modesto_heights", 23, 23, "DLC1"),
    ("talons_junction", 57, 57, "DLC1"),
    ("tech_de_ra", 32, 29, "DLC1"),
    ("Vineta_K", 7, 7, "sound"),
    ("Anulpha_Pass", 52, 45, "sound"),
    ("Chenghou_Project", 13, 13, "sound"),
    ("Moa_Therma", 17, 10, "sound"),
];

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_downloadable_circuits_read_sound_first_then_dlc1_never_beside_the_track() {
    for (circuit, total, resolved, directory) in DLC {
        let Some(loaded) = load(&format!(r"DLC1\environments\{circuit}")) else {
            return;
        };
        let playing = loaded
            .omni
            .iter()
            .chain(&loaded.directional)
            .filter(|n| n.sound.is_some())
            .count();
        assert_eq!(
            (loaded.omni.len() + loaded.directional.len(), playing),
            (total, resolved),
            "{circuit}"
        );
        assert!(
            loaded
                .report
                .iter()
                .any(|l| l.contains(&format!(r"circuit Data\audio\{directory}\env"))),
            "{circuit}: its bank was not read from data/audio/{directory}"
        );
        assert!(
            !loaded.report.iter().any(|l| l.contains(r"\environments\")
                && l.contains("circuit ")
                && l.contains(".bnk")),
            "{circuit}: a bank was read beside the track, which the original never does"
        );
    }
}

/// A 2048 craft at cruise is heard because of its engine gearbox
/// (`docs/formats/2048-xfx.md`, "The gearbox"): the crossfade's layers fade to
/// nothing by about 150 on the speed field, and with no music and no ambience
/// the seconds after that hold next to nothing else.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_2048_craft_at_cruise_is_heard_through_the_gearbox() {
    let Some(image) = oag_testdata::exact(IMAGE) else {
        return;
    };
    let mut loaded = race::load(&race::Options {
        source: image.display().to_string(),
        track: Some(track(r"environments\altima")),
        mode: oag_race::Mode::TimeTrial,
        ..race::Options::default()
    })
    .expect("loading the race");
    loaded.view.track_emitters = TrackEmitters::default();
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    let scratch = oag_testdata::scratch::dir("gearbox-2048");
    let wav = scratch.path().join("cruise.wav");
    let mut audio = oag_sound::Audio::open(
        &oag_sound::settings::Settings {
            music_volume: oag_sound::Volume::OFFERED[0],
            ..Default::default()
        },
        Some(wav.clone()),
        None,
        oag_audio::MIN_BUFFER,
        false,
    );
    // Eighteen seconds of racing: the countdown, then the climb to cruise.
    const TICKS: usize = 18 * 60;
    for _ in 0..TICKS {
        race.tick(&PlayerInputs::none());
        oag_game::sound::race_tick(&mut audio, &mut race);
        audio.tick();
    }
    audio.finish().expect("writing the dump");
    let file = std::fs::read(&wav).expect("the dump");
    let pcm: Vec<f32> = file[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
        .collect();
    // 48 kHz stereo: 96,000 samples a second.
    let window = &pcm[10 * 96_000..17 * 96_000];
    let rms = (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt();
    println!("seconds 10 to 17: rms {rms:.4}");
    assert!(rms > 0.04, "the craft at cruise is silent: rms {rms}");
}

/// 2048's engine reads the craft's steer lean and the race's speed class
/// (`docs/formats/2048-xfx.md`, "The per-tick law"): both reach the sound frame, and Zone,
/// whose events author no class, gives none.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_2048_race_hands_its_lean_and_class_to_the_sound() {
    let Some(image) = oag_testdata::exact(IMAGE) else {
        return;
    };
    for (mode, class) in [
        (oag_race::Mode::TimeTrial, Some(SpeedClass::RAPIER)),
        (oag_race::Mode::Zone, None),
    ] {
        let loaded = race::load(&race::Options {
            source: image.display().to_string(),
            track: Some(track(r"environments\altima")),
            class: "RAPIER".into(),
            mode,
            ..race::Options::default()
        })
        .expect("loading the race");
        let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
        let turn = PlayerInputs::single(oag_gameplay::InputSnapshot {
            stick_x: 1.0,
            ..Default::default()
        });
        for _ in 0..60 {
            race.tick(&turn);
        }
        let slot = race.core.player_slot();
        let lean = race.core.sim.world.ships[slot].physics.steer_lean_follower;
        let frame = oag_game::sound::frame_of(&race, vec![], vec![], vec![], vec![]);
        assert!(frame.leans[slot] > 0.5, "{mode:?}: {}", frame.leans[slot]);
        assert_eq!(frame.leans[slot], lean, "{mode:?}");
        assert_eq!(frame.speed_class, class, "{mode:?}");
    }
}

/// `ticks` of one race on the autopilot, played into one sound engine per `edits`, each of which
/// changes the frame it is handed. `None` without the disc.
fn engine_dumps<const N: usize>(
    label: &str,
    ticks: usize,
    edits: [fn(&mut oag_sound::sfx::RaceFrame); N],
) -> Option<[Vec<u8>; N]> {
    let image = oag_testdata::exact(IMAGE)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        track: Some(track(r"environments\altima")),
        class: "FLASH".into(),
        mode: oag_race::Mode::TimeTrial,
        ..race::Options::default()
    })
    .expect("loading the race");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    race.core.sim.set_autopilot(true);
    let scratch = oag_testdata::scratch::dir(label);
    let mut index = 0;
    let mut engines = edits.map(|edit| {
        let wav = scratch.path().join(index.to_string()).with_extension("wav");
        index += 1;
        let audio = oag_sound::Audio::open(
            &oag_sound::settings::Settings {
                music_volume: oag_sound::Volume::OFFERED[0],
                ..Default::default()
            },
            Some(wav.clone()),
            None,
            oag_audio::MIN_BUFFER,
            false,
        );
        (edit, wav, audio)
    });
    for _ in 0..ticks {
        race.tick(&PlayerInputs::none());
        for (edit, _, audio) in &mut engines {
            let mut frame = oag_game::sound::frame_of(&race, vec![], vec![], vec![], vec![]);
            edit(&mut frame);
            audio.race_tick(frame);
            audio.tick();
        }
    }
    Some(engines.map(|(_, wav, audio)| {
        audio.finish().expect("writing the dump");
        let wav = std::fs::read(&wav).expect("the dump");
        assert!(wav.len() > ticks * 3_000, "a short dump: {}", wav.len());
        wav
    }))
}

/// The voices follow what the frame carries: one race played into three sound engines, one of
/// them told of no lean and one of another class, gives three different dumps.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_2048_engine_sounds_by_its_lean_and_its_class() {
    let Some([raced, level, phantom]) = engine_dumps(
        "lean-2048",
        12 * 60,
        [
            |_| {},
            |frame| frame.leans = Default::default(),
            |frame| frame.speed_class = Some(SpeedClass::PHANTOM),
        ],
    ) else {
        return;
    };
    assert!(raced != level, "the lean changed nothing");
    // At race speed the crossfade is past its last layer, so the last two seconds carry the
    // lean through the gearbox alone.
    let tail = |wav: &[u8]| wav[wav.len() - 2 * 192_000..].to_vec();
    assert!(
        tail(&raced) != tail(&level),
        "the lean changed nothing in the gearbox"
    );
    assert!(raced != phantom, "the class changed nothing");
}

/// On the grid the gearbox is silent, so a lean can only reach the crossfade.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_2048_crossfade_on_the_grid_sounds_by_the_lean() {
    let Some([level, leaning]) = engine_dumps(
        "grid-lean-2048",
        90,
        [
            |frame| frame.leans = Default::default(),
            |frame| frame.leans = [0.7; oag_gameplay::MAX_SHIPS],
        ],
    ) else {
        return;
    };
    assert!(
        level != leaning,
        "the lean changed nothing in the crossfade"
    );
}
