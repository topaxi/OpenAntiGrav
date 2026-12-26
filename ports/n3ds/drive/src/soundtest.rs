//! What the sound cost test plays: which looping voices of the Pulse banks, and the rate,
//! level and place each has on each tick. It mixes nothing, so that the engine's mixer and
//! the DSP's own channels are asked for the same thing (`ports/n3ds/README.md`, "Sound").

use std::sync::Arc;

use oag_audio::Sound;
use oag_gameplay::cue::Cue;
use oag_raceplay::sound::{SoundRequest, load_race_sounds};

/// The circuit whose banks are read.
const TRACK: &str = r"Data\Environments\16_Track\track.vex";

/// One voice on one tick.
#[derive(Clone, Copy)]
pub struct Level {
    /// Playback rate over the sound's own.
    pub pitch: f32,
    pub gain: f32,
    /// `-1.0` left to `1.0` right.
    pub pan: f32,
}

/// The looping mono waveforms of the race banks in `source`, one of each.
///
/// # Errors
///
/// The source does not open, lacks the circuit, or holds no loop.
pub fn loops(source: &str) -> Result<Vec<Arc<Sound>>, String> {
    let mut disc = oag_source::title::open_server_source(source, Vec::new(), Vec::new())
        .map_err(|e| format!("{e:#}"))?;
    let blob = disc.archives.read_name(TRACK).map_err(|e| e.to_string())?;
    let emitters = oag_sound::sfx::TrackEmitters::parse(TRACK, &blob);
    let teams = vec!["Assegai".to_owned(); 8];
    let sounds = load_race_sounds(
        &mut disc.archives,
        &SoundRequest {
            title: disc.title,
            mode: oag_race::Mode::SingleRace,
            track: TRACK,
            emitters,
            slot_teams: &teams,
            language: None,
        },
        &mut Vec::new(),
    );
    let mut found: Vec<Arc<Sound>> = Vec::new();
    for cue in Cue::ALL {
        if let Some((sound, true)) = sounds.banks.pick_at(cue, 0)
            && sound.channels() == 1
            && sound.frames() > 0
            && !found.iter().any(|held| Arc::ptr_eq(held, &sound))
        {
            found.push(sound);
        }
    }
    if found.is_empty() {
        return Err("the banks hold no looping voice".to_owned());
    }
    Ok(found)
}

/// Voice `voice` of `voices` on tick `tick`: every voice differs from its neighbours and
/// moves a little each tick, as a race's engines do.
#[must_use]
pub fn level(voice: usize, voices: usize, tick: u32) -> Level {
    let spread = voice as f32 / voices.max(1) as f32;
    let phase = (tick % 120) as f32 / 120.0;
    let wave = (2.0 * (phase + spread).fract() - 1.0).abs();
    Level {
        pitch: 0.7 + 0.6 * spread + 0.2 * wave,
        gain: 0.1 + 0.15 * wave,
        pan: 2.0 * spread - 1.0,
    }
}
