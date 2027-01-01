//! The mixer's voices turned into what a sound chip is told: start, retune, stop. For a
//! console whose hardware plays the banks' waveforms, with the engine's mixer moved a tick
//! at a time without rendering (`docs/formats/psp-audio.md`, "The PSP's sound chip").

use std::sync::Arc;

use oag_audio::mixer::MAX_VOICES;
use oag_audio::{Mixer, Sound, VoiceNow};

/// The rate `sceSas` mixes at, and the pitch word of a waveform played at it.
pub const RATE: u32 = 44_100;
const PITCH_UNITY: f32 = 4096.0;
/// The largest pitch word and level the chip takes.
const PITCH_MOST: f32 = 16_384.0;
const LEVEL_UNITY: f32 = 4096.0;

/// What one voice of the chip is told. The voice is the mixer's pool slot.
#[derive(Debug, Clone)]
pub enum Command {
    /// A new waveform: it starts after `delay` samples at [`RATE`].
    Start {
        voice: usize,
        sound: Arc<Sound>,
        pitch: u16,
        level: [u16; 2],
        looping: bool,
        delay: u32,
    },
    Set {
        voice: usize,
        pitch: u16,
        level: [u16; 2],
    },
    /// Release the voice.
    Stop { voice: usize },
    /// Freeze or free a start that has not happened yet.
    Hold { voice: usize, held: bool },
}

#[derive(Clone, Copy)]
struct Told {
    start: u32,
    pitch: u16,
    level: [u16; 2],
    looping: bool,
    held: bool,
    stopped: bool,
}

/// What the chip has been told so far.
pub struct Tracker {
    told: [Option<Told>; MAX_VOICES],
}

impl Default for Tracker {
    fn default() -> Self {
        Self {
            told: [None; MAX_VOICES],
        }
    }
}

fn pitch_word(voice: &VoiceNow<'_>) -> u16 {
    (voice.rate_hz * PITCH_UNITY / RATE as f32)
        .round()
        .clamp(1.0, PITCH_MOST) as u16
}

/// The mixer has no limiter here and no headroom is taken off, **chosen, not measured**: the
/// chip saturates where the voices add past full scale. A level above unity is clamped.
fn level_words(voice: &VoiceNow<'_>) -> [u16; 2] {
    voice
        .level
        .map(|level| (level * LEVEL_UNITY).round().clamp(0.0, LEVEL_UNITY) as u16)
}

impl Tracker {
    /// The changes since the call before, after a tick or a stop and before the mixer's time
    /// is moved: a voice stopped is still listed then, so its release is told. A voice that
    /// only ran to its end is left to the chip, which ends it too.
    pub fn follow(&mut self, mixer: &Mixer, out: &mut Vec<Command>) {
        let mut live = [false; MAX_VOICES];
        for now in mixer.voices() {
            let voice = now.slot;
            if voice >= MAX_VOICES {
                continue;
            }
            live[voice] = true;
            let told = self.told[voice].filter(|told| told.start == now.start);
            if now.releasing {
                match told {
                    Some(mut told) if !told.stopped => {
                        told.stopped = true;
                        self.told[voice] = Some(told);
                        out.push(Command::Stop { voice });
                    }
                    Some(_) => {}
                    // Started and stopped between two calls.
                    None => self.forget(voice, out),
                }
                continue;
            }
            let (pitch, level) = (pitch_word(&now), level_words(&now));
            match told {
                None => {
                    if let Some(old) = self.told[voice]
                        && !old.stopped
                        && old.looping
                    {
                        out.push(Command::Stop { voice });
                    }
                    let delay = (u64::from(now.delay_frames) * u64::from(RATE)
                        / u64::from(mixer.sample_rate())) as u32;
                    out.push(Command::Start {
                        voice,
                        sound: Arc::clone(now.sound),
                        pitch,
                        level,
                        looping: now.looping,
                        delay,
                    });
                    if now.held {
                        out.push(Command::Hold { voice, held: true });
                    }
                }
                Some(told) => {
                    if (told.pitch, told.level) != (pitch, level) {
                        out.push(Command::Set {
                            voice,
                            pitch,
                            level,
                        });
                    }
                    if told.held != now.held {
                        out.push(Command::Hold {
                            voice,
                            held: now.held,
                        });
                    }
                }
            }
            self.told[voice] = Some(Told {
                start: now.start,
                pitch,
                level,
                looping: now.looping,
                held: now.held,
                stopped: false,
            });
        }
        for (voice, live) in live.into_iter().enumerate() {
            if !live {
                self.forget(voice, out);
            }
        }
    }

    /// A voice the mixer no longer holds: a loop is stopped, anything else has ended.
    fn forget(&mut self, voice: usize, out: &mut Vec<Command>) {
        if let Some(told) = self.told[voice].take()
            && told.looping
            && !told.stopped
        {
            out.push(Command::Stop { voice });
        }
    }
}

/// A waveform's name in a log: FNV-1a over its bytes, or its length where it is decoded.
#[must_use]
pub fn waveform_name(sound: &Sound) -> u32 {
    match sound.compressed() {
        Some(adpcm) => adpcm.bytes().iter().fold(0x811c_9dc5, |hash, &byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        }),
        None => sound.frames() as u32,
    }
}

/// One line for a start, a stop or a hold, the same from every machine.
#[must_use]
pub fn line(tick: u64, command: &Command) -> Option<String> {
    Some(match command {
        Command::Start {
            voice,
            sound,
            pitch,
            level,
            looping,
            delay,
        } => format!(
            "{tick} key {voice} wave {:08x} pitch {pitch} left {} right {} loop {} delay {delay}",
            waveform_name(sound),
            level[0],
            level[1],
            u8::from(*looping),
        ),
        Command::Stop { voice } => format!("{tick} stop {voice}"),
        Command::Hold { voice, held } => format!("{tick} hold {voice} {}", u8::from(*held)),
        Command::Set { .. } => return None,
    })
}
