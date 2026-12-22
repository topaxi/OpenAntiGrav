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

/// Cues of the weapons bank this table leaves alone: Detonator's mine and bomb blasts and the
/// pad pickup.
const NOT_THIS_LANE: [Cue; 3] = [Cue::MineExplosion, Cue::BombExplosion, Cue::WeaponPickup];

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
        .chain(Cue::HD_DESTROYED)
        .filter(|cue| !NOT_THIS_LANE.contains(cue))
        .collect();
    cues.dedup();
    cues
}

/// What a race plays and has no authored range keeps the radius of the other titles
/// (`docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md`).
fn only_the_cues_posted_without_an_emitter_have_no_range(sounds: &oag_sound::sfx::Banks) {
    let unranged: Vec<Cue> = (Cue::ALL.into_iter())
        .chain(Cue::HD_CONTACT)
        .chain(Cue::HD_DESTROYED)
        .chain(Cue::DETONATOR)
        .filter(|&cue| sounds.voices_available(cue) && sounds.range(cue).is_none())
        .collect();
    // The player's blast and the pad sounds are posted to the manager, with no emitter.
    assert_eq!(
        unranged,
        [
            Cue::SpeedupPad,
            Cue::Absorb,
            Cue::LockOn,
            Cue::ShipExplosionPlayer
        ]
    );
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
    assert_eq!((plays, silent), (34, 5), "the table moved");
    only_the_cues_posted_without_an_emitter_have_no_range(&loaded.view.sounds);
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

/// A speed pad posts `Pad_General` and the player's `Pad_<team>` (none for AG Systems, whose
/// cue no bank holds), a Zone race `ZONE_Pads` alone, and a weapon pad `ActivateWPad` with its
/// class's `WPickup_<n>` (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`).
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_pads_post_the_general_cue_the_teams_layer_and_the_weapon_pad_pair() {
    let Some(loaded) = load(Some(r"Auricom2048\4")) else {
        return;
    };
    let sounds = &loaded.view.sounds;
    let line = |name: &str| {
        loaded
            .report
            .iter()
            .find(|l| l.starts_with(&format!("sfx: {name} -> ")))
            .unwrap_or_else(|| panic!("no load line for {name}: {:#?}", loaded.report))
            .clone()
    };
    assert!(line("Pad_General").contains(NGP));
    assert!(line("Pad_Auricom").contains("Ship_NGP.bnk"));
    for (cue, name) in [
        (Cue::WeaponPadActivate, "ActivateWPad"),
        (Cue::WeaponPadOffensive, "WPickup_1"),
        (Cue::WeaponPadDefensive, "WPickup_2"),
    ] {
        assert!(sounds.voices_available(cue), "{name}");
        assert!(line(name).contains(NGP));
    }
    for cue in [Cue::SpeedupPad, Cue::SpeedupPadTeam, Cue::WeaponPadActivate] {
        assert!(sounds.voices_available(cue), "{cue:?}");
        assert_eq!(sounds.range(cue), None, "{cue:?} is posted to the manager");
    }

    let Some(ag) = load(Some(r"AG_Systems2048\1")) else {
        return;
    };
    assert!(ag.view.sounds.voices_available(Cue::SpeedupPad));
    assert!(!ag.view.sounds.voices_available(Cue::SpeedupPadTeam));

    let source = oag_testdata::exact(SOURCE).expect("found above");
    let zone = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(r"Auricom2048\4".to_string()),
        seed: Some(1),
        mode: oag_race::Mode::Zone,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the Zone race");
    assert!(
        zone.report
            .iter()
            .any(|l| l.starts_with("sfx: ZONE_Pads -> ") && l.contains("Ship_NGP_Zone.bnk")),
        "{:#?}",
        zone.report
    );
    assert!(!zone.view.sounds.voices_available(Cue::SpeedupPadTeam));
    // `ZONE_Pads` keys two waveforms at once, so both play, one to each side.
    assert_eq!(angles(&zone, Cue::SpeedupPad), [90, 270]);
    // The event race's `Pad_General` and team layer are the same shape.
    assert_eq!(angles(&loaded, Cue::SpeedupPad), [90, 270]);
    assert_eq!(angles(&loaded, Cue::SpeedupPadTeam), [90, 270]);
    // The stage wave's and pulse's cues, each a pair keyed together at 90 and 270 degrees.
    let mut rng = oag_core::Rng::new(1);
    for (cue, name) in [(Cue::ZoneWave, "ZONE_Wave"), (Cue::ZonePulse, "ZONE_Pulse")] {
        assert!(
            zone.report
                .iter()
                .any(|l| l.starts_with(&format!("sfx: {name} -> "))
                    && l.contains("Ship_NGP_Zone.bnk")),
            "{:#?}",
            zone.report
        );
        let voices = zone.view.sounds.voices(cue, &mut rng).expect(name);
        let angles: Vec<i32> = voices.iter().map(|v| v.angle).collect();
        assert_eq!(angles, [90, 270], "{name}");
        assert!(voices.iter().all(|v| !v.looping), "{name} is one-shot");
        // The bank's flags: the wave allows two copies and cuts the quietest, the pulse none.
        let limited = |v: &oag_sound::sfx::CueVoice| {
            format!("{:?}", v.limits).contains("copies: 2, cut_quietest: true")
        };
        match cue {
            Cue::ZoneWave => assert!(voices.iter().all(limited), "{name}"),
            _ => assert!(voices.iter().all(|v| v.limits.is_empty()), "{name}"),
        }
    }
}

/// A pad's grant is named by the announcer in the player's team's voice: every `NGP_PICKUP_*`
/// line of `Speech_NGP.bnk` resolves to its team's streamed file and decodes
/// (`docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md`).
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn every_pickup_line_plays_the_players_teams_streamed_voice() {
    let Some(loaded) = load(Some(r"Auricom2048\4")) else {
        return;
    };
    let mut rng = oag_core::Rng::new(1);
    for voice in oag_gameplay::cue::PickupVoice::ALL {
        let cue = Cue::PickupVoice(voice);
        let voices = loaded
            .view
            .sounds
            .voices(cue, &mut rng)
            .unwrap_or_else(|| panic!("{voice:?} did not load: {:#?}", loaded.report));
        assert_eq!(voices.len(), 1, "{voice:?}");
        assert!(voices[0].sound.seconds() > 0.3, "{voice:?} is not a line");
    }
    let rockets = loaded
        .report
        .iter()
        .find(|l| l.starts_with("sfx: NGP_PICKUP_Rockets -> "))
        .expect("a load line");
    assert!(
        rockets.contains(r"english\WOVO_MR_01_01_AU.at9"),
        "{rockets}"
    );
    for cue in [Cue::PassVoice, Cue::ElitePassVoice] {
        assert!(loaded.view.sounds.voices_available(cue), "{cue:?}");
    }

    // The player's language picks the folder.
    let source = oag_testdata::exact(SOURCE).expect("found above");
    let german = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(r"Auricom2048\4".to_string()),
        language: Some("German".to_string()),
        seed: Some(1),
        mode: oag_race::Mode::SingleRace,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    assert!(
        german
            .report
            .iter()
            .any(|l| l.starts_with("sfx: RACE_Elite_pass -> ") && l.contains(r"german\WOVO_PR_53")),
        "{:#?}",
        german.report
    );
}

/// A Zone event's verdict comes out of `speech_zone_NGP.bnk`, the speech slot the original fills
/// for it (`pickup-voice.md`, "Who posts what"); an event race's stays in `Speech_NGP.bnk`.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_zone_events_verdict_is_read_from_the_zone_speech_bank() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    for (mode, bank) in [
        (oag_race::Mode::Zone, "speech_zone_NGP.bnk"),
        (oag_race::Mode::SingleRace, "Speech_NGP.bnk"),
    ] {
        let loaded = oag_raceplay::load(&oag_raceplay::Options {
            source: source.display().to_string(),
            class: "VENOM".to_string(),
            seed: Some(1),
            mode,
            ..oag_raceplay::Options::default()
        })
        .expect("loading the race");
        for (name, cue) in [
            ("RACE_Pass", Cue::PassVoice),
            ("RACE_Elite_pass", Cue::ElitePassVoice),
        ] {
            let prefix = format!("sfx: {name} -> ");
            let lines: Vec<&String> = loaded
                .report
                .iter()
                .filter(|line| line.starts_with(&prefix))
                .collect();
            assert_eq!(lines.len(), 1, "{mode:?} {name}: {lines:?}");
            assert!(
                lines[0].contains(&format!(r"from Data\audio\sound\{bank} (english\")),
                "{mode:?}: {}",
                lines[0]
            );
            assert!(loaded.view.sounds.voices_available(cue), "{mode:?} {cue:?}");
        }
    }
}

/// One completed barrel roll raises `Cue::Turbo` once, on the landing, and it plays
/// `NGP_Turbo`'s one pair (`pad-sounds.md`, "Zone's Turbo posts").
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn one_barrel_roll_raises_one_turbo() {
    let Some(loaded) = load(None) else {
        return;
    };
    let mut rng = oag_core::Rng::new(1);
    let voices = loaded
        .view
        .sounds
        .voices_for(Cue::Turbo, true, &mut rng)
        .expect("loaded");
    for voice in &voices {
        eprintln!(
            "NGP_Turbo voice: {:.3}s delay {:.3}s angle {} looping {}",
            voice.sound.seconds(),
            voice.delay,
            voice.angle,
            voice.looping
        );
    }
    assert_eq!(voices.len(), 2);
    assert!(voices.iter().all(|v| !v.looping && v.delay == 0.0));
    let mut race = oag_raceplay::Race::start(
        loaded.setup.clone(),
        loaded.view.clone(),
        loaded.modules.clone(),
    );
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
    }
    drop(race.core.sim.drain_cues());
    let physics = &mut race.core.sim.world.ships[0].physics;
    physics.body.position.y += 15.0;
    physics.roll_armed = true;
    physics.roll_target = 1.0;
    physics.roll_phase = 1.0;
    let mut turbos = 0;
    let mut armed = 0;
    let mut before = 0.0_f32;
    for _ in 0..600 {
        race.tick(&PlayerInputs::none());
        let now = race.core.sim.world.ships[0].physics.roll_payout_timer;
        armed += usize::from(now > before);
        before = now;
        turbos += race
            .core
            .sim
            .drain_cues()
            .into_iter()
            .filter(|event| event.cue == Cue::Turbo && event.slot == 0)
            .count();
    }
    assert_eq!((armed, turbos), (1, 1));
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
/// `.COLLISIONS_1` `[severity, other == 0, perspective]`, and the cue's guards read them as the
/// handler's parameters. A light scrape plays a small take and a hard wall hit a large one.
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
    // The sound the bank authors for each block of `.COLLISIONS_1` (the event path's cue: its
    // `c_CShipShip_1` and `c_CShipWall_1` choose among the small, medium and large `c_CS_*`
    // takes by severity; a ship hit's large is the medium).
    for (variables, child) in [
        ([0, 0, 1, 0], "Collide_S_1"),
        ([0, 1, 2, 0], "Collide_S_1"),
        ([1, 0, 1, 0], "Collide_M_1"),
        ([1, 1, 2, 0], "Collide_M_1"),
        ([2, 0, 1, 0], "Collide_M_1"),
        ([2, 1, 1, 0], "Collide_L_1"),
    ] {
        let heard = plays(Cue::Collision, variables);
        let authored = tree_waveforms(&ship, child);
        assert!(
            !heard.is_empty() && heard.is_subset(&authored),
            "{variables:?} plays waveforms outside {child}: {heard:?}"
        );
    }
    let light = plays(Cue::Collision, [0, 1, 1, 0]);
    let hard = plays(Cue::Collision, [2, 1, 1, 0]);
    assert!(
        light.is_disjoint(&hard),
        "a scrape and a hard wall hit share a sound: {light:?} {hard:?}"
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

/// One voice of a play: its pan angle, whether it loops and its start delay in milliseconds.
type Shape = (i32, bool, i64);

/// Every voice a play of `cue` starts for one seat, sorted. Panics when two draws of the
/// cue's alternates key a different set of voices: the alternates of a list share one shape.
fn shape_of(sounds: &oag_sound::sfx::Banks, cue: Cue, player: bool) -> Vec<Shape> {
    let mut rng = oag_core::Rng::new(3);
    let mut seen: Option<Vec<Shape>> = None;
    for _ in 0..100 {
        let voices = sounds
            .voices_for(cue, player, &mut rng)
            .unwrap_or_else(|| panic!("{cue:?} did not load"));
        let mut shape: Vec<Shape> = voices
            .iter()
            .map(|v| (v.angle, v.looping, (v.delay * 1000.0).round() as i64))
            .collect();
        shape.sort_unstable();
        match &seen {
            Some(first) => assert_eq!(first, &shape, "{cue:?}: alternates differ in shape"),
            None => seen = Some(shape),
        }
    }
    seen.expect("a play")
}

/// What a list authors, per listener: another craft's (perspective 2) and the player's own.
/// The Missile's pair is the projectile's emitter, perspective 0 for everyone; the absorb is posted
/// with no emitter and no variables, so it too is perspective 0.
const WALKED: &[(Cue, &[Shape], &[Shape])] = &[
    (
        Cue::PadRefused,
        &[(90, false, 0), (270, false, 8)],
        &[(90, false, 0), (270, false, 8)],
    ),
    (
        Cue::Turbo,
        &[(0, false, 0)],
        &[(90, false, 0), (270, false, 0)],
    ),
    (
        Cue::Plasma,
        &[(90, false, 0), (270, false, 0)],
        &[(90, false, 0), (270, false, 0)],
    ),
    (
        Cue::PlasmaTravel,
        &[(0, true, 0), (0, true, 0)],
        &[(0, true, 0), (0, true, 0)],
    ),
    (
        Cue::Rocket,
        &[(90, false, 0), (270, false, 0)],
        &[(90, false, 0), (270, false, 0)],
    ),
    (
        Cue::RocketHitShip,
        &[
            (0, false, 0),
            (0, false, 208),
            (90, false, 0),
            (90, false, 0),
            (270, false, 0),
            (270, false, 0),
        ],
        &[
            (0, false, 0),
            (0, false, 208),
            (90, false, 0),
            (90, false, 0),
            (270, false, 0),
            (270, false, 0),
        ],
    ),
    (
        Cue::Missile,
        &[(90, false, 0), (270, false, 0)],
        &[(90, false, 0), (270, false, 0)],
    ),
    (
        Cue::MissileTravel,
        &[(90, true, 0), (270, true, 0)],
        &[(90, true, 0), (270, true, 0)],
    ),
    (
        Cue::Cannon,
        &[(0, false, 0)],
        &[(30, false, 0), (330, false, 42)],
    ),
    (
        Cue::CannonHeavy,
        &[(0, false, 0)],
        &[(30, false, 0), (330, false, 0)],
    ),
    (
        Cue::CannonHitWall,
        &[(0, false, 0), (0, false, 0)],
        &[(0, false, 0), (0, false, 0)],
    ),
    (Cue::QuakeLaunch, &[(0, false, 0); 3], &[(0, false, 0); 3]),
    (
        Cue::QuakeTravel,
        &[(90, true, 63), (270, true, 0)],
        &[(90, true, 63), (270, true, 0)],
    ),
    (
        Cue::LeachFail,
        &[
            (0, false, 0),
            (0, false, 0),
            (90, false, 0),
            (270, false, 0),
        ],
        &[
            (0, false, 0),
            (0, false, 0),
            (90, false, 0),
            (270, false, 0),
        ],
    ),
    (
        Cue::LeachEnergy,
        &[
            (0, false, 42),
            (30, false, 0),
            (90, false, 458),
            (90, false, 583),
            (270, false, 458),
            (270, false, 592),
            (330, false, 42),
        ],
        &[
            (0, false, 42),
            (30, false, 0),
            (90, false, 458),
            (90, false, 583),
            (270, false, 458),
            (270, false, 592),
            (330, false, 42),
        ],
    ),
    (
        Cue::Repulsor,
        &[
            (30, false, 0),
            (30, false, 63),
            (30, false, 125),
            (90, false, 813),
            (270, false, 875),
            (330, false, 63),
            (330, false, 125),
            (330, false, 188),
        ],
        &[
            (30, false, 0),
            (30, false, 63),
            (30, false, 125),
            (90, false, 813),
            (270, false, 875),
            (330, false, 63),
            (330, false, 125),
            (330, false, 188),
        ],
    ),
    (
        Cue::MineLaunch,
        &[
            (0, false, 0),
            (0, false, 0),
            (0, false, 0),
            (0, false, 0),
            (0, false, 0),
            (0, false, 83),
            (0, false, 396),
            (0, false, 396),
        ],
        &[
            (0, false, 0),
            (0, false, 83),
            (60, false, 0),
            (60, false, 0),
            (60, false, 396),
            (300, false, 0),
            (300, false, 0),
            (300, false, 396),
        ],
    ),
    (
        Cue::Absorb,
        &[
            (30, false, 0),
            (90, false, 8),
            (270, false, 17),
            (330, false, 8),
        ],
        &[
            (30, false, 0),
            (90, false, 8),
            (270, false, 17),
            (330, false, 8),
        ],
    ),
    (
        Cue::PlasmaHitShip,
        &[
            (0, false, 0),
            (0, false, 0),
            (90, false, 0),
            (90, false, 0),
            (270, false, 0),
            (270, false, 21),
        ],
        &[
            (0, false, 0),
            (0, false, 0),
            (90, false, 0),
            (90, false, 0),
            (270, false, 0),
            (270, false, 21),
        ],
    ),
    (
        Cue::RocketHitWall,
        &[
            (0, false, 0),
            (0, false, 0),
            (0, false, 0),
            (0, false, 0),
            (90, false, 0),
            (270, false, 21),
        ],
        &[
            (0, false, 0),
            (0, false, 0),
            (0, false, 0),
            (0, false, 0),
            (90, false, 0),
            (270, false, 21),
        ],
    ),
    (
        Cue::CannonHitShip,
        &[(0, false, 0), (0, false, 0)],
        &[(0, false, 0), (0, false, 0)],
    ),
    (Cue::QuakeHit, &[(0, false, 0)], &[(0, false, 0)]),
    (
        Cue::Leach,
        &[
            (0, false, 0),
            (20, false, 250),
            (90, false, 0),
            (90, false, 313),
            (270, false, 0),
            (270, false, 313),
            (340, false, 313),
        ],
        &[
            (0, false, 0),
            (20, false, 250),
            (90, false, 0),
            (90, false, 313),
            (270, false, 0),
            (270, false, 313),
            (340, false, 313),
        ],
    ),
];

fn walked_with_zeros(
    bank: &oag_formats::sblk::Bank,
    name: &str,
) -> Vec<oag_formats::sblk::timeline::Timeline> {
    let cue = bank
        .cue_named_or_hashed(name)
        .expect("the cue is in the bank");
    let model = oag_formats::sblk::timeline::WalkModel {
        vita: true,
        goto_markers: true,
        globals: Some([0; oag_formats::sblk::timeline::GLOBAL_SLOTS]),
        ..Default::default()
    };
    bank.cue_timelines_sampled(&cue, model, u64::from(cue.index))
        .expect("the walk enumerates")
}

/// A cue whose list keys several voices plays all of them, at the angles and delays it authors
/// for the listener (`docs/formats/2048-audio.md`, "Weapon cues' voices"). Before this, each of
/// these played one waveform picked at random from everything the cue binds.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_weapon_cue_whose_list_keys_several_voices_plays_all_of_them() {
    let Some(loaded) = load(None) else {
        return;
    };
    let sounds = &loaded.view.sounds;
    for &(cue, anyone, player) in WALKED {
        assert_eq!(
            shape_of(sounds, cue, false),
            anyone,
            "{cue:?}, another craft's"
        );
        assert_eq!(
            shape_of(sounds, cue, true),
            player,
            "{cue:?}, the player's own"
        );
    }
}

/// No weapon cue falls back to one waveform drawn from its tree: every list this table plays is
/// walked to its end, or runs as a list where it loops.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn every_weapon_cues_list_is_played_to_its_end() {
    let Some(loaded) = load(None) else {
        return;
    };
    let source = oag_testdata::exact(SOURCE).expect("loaded above");
    let mut archives = oag_2048::open(&source.display().to_string()).expect("open");
    let blob = archives.read_name(NGP).expect("reads");
    let bank = oag_formats::sblk::Bank::parse(&blob).expect("parses");
    let table = oag_2048::race::SOUND_BANKS.hashed_cues.expect("the table");
    let mut looping = Vec::new();
    for cue in weapon_cues() {
        let Some(HashedCue::Plays(name)) = table.get(cue.name()) else {
            continue;
        };
        let walked = walked_with_zeros(&bank, name);
        if walked.iter().any(|t| !t.is_complete()) {
            assert!(
                loaded.view.sounds.program(cue).is_some(),
                "{name} plays neither"
            );
            looping.push(cue);
        }
    }
    looping.sort_unstable();
    looping.dedup();
    assert_eq!(looping, [Cue::LockOn, Cue::ShurikenTravel]);
}

/// The sound of `steps` sixtieths of a second of `cue`'s list held dry for `player` or another
/// craft, its handle's key-ons, and the voices and modulators left after its release.
fn hold(
    sounds: &oag_sound::sfx::Banks,
    cue: Cue,
    player: bool,
    variable: i8,
    steps: usize,
) -> (Vec<f32>, usize, (usize, usize)) {
    let program = if player {
        sounds.program(cue)
    } else {
        sounds.others_program(cue)
    }
    .expect("the list runs");
    let at = oag_sound::sfx::VoicePlace::DRY;
    let mut mixer = oag_audio::Mixer::new(48_000);
    let mut rng = oag_core::Rng::new(1);
    let bus = oag_audio::Bus::Sfx;
    let mut playing =
        oag_sound::sfx::Playing::open_with(program, &mut mixer, bus, at, &mut rng, Some(variable));
    let mut out = Vec::new();
    for _ in 0..steps {
        playing.advance(1.0 / 60.0, &mut mixer, bus, at, &mut rng);
        let mut tick = vec![0.0f32; 2 * 800];
        mixer.render(&mut tick);
        out.extend(tick);
    }
    let keyed = playing.keyed();
    playing.release(&mut mixer, bus, &mut rng);
    mixer.render(&mut vec![0.0f32; 2 * 48_000]);
    (
        out,
        keyed,
        (mixer.active_voices(), mixer.active_modulators()),
    )
}

fn power(samples: impl Iterator<Item = f32>) -> f32 {
    samples.map(|s| s * s).sum()
}

/// The left ear's share of the power in each tenth of a second.
fn left_shares(stereo: &[f32]) -> Vec<f32> {
    stereo
        .chunks(2 * 4_800)
        .map(|window| {
            let side = |c: usize| power(window.iter().skip(c).step_by(2).copied());
            side(0) / (side(0) + side(1)).max(f32::EPSILON)
        })
        .collect()
}

/// `~SHIELD` and `~NGP_LEACHATTACH` hold every loop their lists key under the modulators they
/// start (`docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md`, "The eight cues").
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_held_lists_turn_and_tremble_as_their_modulators_say() {
    let Some(loaded) = load(None) else {
        return;
    };
    let sounds = &loaded.view.sounds;
    let spread = |shares: &[f32]| {
        let low = shares.iter().copied().fold(1.0_f32, f32::min);
        let high = shares.iter().copied().fold(0.0_f32, f32::max);
        high - low
    };
    // The player's shield: three loops that go round for half of each 1.67 s and rest for the
    // other half. Another craft's: two centred loops.
    let (shield, keyed, left) = hold(sounds, Cue::Shield, true, 0, 300);
    assert_eq!((keyed, left), (3, (0, 0)));
    let shares = left_shares(&shield);
    assert!(spread(&shares) > 0.5, "{shares:?}");
    let resting = &shares[10..15];
    assert!(
        spread(resting) < 0.35 && spread(&shares[17..25]) > 0.5,
        "{shares:?}"
    );
    let (other, keyed, left) = hold(sounds, Cue::Shield, false, 0, 300);
    assert_eq!((keyed, left), (2, (0, 0)));
    assert!(spread(&left_shares(&other)) < 0.01);

    // The beam's own emitter holds variable 0 at zero, the sweep; the list's other branch
    // trembles 25 times a second between full and half level.
    let (sweep, _, left) = hold(sounds, Cue::LeachAttach, true, 0, 300);
    assert_eq!(left, (0, 0));
    // The strike's turn, read over the first 0.7 s: the steady pair at 90 and 270 degrees
    // outweighs the turning voices after it, and an unturned pair stays within 0.12.
    let swept = spread(&left_shares(&sweep)[1..8]);
    let (tremble, _, left) = hold(sounds, Cue::LeachAttach, true, 2, 300);
    assert_eq!(left, (0, 0));
    let still = spread(&left_shares(&tremble)[20..]);
    assert!(swept > 0.2 && still < 0.2, "{swept} {still}");
    // The power in each eighth of a 40 ms period, over the last three seconds.
    let pulse = |stereo: &[f32]| {
        let mut eighths = [0.0f32; 8];
        for period in stereo[2 * 48_000 * 2..].as_chunks::<{ 2 * 1_920 }>().0 {
            for (eighth, part) in eighths.iter_mut().zip(period.chunks(2 * 240)) {
                *eighth += power(part.iter().copied());
            }
        }
        let low = eighths.iter().copied().fold(f32::MAX, f32::min);
        eighths.iter().copied().fold(0.0, f32::max) / low
    };
    let (trembles, steady) = (pulse(&tremble), pulse(&sweep));
    assert!(trembles > 2.5 && steady < 1.5, "{trembles} {steady}");
}

/// Each opcode is heard where it acts: the same play with its modulators or its bend taken
/// away is another sound.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_leachs_hum_is_bent_by_its_modulator_and_the_quakes_hit_by_its_draw() {
    let Some(loaded) = load(None) else {
        return;
    };
    let sounds = &loaded.view.sounds;
    let render = |voices: &[oag_sound::sfx::CueVoice]| {
        let mut mixer = oag_audio::Mixer::new(48_000);
        let at = oag_sound::sfx::VoicePlace::DRY;
        oag_sound::sfx::start_voices(&mut mixer, voices, oag_audio::Bus::Sfx, at);
        let mut out = vec![0.0f32; 2 * 48_000];
        mixer.render(&mut out);
        out
    };
    let leach = sounds
        .voices(Cue::Leach, &mut oag_core::Rng::new(1))
        .expect("loaded");
    assert!(leach.iter().all(|v| v.modulated.is_some()));
    let still: Vec<_> = leach
        .iter()
        .map(|v| oag_sound::sfx::CueVoice {
            modulated: None,
            ..v.clone()
        })
        .collect();
    let (bent, plain) = (render(&leach), render(&still));
    // The modulator starts at tick 75: 15,000 frames in.
    assert_eq!(bent[..2 * 14_900], plain[..2 * 14_900]);
    assert_ne!(bent[2 * 15_500..], plain[2 * 15_500..]);

    // One semitone either way over its voice's range.
    let pitches: Vec<f32> = (0..40)
        .map(|seed| {
            let mut rng = oag_core::Rng::new(seed);
            sounds.voices(Cue::QuakeHit, &mut rng).expect("loaded")[0].pitch
        })
        .collect();
    let semitone = 2f32.powf(1.0 / 12.0);
    assert!(
        pitches
            .iter()
            .all(|p| (1.0 / semitone - 1e-4..=semitone + 1e-4).contains(p))
    );
    assert!(pitches.iter().any(|p| *p > 1.03) && pitches.iter().any(|p| *p < 0.97));
}

/// A held loop holds every voice its list keys: the Plasma bolt's pair and the Quake wave's
/// two sides, as the Missile's travel already does; the Shuriken's travel runs its list.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_held_weapon_cue_holds_every_voice_its_list_keys() {
    let Some(loaded) = load(None) else {
        return;
    };
    let sounds = &loaded.view.sounds;
    let mut rng = oag_core::Rng::new(1);
    for (cue, voices) in [
        (Cue::PlasmaTravel, 2),
        (Cue::MissileTravel, 2),
        (Cue::QuakeTravel, 2),
    ] {
        let held = sounds
            .held_voices(cue, &mut rng)
            .unwrap_or_else(|| panic!("{cue:?} is not held as a layered event"));
        assert_eq!(held.len(), voices, "{cue:?}");
        assert!(held.iter().all(|v| v.looping), "{cue:?}");
    }
    assert!(
        sounds.held_voices(Cue::RocketTravel, &mut rng).is_none(),
        "one voice stays on the single-voice path"
    );
    assert!(
        sounds.program(Cue::ShurikenTravel).is_some(),
        "~SHURIKENTRAVEL's loop runs as its list"
    );
}

/// What a walked cue adds to the mix: through the title's own trim and the limiter, the cue's
/// voices together are never hotter than the sum of each alone (nothing doubled or leaked), and
/// nothing reaches the hard clamp. The levels each cue reaches are in
/// `docs/formats/2048-audio.md`, "Weapon cues' voices".
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_walked_weapon_cue_is_no_hotter_than_its_voices_sum() {
    let Some(loaded) = load(None) else {
        return;
    };
    let trim = 10f32.powf(oag_2048::TITLE.master_trim_db.value / 20.0);
    let render = |voices: &[oag_sound::sfx::CueVoice]| {
        let mut mixer = oag_audio::Mixer::new(48_000);
        mixer.set_master_trim(trim);
        oag_sound::sfx::start_voices(
            &mut mixer,
            voices,
            oag_audio::Bus::Sfx,
            oag_sound::sfx::VoicePlace::DRY,
        );
        mixer.render(&mut vec![0.0f32; 48_000 * 2]);
        mixer
    };
    for &(cue, _, _) in WALKED {
        for player in [false, true] {
            let mut rng = oag_core::Rng::new(7);
            for _ in 0..4 {
                let voices = loaded
                    .view
                    .sounds
                    .voices_for(cue, player, &mut rng)
                    .expect("loaded");
                let together = render(&voices);
                let alone: f32 = (0..voices.len())
                    .map(|i| render(&voices[i..=i]).peak())
                    .sum();
                assert!(
                    together.peak() <= alone + 1e-4,
                    "{cue:?}: {} together against {alone} apart",
                    together.peak()
                );
                assert_eq!(together.clipped(), 0, "{cue:?} reached the hard clamp");
            }
        }
    }
}

/// Only 2048's walked weapon cues are limited as a group: no voice of Pulse's, Pure's or HD's
/// weapon cues is marked, so their mix is the one they always had. (Omega's cues are Wwise events
/// and never pass the walk.)
#[test]
#[ignore = "needs the Pulse, Pure and HD images in data/images/"]
fn no_other_title_limits_a_cues_voices_as_a_group() {
    let mut checked = 0;
    for name in [
        "pulse-psp-eu.chd",
        "pulse-ps2-eu.chd",
        "pure-psp-eu.chd",
        "hdfury-ps3-eu-dec.iso",
    ] {
        let Some(path) = oag_testdata::image(name) else {
            continue;
        };
        let opened =
            oag_source::title::open_source(&path.display().to_string(), Vec::new(), Vec::new())
                .expect("opening the source");
        let tick = opened
            .title
            .race
            .zone_announcer
            .map_or(oag_title::SequenceTick::Unknown, |z| z.tick);
        let sounds = opened.title.race.sounds;
        let mut archives = opened.archives;
        let banks = oag_sound::sfx::Banks::load(&mut archives, sounds, false, tick);
        let mut rng = oag_core::Rng::new(1);
        for cue in weapon_cues() {
            for player in [false, true] {
                for _ in 0..20 {
                    let voices = banks.voices_for(cue, player, &mut rng).unwrap_or_default();
                    assert!(
                        voices.iter().all(|v| !v.sound.group_limited()),
                        "{name}: {cue:?} is limited as a group"
                    );
                    checked += voices.len();
                }
            }
        }
    }
    assert!(checked > 0, "no image was found to check");
}

/// `cue / 127 * waveform / 127` of the first waveform `name` binds, the Vita's level for it
/// (`docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md`, "The level chain").
fn first_level(bank: &oag_formats::sblk::Bank, name: &str) -> f32 {
    let cue = bank
        .cue_named_or_hashed(name)
        .expect("the cue is in the bank");
    let mut sounds = bank.cue_tree_sounds(&cue);
    if sounds.is_empty() {
        // `EXPLBIG_PC` names its children by hash alone.
        sounds = bank.cue_tree_sounds_by_hash(&cue);
    }
    let sound = sounds
        .first()
        .unwrap_or_else(|| panic!("{name} binds no waveform"));
    f32::from(cue.volume.unsigned_abs()) / 127.0 * f32::from(sound.volume.unsigned_abs()) / 127.0
}

/// Pulse's law squares both bytes and doubles them; 2048's multiplies them. Both the flat
/// loader and the walked timeline must take 2048's, and so must the menu's cues.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_2048_cue_reaches_the_mix_at_the_product_of_its_two_volumes() {
    let Some(loaded) = load(None) else {
        return;
    };
    let source = oag_testdata::exact(SOURCE).expect("the package is there");
    let mut archives = oag_2048::open(&source.display().to_string()).expect("open");
    let blob = archives.read_name(NGP).expect("the bank reads");
    let ngp = oag_formats::sblk::Bank::parse(&blob).expect("the bank parses");
    let table = oag_2048::race::SOUND_BANKS
        .hashed_cues
        .expect("2048 names its weapon cue table");
    let sounds = &loaded.view.sounds;
    let mut rng = oag_core::Rng::new(1);
    let (mut flat, mut walked) = (0, 0);
    for cue in weapon_cues() {
        let Some(HashedCue::Plays(name)) = table.get(cue.name()) else {
            continue;
        };
        let (sound, _) = sounds.pick_at(cue, 0).expect("loaded");
        let want = first_level(&ngp, name);
        assert!(
            (sound.pan_volume_gain() - want).abs() < 1e-6,
            "{name}: the flat pick carries {} and the bank authors {want}",
            sound.pan_volume_gain()
        );
        flat += 1;
        // A handler's scale is at most one, so no voice of a walked list can pass the
        // product's ceiling either; the squared law reaches two.
        for voice in sounds.voices(cue, &mut rng).into_iter().flatten() {
            assert!(
                voice.sound.pan_volume_gain() <= 1.0,
                "{name}: a walked voice carries {}",
                voice.sound.pan_volume_gain()
            );
            walked += 1;
        }
    }
    assert!(flat >= 30 && walked >= 60, "{flat} flat, {walked} walked");
    // The ceiling above only catches a loud cue's squaring, so one walked list is held to the
    // products its own records author: the Turbo's voices, all keyed at full handler scale.
    let turbo = ngp
        .cue_named_or_hashed("NGP_Turbo")
        .expect("the Turbo is in the bank");
    let authored: Vec<f32> = ngp
        .cue_tree_sounds(&turbo)
        .iter()
        .map(|sound| {
            f32::from(turbo.volume.unsigned_abs()) / 127.0 * f32::from(sound.volume.unsigned_abs())
                / 127.0
        })
        .collect();
    for voice in sounds.voices(Cue::Turbo, &mut rng).expect("loaded") {
        let gain = voice.sound.pan_volume_gain();
        assert!(
            authored.iter().any(|want| (gain - want).abs() < 1e-6),
            "a Turbo voice carries {gain}, the bank authors {authored:?}"
        );
    }

    let front = oag_2048::race::SOUND_BANKS
        .frontend
        .expect("2048 names its menu bank");
    let menu = oag_sound::sfx::Banks::load_front_end(
        &mut archives,
        oag_2048::race::SOUND_BANKS,
        front.hashed.expect("a hashed bank"),
        false,
    );
    let blob = archives.read_name(front.bank).expect("the menu bank reads");
    let frontend = oag_formats::sblk::Bank::parse(&blob).expect("the bank parses");
    let (click, _) = menu.pick_at(Cue::MenuUp, 0).expect("NGP_Click loads");
    let want = first_level(&frontend, "NGP_Click");
    assert!(
        (click.pan_volume_gain() - want).abs() < 1e-6,
        "NGP_Click carries {} and the bank authors {want}",
        click.pan_volume_gain()
    );
}

/// The authored angles of `cue`'s voices as heard from another craft, from the player's own craft
/// outside it and from its cockpit: one row per case of which emitter the original posts on
/// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-cue-sites.md`, "Which emitter").
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_weapon_cue_reads_the_perspective_of_the_emitter_it_is_posted_on() {
    let Some(loaded) = load(None) else {
        return;
    };
    let sounds = &loaded.view.sounds;
    let heard = |cue| {
        let mut rng = oag_core::Rng::new(1);
        let views = [
            sounds.voices_for(cue, false, &mut rng),
            sounds.voices_for(cue, true, &mut rng),
            sounds.cockpit_voices(cue, &mut rng),
        ];
        views.map(|voices| {
            let voices = voices.expect("the cue plays");
            let mut angles: Vec<i32> = voices.iter().map(|voice| voice.angle).collect();
            angles.sort_unstable();
            angles
        })
    };
    let (centred, chase, inside) = (vec![0], vec![30, 330], vec![90, 270]);
    // The craft's own emitter, written every frame: 2 for another craft, 1 outside, 0 inside.
    for cue in [Cue::Cannon, Cue::CannonHeavy] {
        assert_eq!(
            heard(cue),
            [&centred, &chase, &inside].map(Vec::clone),
            "{cue:?}"
        );
    }
    assert_eq!(
        heard(Cue::ShurikenLaunch),
        [&centred, &centred, &chase].map(Vec::clone)
    );
    assert_eq!(
        heard(Cue::Shield),
        [vec![0, 0], vec![0, 60, 300], vec![90, 270, 330]]
    );
    let [others, outside, within] = heard(Cue::MineLaunch);
    assert_eq!((others.len(), outside.len(), within.len()), (8, 8, 8));
    assert!(others.iter().all(|&angle| angle == 0), "{others:?}");
    assert_eq!(outside, [0, 0, 60, 60, 60, 300, 300, 300]);
    assert_eq!(within, [0, 130, 130, 150, 180, 210, 230, 230]);
    // The player's own post goes to the manager with no variables, whatever the camera; a
    // rival's rides its craft.
    assert_eq!(
        heard(Cue::Turbo),
        [&centred, &inside, &inside].map(Vec::clone)
    );
    // A projectile's own emitter holds 0 for everyone.
    for cue in [Cue::Rocket, Cue::Missile, Cue::MissileTravel, Cue::Plasma] {
        assert_eq!(
            heard(cue),
            [&inside, &inside, &inside].map(Vec::clone),
            "{cue:?}"
        );
    }
}

/// The authored angles of one play of `cue` heard by the player.
fn angles(loaded: &oag_raceplay::Loaded, cue: Cue) -> Vec<i32> {
    let mut rng = oag_core::Rng::new(1);
    let voices = loaded.view.sounds.voices_for(cue, true, &mut rng);
    voices
        .expect("the cue plays")
        .iter()
        .map(|v| v.angle)
        .collect()
}

/// In Zone, a roll's payout, a perfect start and a fired Turbo post `ZONE_Pads` and `ZONE_Land`
/// (at 0.7) out of the Zone ship bank in place of `NGP_Turbo`
/// (`docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md`, "Zone's Turbo posts").
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_zone_turbo_posts_zone_pads_and_zone_land_at_seven_tenths() {
    let Some(loaded) = load(Some(r"Auricom2048\4")) else {
        return;
    };
    let source = oag_testdata::exact(SOURCE).expect("found above");
    let zone = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        team: Some(r"Auricom2048\4".to_string()),
        seed: Some(1),
        mode: oag_race::Mode::Zone,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the Zone race");

    let mut archives = oag_2048::open(&source.display().to_string()).expect("open");
    let blob = archives
        .read_name(r"Data\audio\sound\Ship_NGP_Zone.bnk")
        .expect("the bank reads");
    let bank = oag_formats::sblk::Bank::parse(&blob).expect("the bank parses");
    let (pads, land) = (
        first_level(&bank, "ZONE_Pads"),
        first_level(&bank, "ZONE_Land"),
    );

    let sounds = &zone.view.sounds;
    let mut rng = oag_core::Rng::new(1);
    let outside = sounds.voices_for(Cue::Turbo, true, &mut rng);
    let inside = sounds.cockpit_voices(Cue::Turbo, &mut rng);
    for voices in [outside, inside] {
        let voices = voices.expect("the Zone Turbo plays");
        let got: Vec<(i32, f32)> = voices
            .iter()
            .map(|v| (v.angle, v.sound.pan_volume_gain()))
            .collect();
        let want = [(90, pads), (270, pads), (90, land * 0.7), (270, land * 0.7)];
        assert_eq!(got.len(), want.len(), "{got:?}");
        for ((angle, gain), (want_angle, want_gain)) in got.iter().zip(want) {
            assert_eq!(*angle, want_angle, "{got:?}");
            assert!((gain - want_gain).abs() < 1e-6, "{got:?} against {want:?}");
        }
        assert!(voices.iter().all(|v| !v.looping && v.delay == 0.0));
        // One record, one count: a roll's `ZONE_Pads` joins the speed pad's.
        let pad = sounds.voices_for(Cue::SpeedupPad, true, &mut rng);
        let limits = |v: &oag_sound::sfx::CueVoice| format!("{:?}", v.limits);
        assert_eq!(
            voices[..2].iter().map(limits).collect::<Vec<_>>(),
            pad.expect("the pad plays")
                .iter()
                .map(limits)
                .collect::<Vec<_>>()
        );
        // `ZONE_Pads`' record allows two copies and cuts the quietest, `ZONE_Land`'s none.
        assert!(limits(&voices[0]).contains("copies: 2, cut_quietest: true"));
        assert!(voices[2..].iter().all(|v| v.limits.is_empty()));
    }
    // Another craft keeps the Turbo cue.
    let rival = sounds.voices_for(Cue::Turbo, false, &mut rng);
    let rival: Vec<i32> = rival.expect("loaded").iter().map(|v| v.angle).collect();
    assert_eq!(rival, [0]);

    // An event race keeps the Turbo cue.
    let turbo = loaded
        .report
        .iter()
        .find(|l| l.starts_with("sfx: NGP_Turbo -> "))
        .expect("a load line");
    assert!(turbo.contains(NGP), "{turbo}");
    assert!(
        !loaded.report.iter().any(|l| l.contains("ZONE_Land")),
        "an event race loads no Zone post"
    );
}
