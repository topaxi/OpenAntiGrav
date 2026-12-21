//! 2048's Zone engine pair, `~ZONE_<team>_LowAcc` and `_LowAcc_G`, which a Zone
//! craft holds beside its crossfade in place of the team box's band cues
//! (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`, "The Zone pair").

use oag_audio::{CopyLimit, Mixer, VoiceId};
use oag_formats::sblk::Bank;

use super::super::layers::{self, CueVoice, Where};
use super::super::xfade::bend_ratio;
use super::{Machine, Place};

/// The team infix of `~ZONE_<infix>_`, by ship number.
const INFIX: [&str; 5] = ["Feisar", "Qirex", "Piranha", "Auricom", "AGsystems"];

/// The cue variables the box's emitter holds: the perspective word `2`.
const VARIABLES: [i8; 4] = [0, 0, 2, 0];

/// `~ZONE_<team>_LowAcc` (plain) or `_G` for ship number `n`.
fn cue_name(n: u8, shifted: bool) -> Option<String> {
    let team = INFIX.get(usize::from(n.checked_sub(1)?))?;
    let voice = if shifted { "_G" } else { "" };
    Some(format!("~ZONE_{team}_LowAcc{voice}"))
}

/// What the pair's pitch word is multiplied by in `zone`: `1.5` for every speed class
/// the race has changed to (`+0x7ac4`, `0x812c901e`).
pub(super) fn bend_factor(gear_ups: &[u16], zone: u16) -> f32 {
    gear_ups
        .iter()
        .filter(|&&at| zone >= at)
        .fold(1.0, |factor, _| factor * 1.5)
}

/// Where the race is, as the pair's gain reads it (race `+0x11d50`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Before the start.
    Countdown,
    /// Racing.
    Racing,
    /// Over.
    Finished,
}

impl Phase {
    /// What the plain and `_G` voices' lean gains are multiplied by.
    #[must_use]
    pub fn gains(self) -> (f32, f32) {
        match self {
            Self::Countdown => (0.3, 0.2),
            Self::Racing => (1.0, 1.0),
            Self::Finished => (0.1, 0.2),
        }
    }
}

/// One cue of the pair: every voice it keys, with its waveform's bend ranges.
#[derive(Debug, Clone)]
pub struct Cue {
    voices: Vec<(CueVoice, i8, i8)>,
}

impl Cue {
    /// The instance limits of each voice.
    #[must_use]
    pub fn limits(&self) -> Vec<Vec<CopyLimit>> {
        self.voices
            .iter()
            .map(|(v, ..)| super::super::copies::limits_of(&v.limits))
            .collect()
    }

    /// The pan angle and start delay in seconds of each voice.
    #[must_use]
    pub fn shape(&self) -> Vec<(i32, f64)> {
        self.voices
            .iter()
            .map(|(v, ..)| (v.angle, v.delay))
            .collect()
    }
}

/// One ship's pair, plain then `_G`.
pub type Pair = [Cue; 2];

/// Reads ship `n`'s pair out of the Zone bank, `None` where the bank does not
/// author it or a walk is incomplete.
pub(super) fn load(bank: &Bank, n: u8, report: &mut Vec<String>) -> Option<Pair> {
    let mut cues = [false, true].into_iter().filter_map(|shifted| {
        let name = cue_name(n, shifted)?;
        let record = bank.cue_named_or_hashed(&name)?;
        match layers::loop_grains(bank, &record, &name, VARIABLES) {
            Ok(Some(grains)) if grains.iter().all(|(l, ..)| l.looping) => Some(Cue {
                voices: grains
                    .into_iter()
                    .map(|(layer, down, up)| {
                        let voice = CueVoice {
                            angle: layer.angle,
                            delay: layer.delay,
                            rear: layer.rear,
                            ..CueVoice::plain(layer.sound, true).limited(&layer.limits)
                        };
                        (voice, down, up)
                    })
                    .collect(),
            }),
            Ok(_) => {
                report.push(format!("gearbox: {name} is not walked as a loop"));
                None
            }
            Err(e) => {
                report.push(format!("gearbox: {name} not loaded: {e:#}"));
                None
            }
        }
    });
    let pair = [cues.next()?, cues.next()?];
    report.push(format!("gearbox: Zone pair loaded for ship {n}"));
    Some(pair)
}

/// One craft's held pair on a mixer.
#[derive(Debug, Default)]
pub(super) struct Held {
    /// The original posts each cue while its handle is zero and the handle stays
    /// set until a stop, so a voice an instance limit cuts is not restarted.
    posted: bool,
    voices: [Vec<Option<VoiceId>>; 2],
}

/// What the pair is levelled and panned by this tick.
#[derive(Debug, Clone, Copy)]
pub(super) struct Placed {
    pub level: f32,
    pub pan: Option<f32>,
    pub front: f32,
    pub bend_factor: f32,
}

impl Held {
    pub(super) fn stop(&mut self, mixer: &mut Mixer) {
        for id in self.voices.iter_mut().flatten().filter_map(Option::take) {
            mixer.stop(id);
        }
        self.posted = false;
    }

    /// Voices of the pair still sounding.
    pub(super) fn open(&self, mixer: &Mixer) -> usize {
        self.voices
            .iter()
            .flatten()
            .filter(|id| id.is_some_and(|id| mixer.is_playing(id)))
            .count()
    }

    /// Posts the pair if it is not up, then levels it: `machine` holds the lean
    /// gains and bend the team box steps.
    pub(super) fn tick(
        &mut self,
        mixer: &mut Mixer,
        pair: &Pair,
        machine: &Machine,
        phase: Phase,
        at: Placed,
        place: Place,
    ) {
        let (plain, shifted) = machine.gains();
        let bend = machine.bend_times(at.bend_factor);
        let (phase_plain, phase_shifted) = phase.gains();
        let gains = [plain * phase_plain, shifted * phase_shifted];
        for (cue, (voices, gain)) in pair.iter().zip(self.voices.iter_mut().zip(gains)) {
            let gain = at.level * gain;
            let here = Where {
                gain,
                pan: at.pan,
                front: at.front,
            };
            if !self.posted {
                let keyed: Vec<CueVoice> = cue
                    .voices
                    .iter()
                    .map(|(v, down, up)| CueVoice {
                        pitch: bend_ratio(bend, *down, *up),
                        ..v.clone()
                    })
                    .collect();
                *voices = layers::start_each(mixer, &keyed, place.bus, here, true).ids;
            }
            for (id, (voice, down, up)) in voices.iter().zip(&cue.voices) {
                let Some(id) = *id else { continue };
                mixer.set_gain(id, gain);
                mixer.set_pitch(id, bend_ratio(bend, *down, *up));
                mixer.set_pan(id, layers::pan_for(here, voice.angle, true, voice.rear));
                mixer.set_front(id, at.front);
            }
        }
        self.posted = true;
    }
}

#[cfg(test)]
mod tests;
