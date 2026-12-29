//! One-shots are levelled every tick from where their emitter is, in the range the title's call
//! sites give it, and end for good when it leaves that range: 2048 and HD/Fury read theirs from
//! `GlobalAudioConfig.xml`, Pulse and Pure write one radius per site
//! (`docs/ghidra/functions/vita-2048-eu-v104/emitter-range.md`,
//! `docs/ghidra/functions/ps3-hdfury-eu/emitter-range.md`,
//! `docs/ghidra/functions/psp-pulse-usa/emitter-range.md`,
//! `docs/ghidra/functions/psp-pure-usa/emitter-range.md`).
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package or a disc image.

use oag_core::math::Vec3;
use oag_gameplay::cue::{ContactCue, ContactSurface, Cue, CueEvent};
use oag_sound::sfx::{Banks, RaceFrame};
use oag_tables::weapons::Weapon;
use oag_title::{EmitterRanges, RangeSource};
use oag_weapons::projectile::{Projectile, Projectiles};

const SOURCE: &str = "data/extracted/vita/PCSF00007";
const HD: &str = "hdfury-ps3-eu-dec.iso";
const PULSE: &str = "pulse-psp-eu.chd";
const PURE: &str = "pure-psp-eu.chd";

/// The entry a title's ranges are authored in.
fn file(table: &EmitterRanges) -> &'static str {
    match table.source {
        RangeSource::File(name) => name,
        RangeSource::Executable { .. } => panic!("this title ships one"),
    }
}

/// A PSP title's race banks, with its emitter ranges or without them.
fn psp_sounds(image: &str, ranged: bool) -> Option<Banks> {
    let path = oag_testdata::image(image)?;
    let opened =
        oag_source::title::open_source(&path.display().to_string(), Vec::new(), Vec::new())
            .expect("opening the source");
    let banks = opened.title.race.sounds;
    let tick = opened
        .title
        .race
        .zone_announcer
        .map_or(oag_title::SequenceTick::Unknown, |zone| zone.tick);
    let mut archives = opened.archives;
    let mut sounds = Banks::load(&mut archives, banks, false, tick);
    if opened.title.destroyed.value.sound.has_blasts() {
        sounds.load_named(
            &mut archives,
            banks.ship,
            tick,
            &[
                (Cue::ShipExplosionSmall, "EXPLSMALL"),
                (Cue::ShipExplosion, "EXPLBIG"),
                (Cue::ShipExplosionSmallPlayer, "EXPLSMALL_PC"),
                (Cue::ShipExplosionPlayer, "EXPLBIG_PC"),
            ],
        );
    }
    if ranged {
        let table = banks.emitter_ranges.expect("an emitter table");
        assert!(
            matches!(table.source, RangeSource::Executable { .. }),
            "the title ships no range file"
        );
        sounds.set_emitter_ranges(table, "");
    }
    Some(sounds)
}

/// HD's race banks, with the title's emitter ranges or without them.
fn hd_sounds(ranged: bool) -> Option<Banks> {
    let path = oag_testdata::image(HD)?;
    let opened =
        oag_source::title::open_source(&path.display().to_string(), Vec::new(), Vec::new())
            .expect("opening the source");
    let banks = opened.title.race.sounds;
    let mut archives = opened.archives;
    let mut sounds = Banks::load(&mut archives, banks, false, oag_title::SequenceTick::Ps3);
    sounds.load_detonator(&mut archives, banks, oag_title::SequenceTick::Ps3);
    if ranged {
        let table = banks.emitter_ranges.expect("HD's emitter table");
        let text = archives.read_name(file(table)).expect("the config reads");
        sounds.set_emitter_ranges(table, &String::from_utf8_lossy(&text));
    }
    Some(sounds)
}

/// The weapon and contact cues, with the authored ranges or without them.
fn sounds(ranged: bool) -> Option<Banks> {
    let source = oag_testdata::exact(SOURCE)?.display().to_string();
    let mut archives = oag_2048::open(&source).expect("open");
    let banks = oag_2048::race::SOUND_BANKS;
    let mut sounds = Banks::default();
    sounds.load_hashed_contact_cues(&mut archives, banks.hashed_contact_cues.expect("a table"));
    sounds.load_hashed_cues(&mut archives, banks.hashed_cues.expect("a table"));
    if ranged {
        let table = banks.emitter_ranges.expect("a table");
        let text = archives.read_name(file(table)).expect("the config reads");
        sounds.set_emitter_ranges(table, &String::from_utf8_lossy(&text));
    }
    Some(sounds)
}

/// Every pair is the disc's: `ShipEngine` and `RocketHit` are nowhere near the compiled 30 and
/// 300, and `LeachFire` and the rest are read by the name each call site's index stands for.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn every_cue_is_heard_in_the_range_the_disc_authors_for_its_call_site() {
    let Some(sounds) = sounds(true) else {
        return;
    };
    let want = [
        (Cue::Rocket, 25.0, 300.0),
        (Cue::RocketTravel, 25.0, 300.0),
        (Cue::RocketHitWall, 150.0, 800.0),
        (Cue::RocketHitShip, 150.0, 800.0),
        (Cue::Missile, 25.0, 300.0),
        (Cue::MissileTravel, 25.0, 300.0),
        (Cue::Plasma, 25.0, 300.0),
        (Cue::PlasmaTravel, 25.0, 300.0),
        (Cue::PlasmaHitShip, 25.0, 300.0),
        (Cue::Cannon, 35.0, 125.0),
        (Cue::CannonHeavy, 35.0, 125.0),
        (Cue::CannonHitWall, 70.0, 700.0),
        (Cue::CannonHitShip, 70.0, 700.0),
        (Cue::QuakeLaunch, 35.0, 125.0),
        (Cue::QuakeHit, 35.0, 125.0),
        (Cue::QuakeTravel, 75.0, 500.0),
        (Cue::Leach, 35.0, 125.0),
        (Cue::LeachFail, 35.0, 125.0),
        (Cue::LeachAttach, 25.0, 300.0),
        (Cue::LeachEnergy, 50.0, 600.0),
        (Cue::MissileHitShip, 150.0, 900.0),
        (Cue::MissileExpire, 150.0, 900.0),
        (Cue::ShurikenLaunch, 35.0, 125.0),
        (Cue::ShurikenTravel, 30.0, 450.0),
        (Cue::Repulsor, 35.0, 125.0),
        (Cue::MineLaunch, 35.0, 125.0),
        (Cue::Shield, 35.0, 125.0),
        (Cue::Turbo, 35.0, 125.0),
        (Cue::Collision, 35.0, 125.0),
        (Cue::CollisionShield, 35.0, 125.0),
        (Cue::Grind, 35.0, 125.0),
        (Cue::GrindShield, 35.0, 125.0),
    ];
    for (cue, inner, outer) in want {
        let got = sounds.range(cue).map(|range| range.distances());
        assert_eq!(got, Some((inner, outer)), "{cue:?}");
    }
    let engine = sounds.engine_range().expect("a range").distances();
    assert_eq!(engine, (35.0, 125.0));
    // The curve is a straight line: `<Gamma>` is 1 where the executable compiles 1.7.
    let half = sounds.range(Cue::Cannon).unwrap().level(80.0, 1.0);
    assert_eq!(half, Some(127.0 / 255.0));
}

/// v1.04 re-ships the file; the copy a race reads is the patched one.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_ranges_are_the_patched_copys() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    let mut archives = oag_2048::open(&source.display().to_string()).expect("open");
    let config = file(oag_2048::race::SOUND_BANKS.emitter_ranges.unwrap());
    let text = archives.read_name(config).expect("the config reads");
    let radii = oag_tables::audio_config::emitter_radii(&String::from_utf8_lossy(&text));
    assert_eq!(radii.len(), 34);
    let pc = radii.iter().find(|row| row.name == "ShipExplodePC");
    let pc = pc.expect("a row");
    assert_eq!(
        (pc.inner, pc.outer),
        (75.0, 400.0),
        "the base copy's is 300, 600"
    );
}

/// One scene of sound: what slot 1's craft does and, with one, its rocket.
#[derive(Clone, Copy)]
struct Scene {
    cue: Cue,
    /// The craft that raises it; slot 0 is the player's.
    slot: usize,
    /// How far the player's craft is from the ear.
    player: f32,
    /// How far slot 1 is from the ear at `t` seconds.
    craft: fn(f32) -> f32,
    /// How far to the right of the ear both craft are.
    side: f32,
    /// Whether the player looks from inside their craft.
    cockpit: bool,
    /// How far its rocket is, until it ends.
    rocket: Option<fn(f32) -> Option<f32>>,
}

/// The level of each 100 ms of `scene`, and how long it sounds in milliseconds.
fn hear(sounds: &Banks, scene: &Scene, name: &str) -> (Vec<f32>, usize) {
    let (samples, rate) = mix(sounds, scene, name);
    let levels = samples
        .chunks(rate / 10 * 2)
        .map(|w| (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt())
        .collect();
    let end = samples.iter().rposition(|s| s.abs() > 0.5 / 32_768.0);
    (levels, end.map_or(0, |at| at / 2 * 1_000 / rate))
}

/// `scene`'s mix, interleaved stereo, and its sample rate.
fn mix(sounds: &Banks, scene: &Scene, name: &str) -> (Vec<f32>, usize) {
    mix_with(sounds, scene, name, false)
}

/// [`mix`], with `crowd` six more craft standing where the player's does.
fn mix_with(sounds: &Banks, scene: &Scene, name: &str, crowd: bool) -> (Vec<f32>, usize) {
    mix_posting(
        sounds,
        scene,
        name,
        crowd,
        Default::default(),
        &mut |_, _| None,
    )
}

/// [`mix_with`], where `post` adds cues to the scene's own at each tick and sees the audio.
fn mix_posting(
    sounds: &Banks,
    scene: &Scene,
    name: &str,
    crowd: bool,
    local_seats: [bool; oag_gameplay::MAX_SHIPS],
    post: &mut dyn FnMut(usize, &oag_sound::Audio) -> Option<CueEvent>,
) -> (Vec<f32>, usize) {
    const TICKS: usize = 5 * 60;
    let dir = oag_testdata::scratch::dir("emitter-ranges-2048");
    let wav = std::env::var_os("OAG_EMITTER_RANGES_WAV").map_or_else(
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
    let (emitters, announcer, class_announcer) = Default::default();
    for tick in 0..TICKS {
        let t = tick as f32 / 60.0;
        let mut craft = [None; oag_gameplay::MAX_SHIPS];
        craft[0] = Some((Vec3::new(scene.side, 0.0, -scene.player), 0.0));
        craft[1] = Some((Vec3::new(scene.side, 0.0, -(scene.craft)(t)), 0.0));
        if crowd {
            for other in craft.iter_mut().skip(2) {
                *other = Some((Vec3::new(scene.side, 0.0, -scene.player), 0.0));
            }
        }
        let mut projectiles = Projectiles::new();
        if let Some(at) = scene.rocket.and_then(|rocket| rocket(t)) {
            projectiles.slots[0] = Projectile {
                kind: Some(Weapon::Rocket),
                owner: 1,
                position: Vec3::new(0.0, 0.0, -at),
                lifetime: 10.0 - t,
                ..projectiles.slots[0]
            };
        }
        let cues = (tick == 0).then(|| match scene.cue {
            Cue::Collision | Cue::CollisionShield | Cue::Grind | Cue::GrindShield => {
                CueEvent::contact(
                    scene.cue,
                    scene.slot,
                    ContactCue {
                        severity: 1,
                        surface: ContactSurface::Track,
                        volume: 0.5,
                    },
                )
            }
            cue => CueEvent::new(cue, scene.slot),
        });
        audio.race_tick(RaceFrame {
            banks: sounds,
            emitters: &emitters,
            announcer: &announcer,
            class_announcer: &class_announcer,
            cues: cues.into_iter().chain(post(tick, &audio)).collect(),
            mod_sounds: Vec::new(),
            mod_loops: Vec::new(),
            announcements: Vec::new(),
            class_announcements: Vec::new(),
            listener: oag_audio::Listener::at_origin(),
            craft,
            mod_craft: craft,
            slot_teams: Default::default(),
            player_slot: 0,
            local_seats,
            throttle: 0.0,
            thrusts: Default::default(),
            leans: Default::default(),
            zones: Default::default(),
            reversing: false,
            ground_heights: [4.0; oag_gameplay::MAX_SHIPS],
            landing_cue: true,
            speed_class: None,
            internal_view: scene.cockpit,
            projectiles: &projectiles,
            running: true,
            shielded: Default::default(),
            exploding: false,
            energy: 100.0,
            air_brakes: Default::default(),
            autopilot_active: false,
            thrust_gated: false,
            sight: oag_race::sight::State::Absent,
            quake_points: [None; 2],
            leach_beams: Default::default(),
        });
        audio.tick();
    }
    audio.finish().expect("writing the dump");
    let file = std::fs::read(&wav).expect("the dump");
    let samples: Vec<f32> = file[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32_768.0)
        .collect();
    let rate = audio.output().sample_rate() as usize;
    (samples, rate)
}

/// The same scene with the law and without it, printed for a reader.
fn pair(scene: &Scene, name: &str) -> Option<[(Vec<f32>, usize); 2]> {
    let with = hear(&sounds(true)?, scene, &format!("{name}-after"));
    let without = hear(&sounds(false)?, scene, &format!("{name}-before"));
    println!("{name}: {} ms, {} ms without the law", with.1, without.1);
    for (at, (with, without)) in with.0.iter().zip(&without.0).enumerate() {
        if with.max(*without) > 0.0 {
            println!("  {:4} ms  {with:.5}  {without:.5}", at * 100);
        }
    }
    Some([with, without])
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_rocket_that_flies_away_is_silent_past_three_hundred() {
    // The travel loop is what rings longest here. 140 units a second away from the ear, as a rocket does from the craft that fired it.
    let away = Scene {
        cue: Cue::Rocket,
        slot: 1,
        player: 0.0,
        side: 0.0,
        cockpit: false,
        craft: |_| 10.0,
        rocket: Some(|t| Some(10.0 + 140.0 * t)),
    };
    let Some([with, without]) = pair(&away, "rocket-away") else {
        return;
    };
    // 300 units are reached 2.07 s in.
    assert!((1_900..2_200).contains(&with.1), "{} ms", with.1);
    assert!(without.1 > with.1, "{} ms without", without.1);
}

/// So fast that the range ends inside the launch shot, which then is what would ring on.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_launch_rides_its_rocket_and_ends_with_it_out_of_range() {
    let fast = Scene {
        cue: Cue::Rocket,
        slot: 1,
        player: 0.0,
        side: 0.0,
        cockpit: false,
        craft: |_| 10.0,
        rocket: Some(|t| Some(10.0 + 1_000.0 * t)),
    };
    let Some([with, without]) = pair(&fast, "rocket-fast") else {
        return;
    };
    // 300 units are reached 290 ms in.
    assert!((250..400).contains(&with.1), "{} ms", with.1);
    assert!(without.1 > with.1 + 200, "{} ms without", without.1);
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_rival_that_fires_and_drives_off_is_silent_past_a_hundred_and_twenty_five() {
    for (cue, name) in [
        (Cue::QuakeLaunch, "rival-quake"),
        (Cue::Cannon, "rival-cannon"),
    ] {
        let off = Scene {
            cue,
            slot: 1,
            player: 0.0,
            side: 0.0,
            cockpit: false,
            craft: |t| 20.0 + 100.0 * t,
            rocket: None,
        };
        let Some([with, without]) = pair(&off, name) else {
            return;
        };
        // 125 units are reached 1.05 s in.
        assert!(with.1 < 1_150, "{name}: {} ms", with.1);
        assert!(with.1 <= without.1);
        let near = Scene {
            craft: |_| 20.0,
            ..off
        };
        let [with, without] = pair(&near, &format!("{name}-near")).unwrap();
        assert_eq!(with.1, without.1, "{name}: one that stays near plays out");
    }
}

/// Inside the range the whole time: it plays out, and its level goes down with the distance.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_rival_that_stays_in_range_plays_out_and_follows_the_distance() {
    let drifting = Scene {
        cue: Cue::QuakeLaunch,
        slot: 1,
        player: 0.0,
        side: 0.0,
        cockpit: false,
        craft: |t| (30.0 + 50.0 * t).min(115.0),
        rocket: None,
    };
    let Some([with, _]) = pair(&drifting, "rival-drifting") else {
        return;
    };
    let standing = Scene {
        craft: |_| 30.0,
        ..drifting
    };
    let [still, _] = pair(&standing, "rival-standing").unwrap();
    assert!(with.1 + 100 > still.1, "{} of {} ms", with.1, still.1);
    // From 1.2 s on the one that stands still is below the mixer's limiter, so the two compare.
    // Between 90 and 107.5 units of 35 to 125 the line falls from 0.39 to 0.19.
    for at in 12..=15 {
        let distance = 30.0 + 50.0 * (at as f32 / 10.0 + 0.05);
        let line = 1.0 - (distance - 35.0) / 90.0;
        let heard = with.0[at] / still.0[at];
        assert!(
            (heard - line).abs() < 0.02,
            "{heard} for {line} at {distance}"
        );
    }
}

/// A destroyed craft is heard exploding (`Ship_PlayDestroyExplosion`, `0x811bc2bc`): the
/// player's `EXPLBIG_PC` goes to the manager, at full level and centred wherever the camera
/// has cut to, and a rival's `EXPLBIG` rides its hull on `ShipExplodeNPC`, 300 to 700.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_destroyed_craft_is_heard_exploding_the_players_dry_and_a_rivals_in_its_range() {
    let blast = |cue, slot, player: f32, rival: fn(f32) -> f32| Scene {
        cue,
        slot,
        player,
        side: 0.0,
        cockpit: false,
        craft: rival,
        rocket: None,
    };
    let (Some(ranged), Some(plain)) = (sounds(true), sounds(false)) else {
        return;
    };
    for cue in [
        Cue::ShipExplosionPlayer,
        Cue::ShipExplosion,
        Cue::ShipOnFire,
    ] {
        println!("{cue:?} {}", ranged.voices_available(cue));
    }
    for line in ranged
        .report
        .iter()
        .filter(|l| l.contains("EXPLBIG") || l.contains("SHIP_"))
    {
        println!("{line}");
    }
    // A bank remembers what it last drew, so every play gets its own.
    let fresh = || sounds(true).expect("the package");
    let level = |sounds: &Banks, scene: &Scene, name: &str| {
        let heard = hear(sounds, scene, name);
        println!(
            "{name}: {} ms, peak {:.4}",
            heard.1,
            heard.0.iter().fold(0.0, |a: f32, b| a.max(*b))
        );
        heard
    };
    // The player's own: the same wherever the camera is.
    let near = level(
        &fresh(),
        &blast(Cue::ShipExplosionPlayer, 0, 5.0, |_| 5.0),
        "player-near",
    );
    let far = level(
        &fresh(),
        &blast(Cue::ShipExplosionPlayer, 0, 5_000.0, |_| 5.0),
        "player-far",
    );
    assert!(near.1 > 500, "the player's blast is silent: {} ms", near.1);
    assert_eq!(near.0, far.0, "the player's blast follows the distance");
    // A rival's: near, at mid range, past the outer 700.
    let mut peaks = Vec::new();
    for (name, at) in [
        ("rival-near", 20.0),
        ("rival-mid", 500.0),
        ("rival-past", 800.0),
    ] {
        let scene = blast(
            Cue::ShipExplosion,
            1,
            0.0,
            if at == 20.0 {
                |_| 20.0
            } else if at == 500.0 {
                |_| 500.0
            } else {
                |_| 800.0
            },
        );
        let heard = level(&fresh(), &scene, name);
        peaks.push(heard.0.iter().fold(0.0, |a: f32, b| a.max(*b)));
        if at > 700.0 {
            assert_eq!(heard.1, 0, "a rival past 700 is heard");
        } else {
            assert!(heard.1 > 500, "{name} is silent");
        }
    }
    // 500 units of 300 to 700 is half level.
    let ratio = peaks[1] / peaks[0];
    assert!((0.45..0.55).contains(&ratio), "not half at 500: {peaks:?}");
    // Without the table a craft's own radius (200) would end it well before 500.
    let unranged = level(
        &plain,
        &blast(Cue::ShipExplosion, 1, 0.0, |_| 500.0),
        "rival-mid-before",
    );
    assert_eq!(
        unranged.1, 0,
        "the control is heard at 500 without the table"
    );
}

/// RMS of the left and of the right channel over the whole mix.
fn channels(samples: &[f32]) -> [f32; 2] {
    let pairs = samples.as_chunks::<2>().0;
    std::array::from_fn(|side| {
        (pairs.iter().map(|p| p[side] * p[side]).sum::<f32>() / pairs.len() as f32).sqrt()
    })
}

/// The local player's contacts are posted to the manager (`0x81263db8`, from `FUN_811c5c3a`):
/// full level and centred wherever the craft is. A rival's ride its emitter.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_players_own_contacts_are_centred_and_a_rivals_are_placed() {
    if sounds(true).is_none() {
        return;
    }
    for cue in [
        Cue::Collision,
        Cue::CollisionShield,
        Cue::Grind,
        Cue::GrindShield,
    ] {
        let heard = |slot, ahead: f32, side: f32| {
            let scene = Scene {
                cue,
                slot,
                player: ahead,
                craft: if ahead > 50.0 { |_| 100.0 } else { |_| 10.0 },
                side,
                cockpit: false,
                rocket: None,
            };
            // A bank remembers what it last drew, so every play gets its own.
            let sounds = sounds(true).expect("the package");
            channels(&mix(&sounds, &scene, "contact").0)
        };
        let own = heard(0, 10.0, 20.0);
        println!("{cue:?} own at the side: {own:?}");
        assert!(own[0] > 0.0, "{cue:?} is silent");
        assert_eq!(own[0], own[1], "{cue:?}: the player's own is off centre");
        assert_eq!(own, heard(0, 5_000.0, 20.0), "{cue:?} follows the distance");
        // A rival posts `.COLLISIONS` alone.
        if cue == Cue::Collision {
            let ahead = heard(1, 10.0, 0.0);
            let right = heard(1, 10.0, 20.0);
            let far = heard(1, 100.0, 0.0);
            println!("rival ahead {ahead:?}, right {right:?}, far {far:?}");
            assert!(
                right[1] > right[0] * 1.5,
                "a rival is not placed: {right:?}"
            );
            assert!(
                far[0] < ahead[0] * 0.5,
                "a rival does not fall with distance"
            );
            // Centred without an emitter is 3 dB over the pan law's centre of a placed one.
            let gain = own[0] / ahead[0];
            assert!((1.3..1.5).contains(&gain), "{gain}");
        }
    }
}

/// From inside the craft its own emitter holds perspective 0, so the player's Cannon keys the
/// pair hard to each side where the outside camera has it at 30 and 330 degrees. A rocket is on
/// an emitter of its own, which holds 0 from either camera.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_cockpit_hears_its_own_crafts_cues_as_the_craft_emitter_holds_them() {
    if sounds(true).is_none() {
        return;
    }
    let heard = |cue, slot, cockpit| {
        let scene = Scene {
            cue,
            slot,
            player: 10.0,
            craft: |_| 10.0,
            side: 0.0,
            cockpit,
            rocket: None,
        };
        let sounds = sounds(true).expect("the package");
        mix(&sounds, &scene, "cockpit").0
    };
    assert_ne!(heard(Cue::Cannon, 0, false), heard(Cue::Cannon, 0, true));
    assert_eq!(heard(Cue::Cannon, 1, false), heard(Cue::Cannon, 1, true));
    assert_eq!(heard(Cue::Rocket, 0, false), heard(Cue::Rocket, 0, true));
}

/// The pairs are the file's `<Stereo>` ones, taken from the row the executable's table holds in
/// the slot each call site reads: the craft's emitter is in `GenericLarge`'s, not `ShipEngine`'s.
#[test]
#[ignore = "needs the HD image in data/images/"]
fn every_hd_cue_is_heard_in_the_row_its_call_site_reads() {
    let Some(sounds) = hd_sounds(true) else {
        return;
    };
    let want = [
        (Cue::Rocket, 0.0, 200.0),
        (Cue::RocketTravel, 0.0, 200.0),
        (Cue::RocketHitShip, 150.0, 800.0),
        (Cue::MissileExpire, 150.0, 800.0),
        (Cue::PlasmaHitWall, 100.0, 800.0),
        (Cue::CannonHitWall, 40.0, 200.0),
        (Cue::QuakeTravel, 75.0, 400.0),
        (Cue::Cannon, 30.0, 450.0),
        (Cue::QuakeLaunch, 30.0, 450.0),
        (Cue::Shield, 30.0, 450.0),
        (Cue::LeachAttach, 30.0, 450.0),
        (Cue::Turbo, 30.0, 450.0),
        (Cue::LeachEnergy, 25.0, 150.0),
        (Cue::MineExplosion, 5.0, 200.0),
        (Cue::BombExplosion, 55.0, 400.0),
        (Cue::ShipExplosion, 30.0, 300.0),
    ];
    for (cue, inner, outer) in want {
        let got = sounds.range(cue).map(|range| range.distances());
        assert_eq!(got, Some((inner, outer)), "{cue:?}");
    }
    assert_eq!(sounds.range(Cue::ShipExplosionPlayer), None);
    // `<Gamma><Global>` 1.5: half the way out is above half level.
    let half = sounds.range(Cue::RocketHitShip).unwrap().level(475.0, 1.0);
    assert_eq!(half, Some((127.0_f32 / 255.0).powf(1.0 / 1.5)));
}

/// The acceptance: a shot from a craft that flies away gets quieter and ends out of range, one
/// whose craft stays near plays out.
#[test]
#[ignore = "needs the HD image in data/images/"]
fn an_hd_shot_follows_its_craft_and_ends_out_of_range() {
    for (cue, name) in [(Cue::QuakeLaunch, "hd-quake"), (Cue::Cannon, "hd-cannon")] {
        let away = Scene {
            cue,
            slot: 1,
            player: 0.0,
            side: 0.0,
            cockpit: false,
            // 450 units are reached 0.86 s in.
            craft: |t| 20.0 + 500.0 * t,
            rocket: None,
        };
        let (Some(with), Some(without)) = (hd_sounds(true), hd_sounds(false)) else {
            return;
        };
        let after = hear(&with, &away, &format!("{name}-after"));
        let before = hear(&without, &away, &format!("{name}-before"));
        println!("{name}: {} ms, {} ms without the law", after.1, before.1);
        for (at, (a, b)) in after.0.iter().zip(&before.0).enumerate().take(20) {
            println!("  {:4} ms  {a:.5}  {b:.5}", at * 100);
        }
        assert!(after.1 < 960, "{name}: {} ms", after.1);
        let near = Scene {
            craft: |_| 20.0,
            ..away
        };
        let stays = hear(&hd_sounds(true).unwrap(), &near, &format!("{name}-near"));
        assert!(stays.1 >= after.1, "{name}: {} of {} ms", after.1, stays.1);
        // From 0.6 to 0.8 s the craft is 320 to 420 units away: well below the near one.
        for at in [6, 7] {
            assert!(
                after.0[at] < stays.0[at] * 0.75,
                "{name} at {at}: {} against {} standing",
                after.0[at],
                stays.0[at]
            );
        }
    }
}

/// HD's rocket has no range of its own in flight: `SoundEmitter_Init`'s 0 to 200.
#[test]
#[ignore = "needs the HD image in data/images/"]
fn an_hd_rocket_that_flies_away_is_silent_past_two_hundred() {
    let away = Scene {
        cue: Cue::Rocket,
        slot: 1,
        player: 0.0,
        side: 0.0,
        cockpit: false,
        craft: |_| 10.0,
        rocket: Some(|t| Some(10.0 + 400.0 * t)),
    };
    let Some(sounds) = hd_sounds(true) else {
        return;
    };
    let heard = hear(&sounds, &away, "hd-rocket-after");
    // 200 units are reached 0.48 s in.
    assert!((300..600).contains(&heard.1), "{} ms", heard.1);
}

/// The ships' own curve: gamma 1.2 with one craft audible, 0.8 with all eight, so the same shot
/// heard from the same distance is quieter in a crowd.
#[test]
#[ignore = "needs the HD image in data/images/"]
fn an_hd_craft_shot_is_quieter_in_a_crowd() {
    let level = |crowd: bool| {
        let sounds = hd_sounds(true)?;
        let scene = Scene {
            cue: Cue::QuakeLaunch,
            slot: 1,
            player: 0.0,
            side: 0.0,
            cockpit: false,
            craft: |_| 200.0,
            rocket: None,
        };
        let (samples, _) = mix_with(&sounds, &scene, "hd-crowd", crowd);
        Some(samples.iter().map(|s| s * s).sum::<f32>())
    };
    let (Some(alone), Some(crowd)) = (level(false), level(true)) else {
        return;
    };
    assert!(crowd < alone * 0.9, "{crowd} of {alone}");
}

/// `SPEEDUPPAD` takes its three copies on HD, cutting the oldest; the player's own is neither
/// counted nor cut.
#[test]
#[ignore = "needs the HD image in data/images/"]
fn an_hd_rivals_speed_pad_never_cuts_the_players() {
    let Some(sounds) = hd_sounds(true) else {
        return;
    };
    // Voices sounding after `slots` cross a pad, two ticks apart.
    let voices = |slots: &[usize]| {
        let scene = Scene {
            cue: Cue::SpeedupPad,
            slot: 0,
            player: 0.0,
            side: 0.0,
            cockpit: false,
            craft: |_| 20.0,
            rocket: None,
        };
        let mut heard = 0;
        // The scene's own post is the player's, at tick 0.
        mix_posting(
            &sounds,
            &scene,
            "hd-pads",
            true,
            Default::default(),
            &mut |tick, audio| {
                if tick == 2 * slots.len() + 2 {
                    heard = audio.output().with_mixer(|mixer| mixer.active_voices());
                }
                (tick % 2 == 0)
                    .then(|| slots.get((tick / 2).wrapping_sub(1)))
                    .flatten()
                    .map(|&slot| CueEvent::new(Cue::SpeedupPad, slot))
            },
        );
        heard
    };
    let players = voices(&[]);
    let one = voices(&[1]) - players;
    assert!(players > 0 && one > 0, "{players} and {one}");
    assert_eq!(voices(&[1, 2, 3, 4, 5]), players + 3 * one);
}

/// Voices sounding once the player's pad and then each of `slots`' have been raised, two ticks
/// apart, with `local_seats` flown at this machine.
fn pad_voices(
    sounds: &Banks,
    slots: &[usize],
    local_seats: [bool; oag_gameplay::MAX_SHIPS],
) -> usize {
    let scene = Scene {
        cue: Cue::SpeedupPad,
        slot: 0,
        player: 0.0,
        side: 0.0,
        cockpit: false,
        craft: |_| 20.0,
        rocket: None,
    };
    let mut heard = 0;
    // The scene's own post is the player's, at tick 0.
    mix_posting(
        sounds,
        &scene,
        "pads",
        true,
        local_seats,
        &mut |tick, audio| {
            if tick == 2 * slots.len() + 2 {
                heard = audio.output().with_mixer(|mixer| mixer.active_voices());
            }
            (tick % 2 == 0)
                .then(|| slots.get((tick / 2).wrapping_sub(1)))
                .flatten()
                .map(|&slot| CueEvent::new(Cue::SpeedupPad, slot))
        },
    );
    heard
}

/// Rivals share the three copies; a second person at this machine takes none of them.
fn a_second_seats_pad_is_never_counted_or_cut(load: impl Fn() -> Option<Banks>) {
    let Some(sounds) = load() else {
        return;
    };
    let alone = [false; oag_gameplay::MAX_SHIPS];
    let mut split = alone;
    split[1] = true;
    let players = pad_voices(&sounds, &[], alone);
    let one = pad_voices(&load().unwrap(), &[2], alone) - players;
    assert!(players > 0 && one > 0, "{players} and {one}");
    let rivals = pad_voices(&load().unwrap(), &[2, 3, 4, 5], alone);
    assert_eq!(rivals, players + 3 * one, "three copies for the rivals");
    let seated = pad_voices(&load().unwrap(), &[2, 3, 4, 5, 1], split);
    assert_eq!(seated, rivals + one, "the second seat's pad is refused");
}

#[test]
#[ignore = "needs the HD image in data/images/"]
fn an_hd_second_seats_speed_pad_is_never_cut() {
    a_second_seats_pad_is_never_counted_or_cut(|| hd_sounds(true));
}

#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn a_pulse_rivals_speed_pad_takes_three_copies_and_a_seats_none() {
    a_second_seats_pad_is_never_counted_or_cut(|| psp_sounds(PULSE, true));
}

/// The local player's `_PC` blasts are posted to the manager: full and centred wherever the
/// craft is from the ear.
#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn the_pulse_players_blasts_are_heard_wherever_the_ear_is() {
    for cue in [Cue::ShipExplosionSmallPlayer, Cue::ShipExplosionPlayer] {
        let Some(sounds) = psp_sounds(PULSE, true) else {
            return;
        };
        let scene = |player: f32| Scene {
            cue,
            slot: 0,
            player,
            side: 0.0,
            cockpit: false,
            craft: |_| 20.0,
            rocket: None,
        };
        let beside = hear_alone(&sounds, PULSE, &scene(1.0), "pc-beside");
        let far = hear_alone(
            &psp_sounds(PULSE, true).unwrap(),
            PULSE,
            &scene(500.0),
            "pc-far",
        );
        assert!(beside.1 > 500, "{cue:?}: {} ms", beside.1);
        assert_eq!(beside.1, far.1, "{cue:?}: cut by distance");
        assert!(far.0[3] > beside.0[3] * 0.9, "{cue:?}: quieter far away");
    }
}

#[test]
#[ignore = "needs a Pure disc image in data/images/"]
fn a_pure_rivals_speed_pad_takes_three_copies_and_a_seats_none() {
    a_second_seats_pad_is_never_counted_or_cut(|| psp_sounds(PURE, true));
}

/// [`hear`] of `scene`'s cue alone: what the two craft's engines sound without it is taken off
/// sample by sample.
fn hear_alone(sounds: &Banks, image: &str, scene: &Scene, name: &str) -> (Vec<f32>, usize) {
    let (with, rate) = mix(sounds, scene, name);
    let ranged = sounds.range(scene.cue).is_some();
    // A held cue raised as a one-shot is dropped, so this scene posts nothing.
    let silent = Scene {
        cue: Cue::Engine,
        ..*scene
    };
    let (engines, _) = mix(
        &psp_sounds(image, ranged).unwrap(),
        &silent,
        &format!("{name}-engines"),
    );
    let alone: Vec<f32> = with.iter().zip(engines).map(|(a, b)| a - b).collect();
    let levels = alone
        .chunks(rate / 10 * 2)
        .map(|w| (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt())
        .collect();
    let end = alone.iter().rposition(|s| s.abs() > 2.0 / 32_768.0);
    (levels, end.map_or(0, |at| at / 2 * 1_000 / rate))
}

/// The acceptance: a shot from a craft that flies away gets quieter and ends out of range, one
/// whose craft stays near plays out. The player's own pad is the same with the table as without.
fn a_shot_follows_its_craft_and_ends_out_of_range(image: &str, cue: Cue, tag: &str) {
    let (Some(with), Some(without)) = (psp_sounds(image, true), psp_sounds(image, false)) else {
        return;
    };
    let away = Scene {
        cue,
        slot: 1,
        player: 0.0,
        side: 0.0,
        cockpit: false,
        // 200 units are reached 0.45 s in.
        craft: |t| 20.0 + 400.0 * t,
        rocket: None,
    };
    let after = hear_alone(&with, image, &away, &format!("{tag}-after"));
    let before = hear_alone(&without, image, &away, &format!("{tag}-before"));
    println!("{tag}: {} ms, {} ms without the law", after.1, before.1);
    for (at, (a, b)) in after.0.iter().zip(&before.0).enumerate().take(20) {
        println!("  {:4} ms  {a:.5}  {b:.5}", at * 100);
    }
    assert!(after.1 < 600, "{tag}: {} ms", after.1);
    assert!(before.1 > after.1 + 200, "{tag}: {} ms without", before.1);
    let near = Scene {
        craft: |_| 20.0,
        ..away
    };
    let stays = hear_alone(
        &psp_sounds(image, true).unwrap(),
        image,
        &near,
        &format!("{tag}-near"),
    );
    let stood = hear_alone(
        &psp_sounds(image, false).unwrap(),
        image,
        &near,
        &format!("{tag}-stood"),
    );
    assert_eq!(stays.1, stood.1, "{tag}: one that stays near plays out");
    // At 0.4 s the craft is 180 units away.
    assert!(
        after.0[4] < stays.0[4] * 0.5,
        "{tag}: {} against {} standing",
        after.0[4],
        stays.0[4]
    );
    // The player's own, ahead and to the right so that a re-placed cue shows, posted as these
    // titles post it: with no contact payload.
    let scene = Scene {
        cue: Cue::Engine,
        slot: 0,
        player: 10.0,
        side: 20.0,
        craft: |_| 20.0,
        ..away
    };
    let own = |ranged, cue: Option<Cue>| {
        mix_posting(
            &psp_sounds(image, ranged).unwrap(),
            &scene,
            &format!("{tag}-own"),
            false,
            Default::default(),
            &mut |tick, _| cue.filter(|_| tick == 1).map(|cue| CueEvent::new(cue, 0)),
        )
        .0
    };
    let engines = own(true, None);
    for cue in [Cue::SpeedupPad, Cue::Collision] {
        let with = own(true, Some(cue));
        assert!(with != engines, "{tag} {cue:?} is silent");
        assert!(
            with == own(false, Some(cue)),
            "{tag}: the player's own {cue:?} changed"
        );
    }
}

#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn a_pulse_shot_follows_its_craft_and_ends_out_of_range() {
    a_shot_follows_its_craft_and_ends_out_of_range(PULSE, Cue::QuakeLaunch, "pulse");
}

/// A destroyed rival's two blasts ride its craft and end out of range, on PSP and PS2.
#[test]
#[ignore = "needs the Pulse images in data/images/"]
fn a_pulse_rivals_blasts_follow_their_craft_and_end_out_of_range() {
    for (image, tag) in [(PULSE, "pulse-psp"), ("pulse-ps2-eu.chd", "pulse-ps2")] {
        for (cue, name) in [
            (Cue::ShipExplosionSmall, "small"),
            (Cue::ShipExplosion, "big"),
        ] {
            a_shot_follows_its_craft_and_ends_out_of_range(image, cue, &format!("{tag}-{name}"));
        }
    }
}

#[test]
#[ignore = "needs a Pure disc image in data/images/"]
fn a_pure_shot_follows_its_craft_and_ends_out_of_range() {
    a_shot_follows_its_craft_and_ends_out_of_range(PURE, Cue::Rocket, "pure");
}

#[test]
#[ignore = "needs a Pure disc image in data/images/"]
fn a_pure_crafts_small_blast_follows_it_and_ends_out_of_range() {
    a_shot_follows_its_craft_and_ends_out_of_range(PURE, Cue::ShipExplosionSmall, "pure-small");
}

/// Every cue on an emitter of its own is raised with a point: heard beside it, not past its
/// radius. The range is each call site's radius, full within a fifth of it.
fn every_cue_of_its_own_emitter_is_heard_inside_its_radius(image: &str, own: &[(Cue, f32)]) {
    let Some(sounds) = psp_sounds(image, true) else {
        return;
    };
    for &(cue, outer) in own {
        let got = sounds.range(cue).map(|range| range.distances());
        assert_eq!(got, Some((outer / 5.0, outer)), "{image} {cue:?}");
        // A title that lacks the cue in its bank has nothing to hear.
        if !sounds.voices_available(cue) {
            continue;
        }
        let posted = |post: Option<f32>| {
            let sounds = psp_sounds(image, true).unwrap();
            // The scene's own post has no point, so it is not heard.
            let scene = Scene {
                cue,
                slot: 1,
                player: 0.0,
                side: 0.0,
                cockpit: false,
                craft: |_| 10_000.0,
                rocket: None,
            };
            let (samples, _) = mix_posting(
                &sounds,
                &scene,
                "own",
                false,
                Default::default(),
                &mut |tick, _| {
                    post.filter(|_| tick == 1)
                        .map(|distance| CueEvent::at_point(cue, Vec3::new(0.0, 0.0, -distance)))
                },
            );
            samples
        };
        // The player's engine sounds in every scene, so the cue is what differs from silence.
        let silent = posted(None);
        let at = |distance| posted(Some(distance)) != silent;
        assert!(at(10.0), "{image} {cue:?} is silent beside its emitter");
        assert!(!at(outer + 5.0), "{image} {cue:?} is heard past {outer}");
    }
}

#[test]
#[ignore = "needs a Pulse disc image in data/images/"]
fn every_pulse_cue_of_its_own_emitter_is_heard_inside_its_radius() {
    every_cue_of_its_own_emitter_is_heard_inside_its_radius(
        PULSE,
        &[
            (Cue::RocketHitWall, 600.0),
            (Cue::RocketHitShip, 600.0),
            (Cue::MissileHitWall, 600.0),
            (Cue::MissileHitShip, 600.0),
            (Cue::MissileExpire, 600.0),
            (Cue::PlasmaHitWall, 600.0),
            (Cue::PlasmaHitShip, 600.0),
            (Cue::BombExplosion, 600.0),
            (Cue::CannonHitWall, 300.0),
            (Cue::CannonHitShip, 300.0),
            (Cue::MineExplosion, 300.0),
            (Cue::LeachEnergy, 300.0),
            (Cue::ShurikenHit, 300.0),
        ],
    );
}

#[test]
#[ignore = "needs a Pure disc image in data/images/"]
fn every_pure_cue_of_its_own_emitter_is_heard_inside_its_radius() {
    every_cue_of_its_own_emitter_is_heard_inside_its_radius(
        PURE,
        &[
            (Cue::RocketHitWall, 600.0),
            (Cue::RocketHitShip, 600.0),
            (Cue::MissileHitWall, 600.0),
            (Cue::MissileHitShip, 600.0),
            (Cue::PlasmaHitWall, 600.0),
            (Cue::PlasmaHitShip, 600.0),
            (Cue::BombExplosion, 600.0),
            (Cue::MineExplosion, 300.0),
        ],
    );
}
