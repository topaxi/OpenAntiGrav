//! 2048's weapon cues play from its own `Weapons_NGP.bnk` by its own names, the gift Cannon's
//! included (`docs/formats/2048-audio.md`, "Weapon cues").
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package. Pointing the
//! table's bank back at `weapons.bnk` (HD's, a stand-in) turns the first test red.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_gameplay::input::{Button, Input};
use oag_sound::sfx::{BankName, CueTables};
use oag_title::HashedCue;

const SOURCE: &str = "data/extracted/vita/PCSF00007";
const NGP: &str = r"Data\audio\sound\Weapons_NGP.bnk";

/// Cues of the weapons bank this lane leaves alone: the craft-death and explosion cues (their
/// triggers are another lane's), Detonator's mine and bomb blasts and the pad pickup.
const NOT_THIS_LANE: [Cue; 9] = [
    Cue::MineExplosion,
    Cue::BombExplosion,
    Cue::WeaponPickup,
    Cue::ShipExplosionPlayer,
    Cue::ShipExplosion,
    Cue::ShipDestroyed,
    Cue::ShipDestroyedStop,
    Cue::ShipOnFire,
    Cue::ShipOnFireStop,
];

fn load(team: Option<&str>) -> Option<oag_raceplay::Loaded> {
    let source = oag_testdata::exact(SOURCE)?;
    Some(
        oag_raceplay::load(&oag_raceplay::Options {
            source: source.display().to_string(),
            class: "VENOM".to_string(),
            team: team.map(str::to_string),
            seed: Some(1),
            mode: oag_race::Mode::SingleRace,
            ..oag_raceplay::Options::default()
        })
        .expect("loading the race"),
    )
}

/// Every weapon cue of this port, as the weapons bank holds it plus the lock-on in the HUD bank.
fn weapon_cues() -> Vec<Cue> {
    let mut cues: Vec<Cue> = Cue::ALL
        .into_iter()
        .filter(|cue| cue.bank() == BankName::Weapons || *cue == Cue::LockOn)
        .chain([Cue::PadRefused, Cue::CannonHeavy])
        .filter(|cue| !NOT_THIS_LANE.contains(cue))
        .collect();
    cues.dedup();
    cues
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn every_weapon_cue_plays_from_the_ngp_bank_or_is_named_silent() {
    let Some(loaded) = load(None) else {
        return;
    };
    let table = oag_2048::race::SOUND_BANKS
        .hashed_cues
        .expect("2048 names its weapon cue table");
    assert_eq!(table.bank, NGP);
    let (mut plays, mut silent) = (0, 0);
    for cue in weapon_cues() {
        let row = table.get(cue.name());
        let loaded_cue = loaded.view.sounds.voices_available(cue);
        let wave = "sfx: ";
        match row {
            Some(HashedCue::Plays(name)) => {
                plays += 1;
                assert!(loaded_cue, "{} ({name}) did not load", cue.name());
                let line = loaded
                    .report
                    .iter()
                    .find(|l| l.starts_with(&format!("{wave}{name} -> ")))
                    .unwrap_or_else(|| panic!("no load line for {name}"));
                assert!(line.contains(&format!("from {NGP}")), "{line}");
            }
            Some(HashedCue::Unplayed { .. }) => {
                silent += 1;
                assert!(!loaded_cue, "{} is listed silent but plays", cue.name());
                assert!(
                    loaded
                        .report
                        .iter()
                        .any(|l| l.starts_with(&format!("sfx: {} not played: ", cue.name()))),
                    "{} is silent without a report line",
                    cue.name()
                );
            }
            None => panic!("{} is a weapon cue the table does not list", cue.name()),
        }
    }
    // Before: none of these loaded (every cue read HD's `weapons.bnk` by spelled name).
    assert_eq!((plays, silent), (29, 6), "the table moved");
    assert!(
        !loaded.report.iter().any(|l| l.contains("is a row of")),
        "a row names no cue"
    );
    assert!(
        !loaded
            .report
            .iter()
            .any(|l| l.contains("weapons.bnk") && l.contains("->")),
        "a cue still loads from HD's weapons.bnk"
    );
}

/// The 16-bit waveforms of 2048's banks are little-endian: read in HD's order they are white
/// noise, whose mean step is about 1.4 times its RMS against about 0.3 for a recorded sound
/// (`docs/formats/2048-audio.md`, "16-bit PCM waveforms").
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn every_16_bit_waveform_of_the_race_banks_decodes_to_a_sound_not_noise() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    let mut archives = oag_2048::open(&source.display().to_string()).expect("open");
    let mut checked = 0;
    for entry in [
        NGP,
        r"Data\audio\sound\speech.bnk",
        r"Data\audio\sound\shipHD.bnk",
    ] {
        let blob = archives.read_name(entry).expect("the bank reads");
        let bank = oag_formats::sblk::Bank::parse(&blob).expect("the bank parses");
        for sound in bank.sounds() {
            if sound.is_adpcm() {
                continue;
            }
            let data = bank.waveform(&sound).expect("the span is in the bank");
            let pcm = oag_formats::sblk::decode_pcm16(data, sound.order);
            let samples: Vec<f64> = pcm.iter().map(|&s| f64::from(s)).collect();
            let rms = (samples.iter().map(|s| s * s).sum::<f64>() / samples.len() as f64).sqrt();
            if rms == 0.0 {
                continue;
            }
            let step = samples.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>()
                / (samples.len() - 1) as f64;
            checked += 1;
            assert!(
                step / rms < 0.9,
                "{entry} command {}: roughness {:.2} at RMS {rms:.0}",
                sound.command,
                step / rms
            );
        }
    }
    assert!(checked >= 20, "only {checked} 16-bit spans checked");
}

/// The Missile's lists key two voices together on the branch a zero cue variable picks, and
/// the lock tone runs as its list (`docs/formats/2048-audio.md`, "The Missile's two voices").
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_missile_plays_both_voices_of_its_list_and_the_lock_tone_runs_as_one() {
    let Some(loaded) = load(None) else {
        return;
    };
    let sounds = &loaded.view.sounds;
    let mut rng = oag_core::Rng::new(1);
    for (cue, looping) in [(Cue::Missile, false), (Cue::MissileTravel, true)] {
        let voices = sounds.voices(cue, &mut rng).expect("loaded");
        assert_eq!(voices.len(), 2, "{cue:?}");
        assert!(voices.iter().all(|v| v.looping == looping), "{cue:?}");
    }
    assert_eq!(
        sounds
            .held_voices(Cue::MissileTravel, &mut rng)
            .map(|v| v.len()),
        Some(2),
        "the travel loop holds both"
    );
    // The pair is authored at 90 and 270 degrees and turns with its emitter: wherever that
    // is, one voice mirrors the other.
    let pair = sounds.voices(Cue::Missile, &mut rng).expect("loaded");
    for emitter in [-0.3, 0.0, 0.3] {
        let at = oag_sound::sfx::VoicePlace {
            pan: Some(emitter),
            ..oag_sound::sfx::VoicePlace::DRY
        };
        let ears = |voice: usize| {
            let mut mixer = oag_audio::Mixer::new(48_000);
            oag_sound::sfx::start_voices(&mut mixer, &pair[voice..=voice], oag_audio::Bus::Sfx, at);
            let mut out = vec![0.0f32; 48_000];
            mixer.render(&mut out);
            let ear = |side: usize| {
                out.iter()
                    .skip(side)
                    .step_by(2)
                    .map(|s| s * s)
                    .sum::<f32>()
                    .sqrt()
            };
            (ear(0), ear(1))
        };
        let (first, second) = (ears(0), ears(1));
        let share = |(left, right): (f32, f32)| left / (left + right);
        assert!(
            (share(first) + share(second) - 1.0).abs() < 0.01,
            "emitter {emitter}: {first:?} against {second:?}"
        );
    }
    let program = sounds.program(Cue::LockOn).expect("the lock list runs");
    // Seek for two seconds, then lock for two: beeps of 30 ticks on the 240 Hz tick, 80
    // apart seeking and 45 apart locked, never more than the pair sounding.
    let mut mixer = oag_audio::Mixer::new(48_000);
    let at = oag_sound::sfx::VoicePlace::DRY;
    let mut playing =
        oag_sound::sfx::Playing::open(program, &mut mixer, oag_audio::Bus::Sfx, at, &mut rng);
    let mut run =
        |playing: &mut oag_sound::sfx::Playing, locked: i8, mixer: &mut oag_audio::Mixer| {
            playing.set_parameter(0, locked);
            let before = playing.keyed();
            let mut most = 0;
            for _ in 0..120 {
                playing.advance(1.0 / 60.0, mixer, oag_audio::Bus::Sfx, at, &mut rng);
                most = most.max(mixer.active_voices());
            }
            (playing.keyed() - before, most)
        };
    let (seek, seek_most) = run(&mut playing, 0, &mut mixer);
    let (lock, lock_most) = run(&mut playing, 1, &mut mixer);
    assert_eq!((seek_most, lock_most), (2, 2), "one beep's pair at a time");
    // 480 ticks each: 480 / 80 = 6 beeps seeking, 480 / 45 = 10.7 locked, two key-ons apiece.
    assert!((10..=14).contains(&seek), "seeking keyed {seek}");
    assert!((19..=23).contains(&lock), "locked keyed {lock}");
    playing.stop(&mut mixer);
    assert_eq!(mixer.active_voices(), 0);
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_gift_cannon_fires_the_heavy_shot() {
    let Some(loaded) = load(Some(r"Qirex2048\4")) else {
        return;
    };
    assert!(loaded.view.sounds.voices_available(Cue::CannonHeavy));
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut pad = Input::new();
    let mut raised = Vec::new();
    for tick in 0..oag_race::COUNTDOWN_TICKS + 60 * 12 {
        let mask = if tick > oag_race::COUNTDOWN_TICKS + 60 * 7 {
            Button::Square.bit()
        } else {
            0
        };
        pad.begin_frame(mask);
        race.tick(&PlayerInputs::single(oag_gameplay::InputSnapshot {
            buttons: pad,
            ..oag_gameplay::InputSnapshot::new()
        }));
        raised.extend(
            race.core
                .sim
                .drain_cues()
                .into_iter()
                .filter(|e| e.slot == 0),
        );
    }
    let heavy = raised.iter().filter(|e| e.cue == Cue::CannonHeavy).count();
    let plain = raised.iter().filter(|e| e.cue == Cue::Cannon).count();
    assert!(heavy > 0, "the gift Cannon never fired");
    assert_eq!(plain, 0, "a gifted round played the plain shot");
}

/// The `(frames, rate)` of every waveform the cue `name` of `bank` and its children bind.
fn tree_waveforms(
    bank: &oag_formats::sblk::Bank,
    name: &str,
) -> std::collections::BTreeSet<(usize, u32)> {
    use oag_formats::sblk;
    let cue = bank
        .cue_named_or_hashed(name)
        .expect("the cue is in the bank");
    bank.cue_tree_sounds(&cue)
        .iter()
        .map(|sound| {
            let data = bank.waveform(sound).expect("the waveform is in the bank");
            let pcm = if sound.is_adpcm() {
                sblk::decode_adpcm(sblk::adpcm_played(data))
            } else {
                sblk::decode_pcm16(data, sound.order)
            };
            (pcm.len(), sound.sample_rate())
        })
        .collect()
}

/// 2048's contact cues pick the child their severity and surface select, as HD's do
/// (`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`, "Lineage"): `FUN_811c5c3a` hands
/// `.COLLISIONS` `[severity, other == 0, perspective]`, and the cue's guards read them as the
/// handler's parameters. A light scrape plays a small child and a hard wall hit a large one.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_2048_contact_plays_the_child_its_severity_and_surface_select() {
    let Some(loaded) = load(None) else {
        return;
    };
    let source = oag_testdata::exact(SOURCE).expect("the package is there");
    let mut archives = oag_2048::open(&source.display().to_string()).expect("open");
    let blob = archives
        .read_name(r"Data\audio\sound\shipHD.bnk")
        .expect("the ship bank reads");
    let ship = oag_formats::sblk::Bank::parse(&blob).expect("the bank parses");
    assert!(
        matches!(
            oag_2048::TITLE.contact_cues,
            oag_title::contact_cue::ContactCues::Impulse(_)
        ),
        "2048 decides a contact from its impulse"
    );

    let plays = |cue: Cue, variables: [i8; 4]| {
        let mut rng = oag_core::Rng::new(21);
        let mut heard = std::collections::BTreeSet::new();
        for _ in 0..40 {
            let started = loaded
                .view
                .sounds
                .contact_voices(cue, variables, &mut rng)
                .unwrap_or_else(|| panic!("{} at {variables:?} built no timeline", cue.name()));
            assert!(!started.is_empty(), "{} plays no voice", cue.name());
            heard.extend(
                started
                    .iter()
                    .map(|v| (v.sound.frames(), v.sound.sample_rate())),
            );
        }
        heard
    };
    // The child the bank authors for each block, ship against wall (M, L, L and S, M, L).
    for (variables, child) in [
        ([0, 0, 1, 0], "c_CShipShipM"),
        ([1, 0, 2, 0], "c_CShipShipL"),
        ([2, 0, 1, 0], "c_CShipShipL"),
        ([0, 1, 1, 0], "c_CShipWallS"),
        ([1, 1, 2, 0], "c_CShipWallM"),
        ([2, 1, 1, 0], "c_CShipWallL"),
    ] {
        let heard = plays(Cue::Collision, variables);
        let authored = tree_waveforms(&ship, child);
        assert!(
            heard.is_subset(&authored),
            "{variables:?} plays waveforms outside {child}: {heard:?}"
        );
    }
    // The wall's small and large children share waveform data and differ in the layers they
    // stack: three voices against six.
    let voices = |variables| {
        loaded
            .view
            .sounds
            .contact_voices(Cue::Collision, variables, &mut oag_core::Rng::new(3))
            .expect("the block builds")
            .len()
    };
    assert_eq!(
        (voices([0, 1, 1, 0]), voices([2, 1, 1, 0])),
        (3, 6),
        "a scrape and a hard wall hit sound alike"
    );
    // The shield's twin and the grind pair build every block as well.
    for (cue, severity) in [
        (Cue::CollisionShield, 2),
        (Cue::Grind, 0),
        (Cue::GrindShield, 1),
    ] {
        assert!(
            loaded
                .view
                .sounds
                .contact_voices(
                    cue,
                    [
                        severity,
                        1,
                        i8::from(cue != Cue::Grind && cue != Cue::GrindShield),
                        0
                    ],
                    &mut oag_core::Rng::new(1)
                )
                .is_some(),
            "{} builds no block",
            cue.name()
        );
    }
}
