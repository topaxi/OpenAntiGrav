//! Wipeout 2048's crossfaded engine, played off the real package.
//!
//! **`#[ignore]`d and never run in CI.** They need the decrypted Vita package
//! under `data/extracted/vita/`. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay sfx_xfade_2048_ground_truth:: --run-ignored all
//! ```
//!
//! What it proves: each of the five `<team>2048` tables, and Zone's five, loads
//! through the title's own [`oag_title::Crossfade`] axis and binds its looping
//! cues in the bank the axis names; a craft at rest sounds through a real
//! mixer; and the kind-2 layer's modulation reaches the idle layer. What it
//! does not prove: that the result matches the original by ear.
//!
//! The other half of the engine is the gearbox (`~ShipN_*Acc_*`) the executable
//! plays beside these tables: it loads from the same bank and sounds a craft at
//! cruise, where the crossfade alone is silent.

use std::sync::Arc;

use oag_audio::{Listener, Mixer};
use oag_core::rng::Rng;
use oag_sound::sfx::{
    Banks, GearboxAction, GearboxCraft, GearboxInputs, GearboxPlace, GearboxShot, XfadeCraft,
    XfadeInputs, XfadeSource, gearbox_ship_number,
};
use oag_tables::handling::SpeedClass;

const SAMPLE_RATE: u32 = 48_000;
const TICK_HZ: u32 = 60;

/// The slot-team strings a 2048 grid carries: the team and its livery.
const TEAMS: [&str; 5] = [
    r"AG_Systems2048\1",
    r"Auricom2048\2",
    r"Feisar2048\3",
    r"Piranha2048\4",
    r"Qirex2048\5",
];

fn load(zone: bool) -> Option<(Banks, Vec<String>)> {
    let root = oag_testdata::exact("data/extracted/vita/PCSF00007")?;
    let opened =
        oag_source::title::open_source(&root.display().to_string(), Vec::new(), Vec::new())
            .expect("opening the source");
    let sounds = opened.title.race.sounds;
    let crossfade = sounds.crossfade.expect("2048 names its crossfade banks");
    let mut archives = opened.archives;
    let mut banks = Banks::load(
        &mut archives,
        sounds,
        zone,
        oag_title::SequenceTick::Unknown,
    );
    let mut report = Vec::new();
    let teams: Vec<String> = TEAMS.iter().map(|t| (*t).to_string()).collect();
    banks.load_xfade(
        &mut archives,
        XfadeSource {
            bank: if zone {
                crossfade.ship_zone
            } else {
                crossfade.ship
            },
            infix: crossfade.zone_infix.filter(|_| zone).unwrap_or(""),
        },
        &teams,
        &mut report,
    );
    Some((banks, report))
}

fn ears() -> Listener {
    Listener {
        position: [0.0; 3],
        right: [1.0, 0.0, 0.0],
        forward: [0.0, 0.0, -1.0],
    }
}

fn tick(
    craft: &mut XfadeCraft,
    mixer: &mut Mixer,
    speed_field: f32,
    lean: f32,
    out: &mut Vec<f32>,
) {
    craft.tick(
        mixer,
        XfadeInputs {
            speed_field,
            throttle: None,
            lean,
            class: Some(SpeedClass::FLASH),
        },
        true,
        [0.0; 3],
        &ears(),
        false,
        1.0 / TICK_HZ as f32,
    );
    mixer.render_tick(TICK_HZ, out);
}

/// The layers hold every voice their cue keys: on an ordinary table the wind (90 and 270
/// degrees, the second 6 sequence ticks late) and the stress loop twice over, on a Zone table a
/// pair panned apart on every layer that plays.
fn every_voice_its_cue_keys(table: &oag_sound::sfx::XfadeTeam, zone: bool, team: &str) {
    let layers: Vec<Vec<(i32, f64)>> = (0..table.table().layer_count())
        .map(|n| table.layer_voices(n))
        .filter(|voices| !voices.is_empty())
        .collect();
    if zone {
        for voices in &layers {
            let angles: Vec<i32> = voices.iter().map(|v| v.0.rem_euclid(360)).collect();
            assert_eq!(angles.len(), 2, "{team}: {voices:?}");
            assert_eq!(
                angles[0] + angles[1],
                360,
                "{team}: a mirrored pair {voices:?}"
            );
        }
    } else {
        let wind = vec![(90, 0.0), (270, 6.0 / 240.0)];
        assert!(layers.contains(&wind), "{team}: {layers:?}");
        assert!(layers.contains(&vec![(0, 0.0); 2]), "{team}: {layers:?}");
    }
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn every_team_table_loads_with_its_looping_layers_in_both_modes() {
    for (zone, expected) in [(false, [3, 3, 3, 3, 3]), (true, [4, 3, 3, 4, 4])] {
        let Some((banks, report)) = load(zone) else {
            return;
        };
        for line in &report {
            println!("{line}");
        }
        for (team, playable) in TEAMS.iter().zip(expected) {
            let table = banks
                .xfade_team(team)
                .unwrap_or_else(|| panic!("{team} (zone {zone}): no table loaded"));
            assert_eq!(table.playable(), playable, "{team} (zone {zone})");
            every_voice_its_cue_keys(&table, zone, team);
        }
    }
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_craft_at_rest_sounds_and_a_lean_bends_the_idle_layer_through_the_modulator() {
    let Some((banks, _)) = load(false) else {
        return;
    };
    // HD's authored mix is read from `Data\sound\GlobalAudioConfig.xml`; 2048's
    // copy sits in `data/audio/sound/`, so no mix loads and the engine plays at
    // `ENGINE_BUS_RATIO`, an HD measurement (chosen, not measured, for 2048).
    assert!(
        banks.group_bus(7).is_none(),
        "an authored mix loaded for 2048"
    );
    let team = banks.xfade_team(r"Feisar2048\3").expect("the feisar table");
    let mut mixer = Mixer::new(SAMPLE_RATE);
    let mut craft = XfadeCraft::new(Arc::clone(&team));
    let mut out = Vec::new();
    for _ in 0..120 {
        tick(&mut craft, &mut mixer, 0.0, 0.0, &mut out);
    }
    let rms = (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt();
    println!("at rest: rms {rms:.4}, {} voice(s)", craft.open_voices());
    assert!(rms > 0.001, "the standing craft is silent");
    assert!(craft.open_voices() >= 1);

    let idle = craft.level(0).expect("layer 0");
    // The modulator (layer 3, kind 2) multiplies layer 0 by 646 / 1024 and bends
    // it by its pitch curve at channel 4's value, which is zero at rest.
    assert!((idle.gain - 646.0 / 1024.0).abs() < 1e-4, "{idle:?}");
    for _ in 0..120 {
        tick(&mut craft, &mut mixer, 0.0, -1.3, &mut out);
    }
    let leaning = craft.level(0).expect("layer 0");
    println!("idle layer: rest {idle:?}, leaning {leaning:?}");
    assert!(
        leaning.bend > idle.bend,
        "the lean did not bend the idle layer"
    );
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn every_team_has_its_48_band_cues_and_every_one_shot() {
    let Some((banks, report)) = load(false) else {
        return;
    };
    let gearbox = banks.gearbox();
    for team in TEAMS {
        let n = gearbox_ship_number(team).expect("a 2048 team");
        assert_eq!(gearbox.band_cues(n), 48, "~Ship{n}_ ({team})");
    }
    for shot in [
        GearboxShot::GearUp,
        GearboxShot::Gear,
        GearboxShot::GearChange,
        GearboxShot::Press,
        GearboxShot::PressLow,
        GearboxShot::Release,
    ] {
        assert!(gearbox.has_shot(shot), "{shot:?} did not load: {report:#?}");
    }
    // Each alternate of the two gear cues authors a wide pair, a narrow pair and one
    // centred voice, by cue variable 2. Their emitter holds 2, the centred voice.
    for (shot, count) in [(GearboxShot::Gear, 7), (GearboxShot::GearUp, 3)] {
        let alternates = gearbox.alternates(shot);
        assert_eq!(alternates.len(), count, "{shot:?}: {report:#?}");
        for voices in alternates {
            let heard: Vec<(i32, f64)> = voices.iter().map(|v| (v.angle, v.delay)).collect();
            assert_eq!(heard, [(0, 0.0)], "{shot:?}");
        }
    }

    // The Zone bank authors no band cue: a Zone craft holds a `~ZONE_` pair instead.
    let Some((zone, report)) = load(true) else {
        return;
    };
    // AG Systems' Zone table plays one cue on two layers, so its limit of two is what a
    // second craft passes.
    let table = zone
        .xfade_team(r"AG_Systems2048\1")
        .expect("the AG Zone table");
    let shared: Vec<_> = (0..4)
        .flat_map(|n| table.layer_limits(n))
        .flatten()
        .filter(|limit| limit.copies == 2)
        .collect();
    assert!(
        shared
            .iter()
            .any(|a| shared.iter().filter(|b| b.cue == a.cue).count() > 1),
        "{shared:?}"
    );
    let gearbox = zone.gearbox();
    for team in TEAMS {
        let n = gearbox_ship_number(team).expect("a 2048 team");
        assert_eq!(gearbox.band_cues(n), 0, "{team}");
        let pair = gearbox
            .zone_pair(n)
            .unwrap_or_else(|| panic!("{team}: no Zone pair: {report:#?}"));
        for cue in pair {
            let shape = cue.shape();
            assert_eq!(shape.len(), 2, "{team}: {shape:?}");
            assert_eq!((shape[0].0, shape[1].0), (90, 270), "{team}: {shape:?}");
            assert!(shape[0].1 < shape[1].1, "{team}: {shape:?}");
            // The bank allows two copies of each, cutting the quietest.
            for limits in cue.limits() {
                assert_eq!(limits.len(), 1, "{team}: {limits:?}");
                assert_eq!(
                    (limits[0].copies, limits[0].cut_quietest),
                    (2, true),
                    "{team}"
                );
            }
        }
    }
}

/// A craft held on the pedal past cruise, crossfade alone or with its gearbox,
/// as the RMS of the last second.
fn cruise(banks: &Banks, with_gearbox: bool) -> (f32, Vec<GearboxAction>) {
    let team = r"Feisar2048\3";
    let table = banks.xfade_team(team).expect("the feisar table");
    let mut mixer = Mixer::new(SAMPLE_RATE);
    mixer.grow_pool(oag_audio::mixer::HD_VOICES);
    let mut xfade = XfadeCraft::new(table);
    let mut gearbox = with_gearbox.then(|| {
        GearboxCraft::new(banks.gearbox(), gearbox_ship_number(team).expect("feisar"))
            .expect("the feisar gearbox")
    });
    let mut rng = Rng::new(1);
    let mut posted = Vec::new();
    let mut out = Vec::new();
    // Two seconds at rest, then pedal down and up to 600 km/h over three more.
    const REST: usize = 2 * TICK_HZ as usize;
    const TOTAL: usize = 60 * TICK_HZ as usize;
    for n in 0..TOTAL {
        let held = n >= REST;
        let kmh = if held {
            (600.0 * (n - REST) as f32 / (3.0 * TICK_HZ as f32)).min(600.0)
        } else {
            0.0
        };
        let speed_field = kmh * oag_core::math::SPEED_FIELD_GAIN;
        let pedal = if held { 100.0 } else { 0.0 };
        xfade.tick(
            &mut mixer,
            XfadeInputs {
                speed_field,
                class: Some(SpeedClass::FLASH),
                ..XfadeInputs::default()
            },
            true,
            [0.0; 3],
            &ears(),
            false,
            1.0 / TICK_HZ as f32,
        );
        if let Some(gearbox) = &mut gearbox {
            posted.extend(gearbox.tick(
                &mut mixer,
                &mut rng,
                GearboxInputs {
                    speed_field,
                    pedal,
                    lean: 0.0,
                    player: true,
                    racing: true,
                    finished: false,
                    zone: 0,
                    internal: false,
                    reversing: false,
                    height: 4.0,
                    lands: true,
                    accel_over: false,
                    decel_over: false,
                },
                true,
                GearboxPlace {
                    position: [0.0; 3],
                    bus: oag_audio::Bus::Sfx,
                    range: None,
                },
                &ears(),
            ));
        }
        let mut frame = Vec::new();
        mixer.render_tick(TICK_HZ, &mut frame);
        if n >= TOTAL - 20 * TICK_HZ as usize {
            out.extend(frame);
        }
    }
    let rms = (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt();
    (rms, posted)
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn at_cruise_the_gearbox_sounds_where_the_crossfade_alone_does_not() {
    let Some((banks, _)) = load(false) else {
        return;
    };
    let (without, _) = cruise(&banks, false);
    let (with, posted) = cruise(&banks, true);
    println!("cruise RMS: crossfade {without:.5}, with gearbox {with:.5}");
    assert!(with > 0.005, "the gearbox is silent at cruise: {with}");
    assert!(
        with > 5.0 * without,
        "no louder than the crossfade: {with} vs {without}"
    );
    let gears: Vec<u8> = posted
        .iter()
        .filter_map(|a| match a {
            GearboxAction::Start(band) if band.accel => Some(band.gear),
            _ => None,
        })
        .collect();
    println!("acc gears posted: {gears:?}");
    // Low, Mid, High, High, vHigh, then High and vHigh alternate.
    assert!(gears.starts_with(&[1, 2, 3, 4, 5, 4, 5]), "{gears:?}");
}

/// Two renders of one lift-off, with and without the cue the box posts on a Dec start, and
/// the frame that start fell on. The craft holds the pedal for three seconds, then lets go.
fn lift_off(gearbox: &Arc<oag_sound::sfx::GearboxSet>) -> (Vec<f32>, usize) {
    let mut mixer = Mixer::new(SAMPLE_RATE);
    mixer.grow_pool(oag_audio::mixer::HD_VOICES);
    let mut craft = GearboxCraft::new(Arc::clone(gearbox), 1).expect("the feisar gearbox");
    let mut rng = Rng::new(1);
    let mut out = Vec::new();
    let mut dec = None;
    for n in 0..5 * TICK_HZ {
        let held = (60..240).contains(&n);
        let posted = craft.tick(
            &mut mixer,
            &mut rng,
            GearboxInputs {
                speed_field: if n < 60 { 0.0 } else { 900.0 },
                pedal: if held { 100.0 } else { 0.0 },
                lean: 0.0,
                player: true,
                racing: true,
                finished: false,
                zone: 0,
                internal: false,
                reversing: false,
                height: 4.0,
                lands: true,
                accel_over: false,
                decel_over: false,
            },
            true,
            GearboxPlace {
                position: [0.0; 3],
                bus: oag_audio::Bus::Sfx,
                range: None,
            },
            &ears(),
        );
        if dec.is_none() && posted.contains(&GearboxAction::Shot(GearboxShot::Gear)) {
            dec = Some(out.len());
        }
        mixer.render_tick(TICK_HZ, &mut out);
    }
    (out, dec.expect("the lift-off started no Dec pair"))
}

#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_lift_off_is_heard_through_ship_gear_and_nothing_before_it_changes() {
    let Some((banks, _)) = load(false) else {
        return;
    };
    let with = banks.gearbox();
    let without = Arc::new(with.without(GearboxShot::Gear));
    let ((heard, dec), (muted, _)) = (lift_off(&with), lift_off(&without));
    let diff: Vec<f32> = heard.iter().zip(&muted).map(|(a, b)| a - b).collect();
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    assert!(dec > 0 && diff[..dec].iter().all(|&d| d == 0.0));
    // A tenth of a second of two output channels: the cue is about as long.
    let window = dec..dec + SAMPLE_RATE as usize / 5;
    let (cue, rest) = (rms(&diff[window.clone()]), rms(&muted[window]));
    println!("Ship_Gear at the Dec start: rms {cue:.5} over {rest:.5} without it");
    assert!(cue > 0.002, "Ship_Gear is silent on a Dec start: {cue}");
}
