//! Held cues played as the lists Pulse's `hud.bnk` and HD's `weapons.bnk`
//! author, against the discs: `~BLOWUP` and `~ROCKLOCK` on both, and HD's
//! `~AUTOPILOT` and travel loops.
//!
//! **`#[ignore]`d and never run in CI**: they need game content. Run with
//! `just test-data`.
//!
//! `~ROCKLOCK` is `[0x15, guard(param0 == 0), key-on +30, guard(param0 == 1),
//! key-on +15, 0x16]`: a beep every 30 master ticks while the reticle is
//! seeking and every 15 once it is locked. `~BLOWUP` is `[key-on loop, 0x15,
//! key-on, 0x1a, 0x16]`: the second waveform re-keyed every 43 ticks. Both at
//! the measured 258.4 Hz. Those are Pulse's lists; HD's, at 240 Hz, are the
//! `hd_s_` tests at the end. HD's other held lists are built on the PS3 tick
//! only, so Pulse has no program for them. `~SHIELD`, `~LEACHATTACH`,
//! `~MISSILETVL` and `~SHIP_DESTROYED` run modulators on top. Set
//! `OAG_RENDER_DIR` to also write renders as WAVs.

use std::path::PathBuf;

use oag_audio::{Bus, Mixer};
use oag_core::Rng;
use oag_gameplay::cue::Cue;
use oag_sound::sfx::{Banks, CueTables, Playing, VoicePlace};

const RATE: u32 = 44_100;
const TICK: f64 = 1.0 / 60.0;
const MASTER: f64 = 44_100.0 * 3.0 / 512.0;
const PULSE: [&str; 3] = ["pulse-psp-usa.chd", "pulse-psp-eu.chd", "pulse-ps2-eu.chd"];
/// A title whose lists are read on no binary this runner was read from.
const NOT_PSP_TICK: [&str; 1] = ["pure-psp-usa.chd"];
const HD: &str = "hdfury-ps3-eu-dec.iso";
/// HD's master tick, `Scream_MasterTick`.
const HD_MASTER: f64 = 240.0;

fn banks(path: &std::path::Path) -> Banks {
    let opened =
        oag_source::title::open_source(&path.display().to_string(), Vec::new(), Vec::new())
            .expect("opening the source");
    let sounds = opened.title.race.sounds;
    let tick = opened
        .title
        .race
        .zone_announcer
        .map_or(oag_title::SequenceTick::Unknown, |z| z.tick);
    let mut archives = opened.archives;
    Banks::load(&mut archives, sounds, false, tick)
}

/// Renders `ticks` simulation ticks of `playing`, `before` each one.
fn render(
    playing: &mut Playing,
    mixer: &mut Mixer,
    rng: &mut Rng,
    bus: Bus,
    ticks: usize,
    mut before: impl FnMut(&mut Playing, usize),
) -> Vec<f32> {
    let mut out = Vec::new();
    for tick in 0..ticks {
        before(playing, tick);
        playing.advance(TICK, mixer, bus, VoicePlace::DRY, rng);
        let frames = ((tick + 1) as f64 * TICK * f64::from(RATE)).round() as usize
            - (tick as f64 * TICK * f64::from(RATE)).round() as usize;
        let mut chunk = vec![0.0f32; frames * 2];
        mixer.render(&mut chunk);
        out.extend(chunk.chunks(2).map(|f| f[0] + f[1]));
    }
    out
}

/// Runs of near-silence longer than `min` seconds.
fn gaps(samples: &[f32], min: f64) -> usize {
    let floor = 1e-4;
    let (mut run, mut found) = (0usize, 0usize);
    for &s in samples {
        if s.abs() < floor {
            run += 1;
        } else {
            if run as f64 / f64::from(RATE) >= min {
                found += 1;
            }
            run = 0;
        }
    }
    found
}

fn dump(name: &str, samples: &[f32]) {
    if let Some(dir) = std::env::var_os("OAG_RENDER_DIR") {
        let path = PathBuf::from(dir).join(format!("{name}.wav"));
        let stereo: Vec<f32> = samples.iter().flat_map(|&s| [s, s]).collect();
        std::fs::write(path, oag_audio::wav::from_samples(&stereo, RATE)).expect("write wav");
    }
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_lock_tone_beeps_at_the_tempo_its_parameter_picks() {
    let mut ran = 0;
    for file in PULSE {
        let Some(path) = oag_testdata::image(file) else {
            continue;
        };
        ran += 1;
        let banks = banks(&path);
        assert!(
            banks.program(Cue::Autopilot).is_some(),
            "{file}: ~AUTOPILOT runs, for its release"
        );
        for cue in [
            Cue::PlasmaTravel,
            Cue::RocketTravel,
            Cue::ShurikenTravel,
            Cue::QuakeTravel,
        ] {
            assert!(
                banks.program(cue).is_none(),
                "{file}: {} runs HD's lists only",
                cue.name()
            );
        }
        let program = banks.program(Cue::LockOn).expect("~ROCKLOCK is a program");
        let bus = Cue::LockOn.bus();
        let mut mixer = Mixer::new(RATE);
        let mut rng = Rng::new(1);
        let mut playing = Playing::open(program, &mut mixer, bus, VoicePlace::DRY, &mut rng);

        // One second seeking, then one second locked.
        let mut at_flip = 0;
        let audio = render(&mut playing, &mut mixer, &mut rng, bus, 120, |p, tick| {
            if tick == 60 {
                at_flip = p.keyed();
            }
            p.set_parameter(0, i8::from(tick >= 60));
        });
        let seeking = at_flip;
        let locked = playing.keyed() - at_flip;
        // A beep at ticks 30, 60, 90, ... in 258.4 ticks a second: eight before
        // the second is out (the eighth at 240 is 0.929 s).
        assert_eq!(seeking, (MASTER / 30.0).floor() as usize, "{file}: seeking");
        // The pass that was already waiting when the parameter flipped keys the
        // seeking beep once more, and every pass after it every 15 ticks.
        let expected = (MASTER / 15.0).floor() as usize;
        assert!(
            (expected - 2..=expected + 1).contains(&locked),
            "{file}: {locked} locked beeps against {expected}"
        );
        // Seeking has audible gaps between 52 ms beeps 116 ms apart; locked
        // beeps run 58 ms apart and leave none that long.
        assert!(gaps(&audio[..RATE as usize], 0.03) >= 6, "{file}: seeking");
        assert_eq!(gaps(&audio[RATE as usize + 4_000..], 0.03), 0, "{file}");
        dump(&format!("rocklock-{file}"), &audio);

        playing.stop(&mut mixer);
        assert_eq!(mixer.active_voices(), 0, "{file}: stopped");
    }
    assert!(ran > 0, "no Pulse disc image was present");
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_explosion_re_keys_its_second_waveform_every_43_ticks_over_a_held_loop() {
    let mut ran = 0;
    for file in PULSE {
        let Some(path) = oag_testdata::image(file) else {
            continue;
        };
        ran += 1;
        let banks = banks(&path);
        let program = banks.program(Cue::Blowup).expect("~BLOWUP is a program");
        let bus = Cue::Blowup.bus();
        let mut mixer = Mixer::new(RATE);
        let mut rng = Rng::new(1);
        let mut playing = Playing::open(program, &mut mixer, bus, VoicePlace::DRY, &mut rng);
        // The loop and the first re-key start together.
        assert_eq!(playing.keyed(), 2, "{file}");
        let audio = render(&mut playing, &mut mixer, &mut rng, bus, 60, |_, _| {});
        // Re-keys at 43, 86, ... 258 ticks: six more within the first second.
        assert_eq!(
            playing.keyed(),
            2 + (MASTER / 43.0).floor() as usize,
            "{file}"
        );
        assert!(mixer.active_voices() > 0, "{file}: the loop is held");
        dump(&format!("blowup-{file}"), &audio);
        playing.stop(&mut mixer);
        assert_eq!(mixer.active_voices(), 0, "{file}: stopped");
    }
    assert!(ran > 0, "no Pulse disc image was present");
}

/// The runner's semantics (the per-tick clear of `0x16`'s flag, the guard's
/// parameter bytes, `HudSight` writing parameter 0) were read from Pulse's PSP
/// executable, so a title on another tick keeps the one-shot path.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_title_off_the_psp_tick_builds_no_repeating_program() {
    let mut ran = 0;
    for file in NOT_PSP_TICK {
        let Some(path) = oag_testdata::image(file) else {
            continue;
        };
        ran += 1;
        let banks = banks(&path);
        for cue in [Cue::Blowup, Cue::LockOn] {
            assert!(banks.program(cue).is_none(), "{file}: {}", cue.name());
        }
    }
    assert!(ran > 0, "no Pure disc image was present");
}

/// Interleaved stereo of `ticks` simulation ticks of `playing` at variable
/// `locked`, then of the mixer alone for `tail` more ticks.
fn lock_render(banks: &Banks, locked: bool, ticks: usize, tail: usize) -> (Vec<f32>, usize) {
    let program = banks.program(Cue::LockOn).expect("~ROCKLOCK is a program");
    let bus = Cue::LockOn.bus();
    let mut mixer = Mixer::new(RATE);
    let mut rng = Rng::new(1);
    let mut playing = Playing::open(program, &mut mixer, bus, VoicePlace::DRY, &mut rng);
    let mut stereo = Vec::new();
    for tick in 0..ticks + tail {
        if tick < ticks {
            playing.set_parameter(0, i8::from(locked));
            playing.advance(TICK, &mut mixer, bus, VoicePlace::DRY, &mut rng);
        }
        let mut chunk = vec![0.0f32; 2 * (RATE / 60) as usize];
        mixer.render(&mut chunk);
        stereo.extend(chunk);
    }
    let keyed = playing.keyed();
    playing.stop(&mut mixer);
    assert_eq!(mixer.active_voices(), 0, "stopped");
    (stereo, keyed)
}

/// Seconds of the last audible frame.
fn ends(stereo: &[f32]) -> f64 {
    let last = stereo
        .chunks(2)
        .rposition(|f| f[0].abs() + f[1].abs() > 1e-4)
        .expect("audible");
    last as f64 / f64::from(RATE)
}

/// HD's `~ROCKLOCK` through the mixer: the original's two cadences, the pair
/// panned apart, and the locked bend on the voices
/// (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Held cues run as
/// lists").
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_s_lock_tone_runs_its_list_and_locking_speeds_and_raises_it() {
    let Some(path) = oag_testdata::image(HD) else {
        return;
    };
    let banks = banks(&path);

    // Two seconds: seeking pairs at ticks 50, 103, ... 474 of 480, locked from
    // tick 65 every 18.
    let (seeking, seeking_keys) = lock_render(&banks, false, 120, 0);
    let (_, locked_keys) = lock_render(&banks, true, 120, 0);
    assert_eq!(seeking_keys, 2 * 9);
    // The 24th pass keys its first beep at tick 479; its second falls past 2 s.
    assert_eq!(locked_keys, 2 * 24 - 1);

    // The 150-degree voice sits right of centre and the 210-degree one left, at
    // equal and opposite pans, so the two channels carry different samples.
    assert!(
        seeking.chunks(2).any(|f| (f[0] - f[1]).abs() > 1e-3),
        "panned apart"
    );

    // One pair each, then silence. The second voice's audible length shortens by
    // the locked bend (`6 * 0x7fff / 0x7f` through 12 semitones).
    let (one_seeking, keys) = lock_render(&banks, false, 14, 46);
    assert_eq!(keys, 2);
    let (one_locked, keys) = lock_render(&banks, true, 20, 40);
    assert_eq!(keys, 2);
    let bend = (6.0 * 32_767.0_f64 / 127.0).floor() / 32_767.0 * 12.0;
    let pitch = (bend / 12.0).exp2();
    let length = |stereo: &[f32], onset: f64| ends(stereo) - onset / HD_MASTER;
    let ratio = length(&one_seeking, 53.0) / length(&one_locked, 68.0);
    assert!((ratio - pitch).abs() < 0.006, "{ratio} not {pitch}");
}

/// HD's `~BLOWUP` runs as a list too. No HD trigger names the cue, so this plays
/// the program the bank builds.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_s_blowup_re_keys_a_pair_and_a_hit_every_45_ticks() {
    let Some(path) = oag_testdata::image(HD) else {
        return;
    };
    let banks = banks(&path);
    let program = banks.program(Cue::Blowup).expect("~BLOWUP is a program");
    let bus = Cue::Blowup.bus();
    let mut mixer = Mixer::new(RATE);
    let mut rng = Rng::new(1);
    let mut playing = Playing::open(program, &mut mixer, bus, VoicePlace::DRY, &mut rng);
    // Three at the start, and the 90-degree voice of the first pass.
    assert_eq!(playing.keyed(), 4);
    let audio = render(&mut playing, &mut mixer, &mut rng, bus, 60, |_, _| {});
    // Passes at 45, 90, 135, 180 and 225 of 240 ticks, three voices each, and
    // the first pass's last two at tick 5.
    assert_eq!(playing.keyed(), 3 + 3 + 5 * 3);
    dump("hd-blowup-after-mono", &audio);
    playing.stop(&mut mixer);
    assert_eq!(mixer.active_voices(), 0, "stopped");
}

/// Interleaved stereo of `ticks` ticks of the program for `cue` at `at`, `then`
/// run before each one.
fn stereo_of(
    banks: &Banks,
    cue: Cue,
    ticks: usize,
    at: impl Fn(usize) -> VoicePlace,
) -> (Vec<f32>, Playing, Mixer, Rng) {
    let program = banks.program(cue).expect("a program");
    let mut mixer = Mixer::new(RATE);
    let mut rng = Rng::new(1);
    let mut playing = Playing::open(program, &mut mixer, cue.bus(), at(0), &mut rng);
    let mut stereo = Vec::new();
    for tick in 0..ticks {
        playing.place(&mut mixer, at(tick));
        playing.advance(TICK, &mut mixer, cue.bus(), at(tick), &mut rng);
        let mut chunk = vec![0.0f32; 2 * (RATE / 60) as usize];
        mixer.render(&mut chunk);
        stereo.extend(chunk);
    }
    (stereo, playing, mixer, rng)
}

/// Left and right energy of an interleaved stretch.
fn sides(stereo: &[f32]) -> (f32, f32) {
    stereo
        .chunks(2)
        .fold((0.0, 0.0), |(l, r), f| (l + f[0] * f[0], r + f[1] * f[1]))
}

/// A travel list moves with its emitter, each voice keeping its own angle:
/// `~ROCKETTVL`'s centred loop follows the pan, and `~QUAKETRAVEL`'s 270 and 90
/// loops stay opposite, so balanced, wherever the wave is.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_s_travel_list_follows_its_emitter_and_keeps_its_pair_apart() {
    let Some(path) = oag_testdata::image(HD) else {
        return;
    };
    let banks = banks(&path);
    let at = |pan: f32| VoicePlace {
        gain: 1.0,
        pan: Some(pan),
        front: 1.0,
    };
    // A second to the right, then a second to the left.
    let (stereo, playing, mut mixer, mut rng) = stereo_of(&banks, Cue::RocketTravel, 120, |tick| {
        at(if tick < 60 { 0.9 } else { -0.9 })
    });
    let half = stereo.len() / 2;
    let settle = 2 * RATE as usize / 4;
    let (first_l, first_r) = sides(&stereo[settle..half]);
    let (last_l, last_r) = sides(&stereo[half + settle..]);
    assert!(first_r > first_l * 1.5, "{first_l} {first_r}: placed right");
    assert!(last_l > last_r * 1.5, "{last_l} {last_r}: moved left");
    playing.release(&mut mixer, Cue::RocketTravel.bus(), &mut rng);
    assert_eq!(mixer.active_voices(), 0, "released");

    let (pair, playing, ..) = stereo_of(&banks, Cue::QuakeTravel, 60, |_| at(0.9));
    assert_ne!(playing.bend(), 0, "the 0x1b ahead of the loops drew");
    let (left, right) = sides(&pair[settle..]);
    assert!(
        (left / right - 1.0).abs() < 0.2,
        "{left} {right}: the pair collapsed onto the emitter's pan"
    );
    assert!(
        pair.chunks(2).any(|f| (f[0] - f[1]).abs() > 1e-3),
        "the 270 and 90 voices are on one pan"
    );
}

/// Renders of the held lists for a listen, dry, released at two seconds.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_s_held_lists_render_and_release() {
    let Some(path) = oag_testdata::image(HD) else {
        return;
    };
    let banks = banks(&path);
    for (cue, name, tail) in [
        (Cue::Autopilot, "autopilot", 2),
        (Cue::PlasmaTravel, "plasmatvl", 0),
        (Cue::RocketTravel, "rockettvl", 0),
        (Cue::ShurikenTravel, "shurikentravel", 0),
        (Cue::QuakeTravel, "quaketravel", 0),
        (Cue::Shield, "shield", 0),
        (Cue::LeachAttach, "leachattach", 0),
        (Cue::MissileTravel, "missiletvl", 0),
        (Cue::ShipDestroyed, "ship_destroyed", 0),
    ] {
        let (mut stereo, playing, mut mixer, mut rng) =
            stereo_of(&banks, cue, 120, |_| VoicePlace::DRY);
        assert!(playing.keyed() > 0, "{name} keyed nothing");
        playing.release(&mut mixer, cue.bus(), &mut rng);
        assert_eq!(mixer.active_voices(), tail, "{name}: voices after release");
        let mut rest = vec![0.0f32; 2 * RATE as usize];
        mixer.render(&mut rest);
        stereo.extend(rest);
        if let Some(dir) = std::env::var_os("OAG_RENDER_DIR") {
            let path = PathBuf::from(dir).join(format!("hd-{name}-after.wav"));
            std::fs::write(path, oag_audio::wav::from_samples(&stereo, RATE)).expect("write wav");
        }
    }
    hd_s_shield_sweeps_from_side_to_side(&banks);
}

/// `~SHIELD`'s list ends in its start call; its pan modulator runs on, so the
/// dry mix swings between the channels once a period (1.67 s).
fn hd_s_shield_sweeps_from_side_to_side(banks: &Banks) {
    let (stereo, playing, ..) = stereo_of(banks, Cue::Shield, 240, |_| VoicePlace::DRY);
    // Tenth-of-a-second windows: the left channel's share of each.
    let shares: Vec<f32> = stereo
        .chunks(2 * RATE as usize / 10)
        .map(|window| {
            let (left, right) = sides(window);
            left / (left + right).max(f32::EPSILON)
        })
        .collect();
    let low = shares.iter().copied().fold(1.0_f32, f32::min);
    let high = shares.iter().copied().fold(0.0_f32, f32::max);
    assert!(low < 0.3 && high > 0.7, "{low} {high}: {shares:?}");
    assert_ne!(playing.modulation().0, 0);
}
