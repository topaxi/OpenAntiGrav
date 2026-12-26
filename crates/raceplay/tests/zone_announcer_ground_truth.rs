//! The Zone announcer's cues, against the banks on the discs that ship them.
//!
//! **`#[ignore]`d and never run in CI.** They need game content, which this
//! project does not ship. See `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay zone_announcer_ground_truth:: --run-ignored all
//! ```
//!
//! # What this is for
//!
//! The maintainer heard Pulse's milestone lines cut: "clear" alone at zone 5,
//! "zone" alone or a bare number elsewhere. The cue is not a set of takes. It is
//! a timeline of three words, and this pins the shape it was found in so a
//! regression reads as a changed grain list rather than as a voice that sounds
//! slightly wrong.

use oag_core::Rng;
use oag_formats::sblk::timeline::Timeline;
use oag_formats::sblk::{Bank, Sound};
use oag_sound::sfx::{Announcer, pcm_memo};
use oag_title::SequenceTick;

/// The milestone numbers Pulse's own ladder names.
const PULSE_MILESTONES: [u16; 13] = [5, 10, 15, 20, 25, 30, 40, 50, 60, 70, 80, 90, 100];

fn open(image: &str) -> Option<oag_source::title::Opened> {
    let path = oag_testdata::image(image)?;
    Some(
        oag_source::title::open_source(&path.display().to_string(), Vec::new(), Vec::new())
            .expect("the image opens"),
    )
}

fn bank_of(opened: &mut oag_source::title::Opened) -> Vec<u8> {
    let table = opened.title.race.zone_announcer.expect("a ladder");
    opened.archives.read_name(table.bank).expect("bank reads")
}

/// The waveform offset each grain keys, in tick order.
fn shape(timeline: &Timeline) -> Vec<(u32, u32, i32)> {
    timeline
        .grains
        .iter()
        .map(|g| (g.tick, g.sound.offset, g.angle))
        .collect()
}

fn offset_of(bank: &Bank, cue: &str) -> u32 {
    let cue = bank.cue_named(cue).expect("cue");
    let sounds: Vec<Sound> = bank.cue_sounds(&cue);
    assert_eq!(sounds.len(), 2, "a left and a right key-on");
    assert_eq!(
        sounds[0].offset, sounds[1].offset,
        "the same waveform twice, not two takes"
    );
    sounds[0].offset
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulse_s_milestones_are_zone_then_a_number_then_clear() {
    for image in ["pulse-psp-usa.chd", "pulse-psp-eu.chd"] {
        let Some(mut opened) = open(image) else {
            continue;
        };
        let blob = bank_of(&mut opened);
        let bank = Bank::parse(&blob).expect("bank parses");
        let zone = offset_of(&bank, "ZONE");
        let clear = offset_of(&bank, "CLEAR");

        for milestone in PULSE_MILESTONES {
            let name = format!("zone_{milestone}");
            let cue = bank.cue_named(&name).expect("the milestone's cue");
            let timeline = bank.cue_timeline(&cue);
            assert!(timeline.is_complete(), "{image} {name}: {timeline:?}");

            let got = shape(&timeline);
            assert_eq!(got.len(), 6, "{image} {name}");
            let number = got[2].1;
            assert_ne!(number, zone);
            assert_ne!(number, clear);
            // ZONE first, on both sides, ten ticks apart; the number 90-105
            // ticks after; CLEAR at least 200 ticks after that, on both sides
            // again. The exact delays differ per number and are authored.
            assert_eq!(
                (got[0], got[1]),
                ((0, zone, 30), (10, zone, 330)),
                "{image} {name}"
            );
            assert!((95..=105).contains(&got[2].0), "{image} {name}: {got:?}");
            assert_eq!((got[2].1, got[2].2), (number, 30));
            assert_eq!((got[3].0 - got[2].0, got[3].1, got[3].2), (10, number, 330));
            assert_eq!((got[4].1, got[4].2), (clear, 30));
            assert_eq!((got[5].0 - got[4].0, got[5].1, got[5].2), (10, clear, 330));
            assert!(got[4].0 - got[3].0 >= 140, "{image} {name}: {got:?}");
        }
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_announcer_plays_the_whole_line_as_one_voice() {
    for image in ["pulse-psp-usa.chd", "pulse-psp-eu.chd"] {
        let Some(mut opened) = open(image) else {
            continue;
        };
        let mut announcer = Announcer::load(
            &mut opened.archives,
            opened.title.race.zone_announcer,
            opened.title.race.sounds.cue_level_law.value,
            None,
        );
        for milestone in PULSE_MILESTONES {
            let name = format!("zone_{milestone}");
            assert!(
                announcer
                    .report
                    .iter()
                    .any(|l| l.starts_with(&format!("announcer: {name} -> sequence of 6 grain(s)"))),
                "{image} {name}: {:?}",
                announcer.report
            );
            let mut rng = oag_core::Rng::new(u64::from(milestone));
            // Every draw is the same line: there is nothing left to choose.
            let (first, looping) = announcer.pick(milestone, &mut rng).expect("a line");
            assert!(!looping);
            for _ in 0..8 {
                let (again, _) = announcer.pick(milestone, &mut rng).expect("a line");
                assert!(std::sync::Arc::ptr_eq(&first, &again));
            }
            // A stereo line longer than any one of its words: ZONE, the number
            // and CLEAR are 0.47 s, 0.5-0.9 s and 0.56 s and the line is ZONE
            // to CLEAR's end, not the longest word.
            assert_eq!(first.channels(), 2);
            assert!(
                (1.5..2.1).contains(&first.seconds()),
                "{image} {name}: {} s",
                first.seconds()
            );
        }
        announcer.report.clear();
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_tick_is_only_claimed_for_the_builds_it_was_measured_on() {
    // Pulse is the PSP measurement (lent to its PS2 pressing) and HD the PS3's;
    // nothing else.
    let Some(opened) = open("pulse-psp-usa.chd") else {
        return;
    };
    assert_eq!(
        opened.title.race.zone_announcer.expect("a ladder").tick,
        SequenceTick::Psp
    );
    if let Some(hd) = open("hdfury-ps3-eu-dec.iso") {
        assert_eq!(
            hd.title.race.zone_announcer.expect("a ladder").tick,
            SequenceTick::Ps3
        );
    }
    for (image, title) in [("pure-psp-usa.chd", "Pure")] {
        let Some(opened) = open(image) else {
            continue;
        };
        assert_eq!(
            opened.title.race.zone_announcer.expect("a ladder").tick,
            SequenceTick::Unknown,
            "{title}"
        );
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_ps2_pressing_is_lent_the_psp_rate_and_says_it_is_the_same_shape() {
    let Some(mut opened) = open("pulse-ps2-eu.chd") else {
        return;
    };
    let blob = bank_of(&mut opened);
    let bank = Bank::parse(&blob).expect("bank parses");
    let cue = bank.cue_named("zone_5").expect("zone_5");
    let timeline = bank.cue_timeline(&cue);
    assert!(timeline.is_complete());
    assert_eq!(timeline.grains.len(), 6);
    let announcer = Announcer::load(
        &mut opened.archives,
        opened.title.race.zone_announcer,
        opened.title.race.sounds.cue_level_law.value,
        None,
    );
    assert!(
        announcer
            .report
            .iter()
            .any(|l| l.starts_with("announcer: zone_5 -> sequence of 6 grain(s)")),
        "{:?}",
        announcer.report
    );
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn pure_s_lines_are_single_grains_and_keep_the_flat_pick() {
    for image in ["pure-psp-usa.chd", "pure-psp-eu.chd"] {
        let Some(mut opened) = open(image) else {
            continue;
        };
        let blob = bank_of(&mut opened);
        let bank = Bank::parse(&blob).expect("parse");
        for milestone in [5, 10, 15, 20, 25, 30, 40, 50, 75, 100] {
            let cue = bank
                .cue_named(&format!("zone_{milestone}"))
                .expect("a Pure milestone");
            let timeline = bank.cue_timeline(&cue);
            assert_eq!(timeline.grains.len(), 1, "{image} zone_{milestone}");
        }
        let announcer = Announcer::load(
            &mut opened.archives,
            opened.title.race.zone_announcer,
            opened.title.race.sounds.cue_level_law.value,
            None,
        );
        assert!(
            announcer.report.iter().all(|l| !l.contains("sequence of")),
            "Pure's one-word lines must not be recomposed: {:?}",
            announcer.report
        );
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_s_milestones_are_the_whole_line_as_a_stereo_pair_and_a_silent_child() {
    let Some(mut opened) = open("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let blob = bank_of(&mut opened);
    let bank = Bank::parse(&blob).expect("parse");
    let table = opened.title.race.zone_announcer.expect("a ladder");
    // `c_CLEAR`, the child every `zone_N` starts, is a goto and the marker it
    // lands on: with gotos followed it is complete and has no grain at all. The
    // word "clear" is not a separate cue - it is inside the one waveform the
    // parent keys.
    let clear = bank.cue_named("c_CLEAR").expect("c_CLEAR");
    let followed = bank.cue_timeline_modelled(
        &clear,
        &[],
        oag_formats::sblk::timeline::WalkModel {
            goto_markers: true,
            ..oag_formats::sblk::timeline::WalkModel::default()
        },
    );
    assert!(followed.is_complete() && followed.grains.is_empty());

    let announcer = Announcer::load(
        &mut opened.archives,
        opened.title.race.zone_announcer,
        opened.title.race.sounds.cue_level_law.value,
        None,
    );
    for &milestone in table.milestones {
        let name = format!("zone_{milestone}");
        let cue = bank.cue_named(&name).expect("the milestone's cue");
        let timeline = bank.cue_timeline_modelled(
            &cue,
            &[],
            oag_formats::sblk::timeline::WalkModel {
                goto_markers: true,
                ..oag_formats::sblk::timeline::WalkModel::default()
            },
        );
        assert!(timeline.is_complete(), "{name}: {timeline:?}");
        // The whole line, keyed at +30 degrees and again at -30 five ticks
        // (20.8 ms at 240 Hz) later.
        let got = shape(&timeline);
        assert_eq!(got.len(), 2, "{name}");
        assert_eq!(got[0].1, got[1].1, "{name}: one waveform twice");
        assert_eq!((got[0].0, got[0].2), (0, 30), "{name}");
        assert_eq!((got[1].0, got[1].2), (5, 330), "{name}");

        let mut rng = oag_core::Rng::new(1);
        let (line, looping) = announcer.pick(milestone, &mut rng).expect("a line");
        assert!(!looping);
        assert_eq!(line.channels(), 2);
        // The composite is the waveform plus the pair's 5-tick offset.
        let word = bank.cue_sounds(&cue)[0].clone();
        let data = bank.waveform(&word).expect("the waveform is in the bank");
        let frames = if word.is_adpcm() {
            oag_formats::sblk::decode_adpcm(oag_formats::sblk::adpcm_played(data)).len()
        } else {
            oag_formats::sblk::decode_pcm16(data, word.order).len()
        };
        let expect = frames as f64 / f64::from(word.sample_rate()) + 5.0 / 240.0;
        assert!(
            (f64::from(line.seconds()) - expect).abs() < 0.002,
            "{name}: {} s, expected {expect}",
            line.seconds()
        );
    }
    assert!(
        announcer
            .report
            .iter()
            .all(|l| l.contains("sequence of 2 grain(s)")),
        "{:?}",
        announcer.report
    );
}

/// A console's load keeps waveforms compressed, so a milestone cannot be mixed
/// into one sound: it is played as one delayed voice a grain, the same grains the
/// desktop lays out (`docs/formats/psp-audio.md`, "The PSP's sound chip").
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_compressed_load_keys_each_grain_of_a_milestone_on_its_own_delay() {
    for image in ["pulse-psp-usa.chd", "pulse-psp-eu.chd"] {
        let Some(mut opened) = open(image) else {
            continue;
        };
        let table = opened.title.race.zone_announcer.expect("a ladder");
        let levels = opened.title.race.sounds.cue_level_law.value;
        let blob = bank_of(&mut opened);
        let bank = Bank::parse(&blob).expect("bank parses");
        let announcer = pcm_memo::scoped_as(pcm_memo::Form::Adpcm, || {
            Announcer::load(&mut opened.archives, Some(table), levels, None)
        });
        let ticks = SequenceTick::Psp.ticks_per_second().expect("a tick");
        for milestone in PULSE_MILESTONES {
            let cue = bank
                .cue_named(&format!("zone_{milestone}"))
                .expect("the milestone's cue");
            let want: Vec<(f64, i32)> = bank
                .cue_timeline(&cue)
                .grains
                .iter()
                .map(|g| (f64::from(g.tick) / ticks, g.angle))
                .collect();
            let voices = announcer
                .line_voices(milestone, &mut Rng::new(1))
                .unwrap_or_else(|| panic!("{image} zone_{milestone}: no voices"));
            let got: Vec<(f64, i32)> = voices.iter().map(|v| (v.delay, v.angle)).collect();
            assert_eq!(got, want, "{image} zone_{milestone}");
            assert!(voices.iter().all(|v| v.sound.compressed().is_some()));
        }
    }
}

/// What [`oag_raceplay::sound::load_race_sounds`] reads of the announcers for `mode`.
fn announcers_of(mode: oag_race::Mode, form: pcm_memo::Form) -> Option<(bool, bool)> {
    let mut opened = open("pulse-psp-eu.chd")?;
    let track = r"Data\Environments\16_Track\track.vex";
    let blob = opened.archives.read_name(track).expect("the circuit reads");
    let teams = vec![String::from("Feisar")];
    let request = oag_raceplay::sound::SoundRequest {
        title: opened.title,
        mode,
        track,
        emitters: oag_sound::sfx::TrackEmitters::parse(track, &blob),
        slot_teams: &teams,
        language: None,
    };
    let sounds = pcm_memo::scoped_as(form, || {
        oag_raceplay::sound::load_race_sounds(&mut opened.archives, &request, &mut Vec::new())
    });
    Some((
        sounds.announcer.is_empty(),
        sounds.class_announcer.is_empty(),
    ))
}

/// A load that keeps waveforms compressed reads an announcer only for a race that can raise
/// it; a decoded load reads it in every race.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_compressed_load_reads_the_announcer_only_where_a_race_can_raise_it() {
    use oag_race::Mode::{SingleRace, Zone};
    use pcm_memo::Form::{Adpcm, Decoded};
    let Some((silent, _)) = announcers_of(SingleRace, Adpcm) else {
        return;
    };
    assert!(silent, "a single race never raises a milestone");
    assert_eq!(
        announcers_of(Zone, Adpcm).map(|(empty, _)| empty),
        Some(false)
    );
    assert_eq!(
        announcers_of(SingleRace, Decoded).map(|(empty, _)| empty),
        Some(false)
    );
}
