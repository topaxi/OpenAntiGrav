//! Pulse, Pure and HD/Fury play their weapons bank's instance limits, and no other cue's but
//! `SPEEDUPPAD`
//! (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`, "In the port, older
//! titles").
//!
//! **`#[ignore]`d and never run in CI**: it needs game content.

use oag_core::Rng;
use oag_gameplay::cue::Cue;
use oag_sound::sfx::Banks;

fn banks(image: &str) -> Option<Banks> {
    let path = oag_testdata::image(image)?;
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
    Some(Banks::load(&mut archives, sounds, false, tick))
}

/// `(copies, cut the quietest, cut the oldest, louder needed, stopping counts)`.
type Carried = (i8, bool, bool, bool, bool);

fn carried(sounds: &Banks, cue: Cue) -> Option<Carried> {
    sounds.limits(cue).first().map(|own| {
        let limit = own.limit();
        (
            limit.copies,
            limit.cut_quietest,
            limit.cut_oldest,
            limit.quietest_needs_louder,
            limit.counts_stopping,
        )
    })
}

/// The cues the game limits under the limit's rule: none of the engine's, the ship's, the HUD's
/// or the speech bank's, several of which allow one copy for a grid of eight.
const CLOSED: [Cue; 7] = [
    Cue::Engine,
    Cue::Collision,
    Cue::LockOn,
    Cue::Blowup,
    Cue::Autopilot,
    Cue::ShieldActive,
    Cue::Ready,
];

fn closed_cues_carry_none(sounds: &Banks) {
    for cue in CLOSED {
        assert_eq!(carried(sounds, cue), None, "{cue:?}");
    }
}

/// How many voices of one `LEACHENERGY` play have a limit of their own cue and of its child's.
fn leach_energy_limits(sounds: &Banks) -> Vec<i8> {
    let voices = sounds
        .voices(Cue::LeachEnergy, &mut Rng::new(1))
        .expect("LEACHENERGY loaded");
    voices[0]
        .limits
        .iter()
        .map(|own| own.limit().copies)
        .collect()
}

#[test]
#[ignore = "needs the disc images in data/images/"]
fn pulses_weapon_cues_carry_their_limits_and_ps2_does_not_ask_a_childs() {
    for image in ["pulse-psp-eu.chd", "pulse-psp-usa.chd", "pulse-ps2-eu.chd"] {
        let Some(sounds) = banks(image) else {
            continue;
        };
        for (cue, want) in [
            (Cue::Rocket, (1, true, false, true, false)),
            (Cue::Turbo, (1, true, false, true, false)),
            (Cue::Cannon, (1, false, true, true, false)),
            (Cue::Shield, (2, true, false, true, false)),
            (Cue::RocketTravel, (2, false, true, true, false)),
        ] {
            assert_eq!(carried(&sounds, cue), Some(want), "{image} {cue:?}");
        }
        closed_cues_carry_none(&sounds);
        assert_eq!(
            carried(&sounds, Cue::SpeedupPad),
            Some((3, true, false, true, false)),
            "{image}"
        );
        // `LEACHENERGY` allows two and its child, `ABSORB`, one.
        let want: &[i8] = if image.contains("ps2") { &[2] } else { &[2, 1] };
        assert_eq!(leach_energy_limits(&sounds), want, "{image}");
    }
}

#[test]
#[ignore = "needs the disc images in data/images/"]
fn pures_weapon_cues_carry_their_limits_and_count_a_stopping_copy() {
    let Some(sounds) = banks("pure-psp-eu.chd") else {
        return;
    };
    assert_eq!(
        carried(&sounds, Cue::Rocket),
        Some((2, true, false, true, true))
    );
    assert_eq!(
        carried(&sounds, Cue::Turbo),
        Some((2, true, false, true, true))
    );
    closed_cues_carry_none(&sounds);
    assert_eq!(
        carried(&sounds, Cue::SpeedupPad),
        Some((3, true, false, true, true))
    );
}

/// HD's `hud` is `weapons.bnk`, so its lock-on, blow-up and autopilot cues come out of the
/// limited file and carry none all the same. The speed pad takes its limit
/// (`docs/ghidra/functions/ps3-hdfury-eu/emitter-range.md`, "On a race").
#[test]
#[ignore = "needs the disc images in data/images/"]
fn hds_weapon_cues_carry_their_limits_and_the_same_files_hud_cues_do_not() {
    let Some(sounds) = banks("hdfury-ps3-eu-dec.iso") else {
        return;
    };
    assert_eq!(
        carried(&sounds, Cue::Rocket),
        Some((2, true, false, true, false))
    );
    assert_eq!(
        carried(&sounds, Cue::Shield),
        Some((3, false, true, true, false))
    );
    assert_eq!(
        carried(&sounds, Cue::SpeedupPad),
        Some((3, false, true, true, false))
    );
    for cue in CLOSED {
        assert_eq!(carried(&sounds, cue), None, "{cue:?}");
    }
}
