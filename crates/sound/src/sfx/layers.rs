//! A cue played as the timeline it authors: several voices, each keyed on after
//! its own delay, rather than one waveform chosen from the set.
//!
//! Pulse's `PLASMAHITSHIP` is three waveforms keyed on together and a fourth 200
//! master ticks later; `~SHIELD` is two loops held at once; `PLASMA` is one shot
//! at +30 degrees and again at -30 fifteen ticks later, then a tail. Choosing one
//! at random is the bug the Zone announcer had. See `oag_formats::sblk::timeline`
//! and `docs/formats/psp-audio.md`.
//!
//! Voices, not a mixed buffer: the original keys each grain on its own SAS voice,
//! and grains differ in rate, looping and pitch bend. Each grain is one
//! [`CueVoice`]; [`start`] hands them to the mixer with the delay
//! [`oag_audio::Mixer::delay_start`] gives.
//!
//! Authored: which waveforms, when (master ticks at the build's
//! [`SequenceTick::ticks_per_second`]), each grain's volume terms and descriptor
//! pan angle, the alternate groups (`0x19`) and the random bend (`0x1b`) through
//! each descriptor's bend range. Chosen, not measured: a delay is rounded to a
//! whole output frame; a placed cue's emitter pan and a grain's angle combine as
//! `sin(asin(emitter pan) + angle)`, assuming an emitter in the front half; and
//! a bend draw becomes the linear-in-semitones pitch the descriptor's range
//! implies (`Scream_ComputeVoiceNote`), not a table read.

use std::collections::BTreeMap;
use std::sync::Arc;

use oag_audio::spatial::{pan_of_angle, pan_of_angle_folded, pan_of_angle_to_rear_edge};
use oag_audio::{Bus, Mixer, Play, Sound, VoiceId};
use oag_core::Rng;
use oag_formats::sblk::Bank;
use oag_formats::sblk::pitch::random_bend_word;
use oag_formats::sblk::runner::Runner;
use oag_formats::sblk::timeline::WalkModel;
use oag_title::SequenceTick;

use super::Banks;
use super::banks::{Waveform, decode_waveform};
use super::copies::{self, Admission, Limits};
use super::modulated::{Attached, Modulated, bearing};
use super::voice_level;

/// How a voice authored in the rear half of the pan law is placed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RearPan {
    /// The front half only: a rear angle makes a cue keep its flat pick.
    #[default]
    Front,
    /// Plus the first rear angle, 90 degrees ([`pan_of_angle_to_rear_edge`]);
    /// the countdown cues.
    Edge,
    /// The whole circle, as the stereo projection `sin(angle)`
    /// ([`pan_of_angle_folded`]); HD's race cues.
    Fold,
}

impl RearPan {
    /// The pan of a voice at `angle` degrees, or `None` where this law has none.
    #[must_use]
    pub fn pan(self, angle: i32) -> Option<f32> {
        match self {
            Self::Front => pan_of_angle(angle),
            Self::Edge => pan_of_angle_to_rear_edge(angle),
            Self::Fold => Some(pan_of_angle_folded(angle)),
        }
    }
}

/// One waveform of a timeline cue.
#[derive(Debug, Clone)]
pub struct Layer {
    /// The waveform, mono at its own rate, carrying this grain's volume law.
    pub sound: Arc<Sound>,
    /// Whether the descriptor loops it.
    pub looping: bool,
    /// Seconds after the cue starts.
    pub delay: f64,
    /// Pan angle in degrees, the descriptor's plus any child records'.
    pub angle: i32,
    /// How the cue pans a voice in the rear half of the pan law.
    pub rear: RearPan,
    /// The random bend that detunes it, when one was in force.
    pub bend: Option<Bend>,
    /// The instance limits it plays under.
    pub limits: Limits,
    /// The handler that keys it, an index into [`Timeline::modulated`].
    pub handler: usize,
}

/// A layer's share in one `0x1b` draw.
#[derive(Debug, Clone, Copy)]
pub struct Bend {
    /// Index into [`Timeline::bends`].
    pub draw: usize,
    /// Semitones at full downward bend, the descriptor's `+0x08`.
    pub down: i8,
    /// Semitones at full upward bend, the descriptor's `+0x09`.
    pub up: i8,
}

/// One alternate combination of a cue.
#[derive(Debug, Clone, Default)]
pub struct Timeline {
    pub layers: Vec<Layer>,
    /// Each `0x1b` execution's percentage operand.
    pub bends: Vec<i8>,
    /// Each handler's modulators; empty for a cue without any.
    pub modulated: Vec<Option<Modulated>>,
}

impl Timeline {
    /// Adds `other`'s voices, keyed beside this timeline's at `level` times their authored
    /// volume: a second cue posted on the same edge.
    pub(super) fn append(&mut self, other: &Timeline, level: f32) {
        let bends = self.bends.len();
        let handlers = self
            .layers
            .iter()
            .map(|layer| layer.handler + 1)
            .chain([self.modulated.len()])
            .max()
            .unwrap_or(0);
        self.modulated.resize(handlers, None);
        self.modulated.extend(other.modulated.iter().cloned());
        self.bends.extend_from_slice(&other.bends);
        self.layers.extend(other.layers.iter().map(|layer| {
            let mut layer = layer.clone();
            let gain = layer.sound.pan_volume_gain() * level;
            layer.sound = Arc::new((*layer.sound).clone().with_pan_volume_gain(gain));
            layer.handler += handlers;
            if let Some(bend) = &mut layer.bend {
                bend.draw += bends;
            }
            layer
        }));
    }
}

/// A voice ready to hand to the mixer.
#[derive(Debug, Clone)]
pub struct CueVoice {
    pub sound: Arc<Sound>,
    pub looping: bool,
    /// Seconds after the cue starts.
    pub delay: f64,
    pub angle: i32,
    /// See [`Layer::rear`].
    pub rear: RearPan,
    /// Playback rate multiplier from the bend draw, `1.0` for none.
    pub pitch: f32,
    /// See [`Layer::limits`].
    pub limits: Limits,
    /// The modulators that move it, shared with the other voices of its handler.
    pub modulated: Option<Arc<Modulated>>,
}

impl CueVoice {
    /// A single waveform at the cue's start, unbent and centred.
    #[must_use]
    pub fn plain(sound: Arc<Sound>, looping: bool) -> Self {
        Self {
            sound,
            looping,
            delay: 0.0,
            angle: 0,
            rear: RearPan::Front,
            pitch: 1.0,
            limits: Limits::default(),
            modulated: None,
        }
    }

    /// The voice under the instance limits `limits`.
    #[must_use]
    pub fn limited(self, limits: &Limits) -> Self {
        Self {
            limits: Arc::clone(limits),
            ..self
        }
    }
}

impl Timeline {
    /// The voices for one play, drawing each `0x1b` from `rng`.
    ///
    /// The draw is `Scream_OpRandomBend`'s: a value in `-0x8000..0x7fff` scaled
    /// by the operand's percentage, shared by every grain under that opcode.
    pub fn voices(&self, rng: &mut Rng) -> Vec<CueVoice> {
        let draws: Vec<f32> = self
            .bends
            .iter()
            .map(|&percent| f32::from(random_bend_word(rng.below(0x7fff), percent)))
            .collect();
        let modulated: Vec<Option<Arc<Modulated>>> = self
            .modulated
            .iter()
            .map(|handler| handler.as_ref().map(|m| m.play(rng)))
            .collect();
        self.layers
            .iter()
            .map(|layer| {
                let pitch = layer
                    .bend
                    .map_or(1.0, |b| bend_pitch(draws[b.draw], b.down, b.up));
                CueVoice {
                    sound: Arc::clone(&layer.sound),
                    looping: layer.looping,
                    delay: layer.delay,
                    angle: layer.angle,
                    rear: layer.rear,
                    pitch,
                    limits: Arc::clone(&layer.limits),
                    modulated: modulated.get(layer.handler).cloned().flatten(),
                }
            })
            .collect()
    }
}

/// The playback rate a SCREAM bend word gives through a descriptor's range of
/// `down` and `up` semitones.
pub(super) fn bend_pitch(bend: f32, down: i8, up: i8) -> f32 {
    let semitones = if bend < 0.0 {
        f32::from(down) * bend / 32768.0
    } else {
        f32::from(up) * bend / 32767.0
    };
    (semitones / 12.0).exp2()
}

/// How [`timelines`] reads a cue; the default is a Pulse-style walk of a race cue.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Walking {
    pub front_end: bool,
    pub replace_with_child: bool,
    pub hashed: bool,
    pub zero_waits: bool,
    /// The four cue variables of an HD race-cue walk.
    pub cue_variables: Option<[i8; 4]>,
    /// Walk a `0x22` guard on the handler's four parameter bytes: zero for a cue whose
    /// caller supplies none, `[severity, surface, perspective, 0]` for 2048's contact cues.
    pub parameters: Option<[i8; 4]>,
    /// Keep a walk that comes to one centred voice at tick zero as a timeline: the list chose
    /// that voice for these parameters, where the flat pick would draw among every waveform the
    /// cue binds (2048's weapon cues at another craft's perspective).
    pub keep_flat: bool,
}

/// Every alternate combination of `name` as a timeline, when it is worth one.
///
/// `replace_with_child` walks opcode `0x08` as a child cue (and so reads the guard
/// registers as zero): the countdown loader sets it, because HD's `ready` is a lone
/// `0x08` into `321_GO`. Nothing else asks for it. Pulse's `0x08` is the measured
/// reading and HD's handler (`Scream_DoGrainBranch`) reads the same, read and not run: it
/// replaces the voice's own playback state with the child cue.
///
/// `Ok(None)` keeps the flat pick: unknown tick, an incompletely modelled walk,
/// a grain angle in the rear half the pan law does not model, or a cue a flat
/// pick already plays (one centred grain at tick zero, no audible bend).
///
/// `zero_waits` passes a `0x1a` whose operand is zero (an exact wait, see
/// [`WalkModel::zero_waits`]). `front_end` lets a rear-half grain play centred
/// instead of refusing the timeline, and on the PS3 tick reads a `0x19`
/// group's count in the operand's high byte. `cue_variables` walks the list as
/// HD's race-cue handlers do ([`WalkModel::cue_variables`]): every rear angle
/// pans ([`RearPan::Fold`]), and a one-voice play is still a timeline, since
/// another perspective may differ.
///
/// # Errors
///
/// A waveform the timeline reaches does not decode.
pub(super) fn timelines(
    bank: &Bank,
    name: &str,
    tick: SequenceTick,
    walking: Walking,
) -> anyhow::Result<Option<Vec<Timeline>>> {
    let Walking {
        front_end,
        replace_with_child,
        hashed,
        zero_waits,
        cue_variables,
        parameters,
        keep_flat,
    } = walking;
    let Some(ticks_per_second) = tick.ticks_per_second() else {
        return Ok(None);
    };
    let found = if hashed {
        bank.cue_named_or_hashed(name)
    } else {
        bank.cue_named(name)
    };
    let Some(cue) = found else {
        return Ok(None);
    };
    let model = WalkModel {
        goto_markers: tick.follows_gotos(),
        hd_alternates: front_end && tick.alternates_in_high_byte(),
        globals: (replace_with_child || parameters.is_some())
            .then_some([0; oag_formats::sblk::timeline::GLOBAL_SLOTS]),
        parameters: parameters.unwrap_or_default(),
        vita: tick.vita_handlers(),
        tail_waits: replace_with_child,
        held_tail: false,
        zero_waits,
        cue_variables,
    };
    let all = if cue_variables.is_some() || parameters.is_some() {
        bank.cue_timelines_sampled(&cue, model, u64::from(cue.index))
    } else {
        bank.cue_timelines_modelled(&cue, model)
    };
    let Some(all) = all else {
        return Ok(None);
    };
    // A perspective can author silence (HD's `ABSORB` for another craft).
    let silent_ok = cue_variables.is_some();
    if all.is_empty()
        || all
            .iter()
            .any(|t| !t.is_complete() || (t.grains.is_empty() && !silent_ok))
    {
        return Ok(None);
    }
    let audible_bend = |g: &oag_formats::sblk::timeline::Grain| {
        g.bend.is_some() && (g.sound.bend_down != 0 || g.sound.bend_up != 0)
    };
    let flat = all.iter().all(|t| {
        t.grains.len() == 1
            && t.grains[0].tick == 0
            && t.grains[0].angle == 0
            && t.grains[0].scale == 1.0
            && !audible_bend(&t.grains[0])
            && t.modulators.is_empty()
    });
    if flat && cue_variables.is_none() && !keep_flat {
        return Ok(None);
    }
    // HD's `navUp` and `navDown` key `whooshUp`/`whooshDown` at 180 degrees
    // beside a voice at 0 (`menu-sounds.md`). The rear half of the pan law is
    // not modelled (`pan_of_angle`), and the front end's cues are dry, so
    // `pan_for` plays such a voice unpanned and centred: **chosen, not
    // measured**, and better than the flat pick, which would play the whoosh
    // alone or a tick alone.
    // A pair at 90 and 270 degrees turns with its emitter, so either voice can
    // be carried into the rear half.
    let rear = if cue_variables.is_some() || parameters.is_some() {
        RearPan::Fold
    } else if replace_with_child {
        RearPan::Edge
    } else {
        RearPan::Front
    };
    if !front_end
        && all
            .iter()
            .flat_map(|t| &t.grains)
            .any(|g| rear.pan(g.angle).is_none())
    {
        return Ok(None);
    }

    let mut decoder = Decoder {
        rear,
        group_limited: keep_flat,
        ..Decoder::default()
    };
    let mut out = Vec::with_capacity(all.len());
    for timeline in &all {
        let limits = copies::of_handlers(bank, &timeline.handlers);
        let mut layers = Vec::with_capacity(timeline.grains.len());
        for grain in &timeline.grains {
            let Some(mut layer) = decoder.layer(bank, name, grain, ticks_per_second)? else {
                return Ok(None);
            };
            layer.limits = limits.get(grain.handler).cloned().unwrap_or_default();
            layer.handler = grain.handler;
            layers.push(layer);
        }
        out.push(Timeline {
            layers,
            bends: timeline.bends.clone(),
            modulated: Modulated::by_handler(
                &timeline.modulators,
                timeline.handlers.len(),
                ticks_per_second,
            ),
        });
    }
    Ok(Some(out))
}

/// The voices a 2048 looping engine cue holds: every grain of its list walked with the cue
/// `variables`, each with its waveform's bend ranges `(down, up)` and its handler's instance
/// limits. The crossfade starts its cues with no variables set
/// (`docs/ghidra/functions/vita-2048-eu-v104/crossfader.md`, "A layer keys every voice").
///
/// `None` when the walk is not complete or a waveform does not decode to sound.
///
/// # Errors
///
/// A waveform the walk reaches does not decode.
pub(super) fn loop_grains(
    bank: &Bank,
    cue: &oag_formats::sblk::Cue,
    name: &str,
    variables: [i8; 4],
) -> anyhow::Result<Option<Vec<(Layer, i8, i8)>>> {
    let tick = SequenceTick::Vita;
    let Some(ticks_per_second) = tick.ticks_per_second() else {
        return Ok(None);
    };
    let model = WalkModel {
        goto_markers: tick.follows_gotos(),
        globals: Some([0; oag_formats::sblk::timeline::GLOBAL_SLOTS]),
        parameters: variables,
        vita: true,
        ..WalkModel::default()
    };
    let Some(walked) = bank
        .cue_timelines_sampled(cue, model, u64::from(cue.index))
        .and_then(|all| all.into_iter().next())
        .filter(|t| t.is_complete() && !t.grains.is_empty())
    else {
        return Ok(None);
    };
    let mut decoder = Decoder {
        rear: RearPan::Fold,
        ..Decoder::default()
    };
    let limits = copies::of_handlers(bank, &walked.handlers);
    let mut out = Vec::with_capacity(walked.grains.len());
    for grain in &walked.grains {
        let Some(mut layer) = decoder.layer(bank, name, grain, ticks_per_second)? else {
            return Ok(None);
        };
        layer.limits = limits.get(grain.handler).cloned().unwrap_or_default();
        layer.handler = grain.handler;
        out.push((layer, grain.sound.bend_down, grain.sound.bend_up));
    }
    Ok(Some(out))
}

/// One cue guarded by a runtime global, as a [`Timeline`] per value of that
/// global: `slot` is the table slot the guards read (`0x08ac3247 + slot`) and
/// `values` the values to build. A value no guard selects authors no grain and
/// is left out, as are the values whose walk is not complete.
///
/// `FRONT_END_VO.bnk`'s `TMTX_NAME` (slot 2) and `TRTX_NAME` (slot 1) are the
/// cues this is for; see [`super::name_voice`].
///
/// # Errors
///
/// A waveform a timeline reaches does not decode.
pub(super) fn guarded(
    bank: &Bank,
    name: &str,
    slot: usize,
    values: std::ops::RangeInclusive<u8>,
    tick: SequenceTick,
) -> anyhow::Result<BTreeMap<u8, Timeline>> {
    let mut out = BTreeMap::new();
    let (Some(ticks_per_second), Some(cue)) = (tick.ticks_per_second(), bank.cue_named(name))
    else {
        return Ok(out);
    };
    let mut decoder = Decoder::default();
    for value in values {
        let mut globals = [0_i8; oag_formats::sblk::timeline::GLOBAL_SLOTS];
        let Some(cell) = globals.get_mut(slot.saturating_sub(1)) else {
            return Ok(out);
        };
        *cell = value as i8;
        let walked = bank.cue_timeline_modelled(
            &cue,
            &[],
            WalkModel {
                goto_markers: tick.follows_gotos(),
                globals: Some(globals),
                ..WalkModel::default()
            },
        );
        if !walked.is_complete() || walked.grains.is_empty() {
            continue;
        }
        let mut layers = Vec::with_capacity(walked.grains.len());
        for grain in &walked.grains {
            if let Some(layer) = decoder.layer(bank, name, grain, ticks_per_second)? {
                layers.push(layer);
            }
        }
        if !layers.is_empty() {
            out.insert(
                value,
                Timeline {
                    layers,
                    bends: walked.bends.clone(),
                    modulated: Vec::new(),
                },
            );
        }
    }
    Ok(out)
}

/// Decoded waveforms shared across the grains of one cue: the samples once per
/// waveform, the [`Sound`] once per waveform and gain.
#[derive(Default)]
pub(super) struct Decoder {
    /// Stamped on every [`Layer`] built.
    pub(super) rear: RearPan,
    /// Every sound built is one of a group the mixer limits together ([`Sound::with_group_limit`]).
    pub(super) group_limited: bool,
    pub(super) pcm: BTreeMap<u32, Waveform>,
    pub(super) sounds: BTreeMap<(u32, u32, u8), Arc<Sound>>,
}

impl Decoder {
    /// One grain as a [`Layer`], or `None` when its waveform decodes to nothing.
    pub(super) fn layer(
        &mut self,
        bank: &Bank,
        name: &str,
        grain: &oag_formats::sblk::timeline::Grain,
        ticks_per_second: f64,
    ) -> anyhow::Result<Option<Layer>> {
        let samples = match self.pcm.get(&grain.sound.offset) {
            Some(samples) => samples,
            None => {
                let decoded = decode_waveform(bank, &grain.sound, name)?;
                self.pcm.entry(grain.sound.offset).or_insert(decoded)
            }
        };
        if samples.is_empty() {
            return Ok(None);
        }
        let gain = grain.scale * voice_level(bank, grain.cue_volume, grain.sound.volume);
        let key = (grain.sound.offset, gain.to_bits(), grain.cue_group);
        let sound = match self.sounds.get(&key) {
            Some(sound) => Arc::clone(sound),
            None => {
                let mut sound = samples
                    .sound(grain.sound.sample_rate())?
                    .with_pan_volume_gain(gain)
                    .with_volume_group(grain.cue_group);
                if self.group_limited {
                    sound = sound.with_group_limit();
                }
                let sound = Arc::new(sound);
                self.sounds.insert(key, Arc::clone(&sound));
                sound
            }
        };
        Ok(Some(Layer {
            sound,
            looping: grain.sound.is_looping(),
            delay: f64::from(grain.tick) / ticks_per_second,
            angle: grain.angle,
            rear: self.rear,
            bend: grain.bend.map(|draw| Bend {
                draw,
                down: grain.sound.bend_down,
                up: grain.sound.bend_up,
            }),
            limits: Limits::default(),
            handler: 0,
        }))
    }
}

/// A cue whose list repeats, ready to be played for as long as it is held.
///
/// The list itself is an [`oag_formats::sblk::runner::Runner`]; every waveform
/// it can key on is decoded here, once, so a tick never decodes.
#[derive(Debug, Clone)]
pub struct Program {
    pub(super) runner: Runner,
    /// The layer each key-on command starts, by its command index.
    pub(super) layers: BTreeMap<usize, Layer>,
    pub(super) ticks_per_second: f64,
    /// Every voice of a play takes its authored angle once any of the list's is
    /// off-centre. `false` keeps the per-tick reading the PSP list had.
    pub(super) panned: bool,
    /// The instance limit a play of the list is one copy under.
    pub(super) limits: Limits,
}

/// `name` as a [`Program`], when the title runs on the PSP or PS3 tick, the
/// list is one a runner of that layout runs and every waveform it keys on
/// decodes and pans. `variables` are the four cue variables an HD or 2048 list
/// starts with; the PSP's list takes none. `held_tail` is [`WalkModel::held_tail`].
///
/// # Errors
///
/// A waveform the list reaches does not decode.
pub(super) fn program(
    bank: &Bank,
    name: &str,
    tick: SequenceTick,
    variables: [i8; 4],
    hashed: bool,
    held_tail: bool,
) -> anyhow::Result<Option<Program>> {
    // The runner's semantics are Pulse PSP's (PS2 lends its tick, as the
    // timelines do), HD's PS3 build's and 2048's. A title on another tick keeps
    // the one-shot path.
    let (model, rear) = match tick {
        SequenceTick::Psp => (
            WalkModel {
                held_tail,
                ..WalkModel::default()
            },
            RearPan::Front,
        ),
        SequenceTick::Ps3 => (
            WalkModel {
                cue_variables: Some(variables),
                ..WalkModel::default()
            },
            RearPan::Fold,
        ),
        SequenceTick::Vita => (
            WalkModel {
                vita: true,
                parameters: variables,
                ..WalkModel::default()
            },
            // `~NGP_MissileLock` keys its pair at 150 and 210 degrees.
            RearPan::Fold,
        ),
        SequenceTick::Unknown => return Ok(None),
    };
    let Some(ticks_per_second) = tick.ticks_per_second() else {
        return Ok(None);
    };
    let found = if hashed {
        bank.cue_named_or_hashed(name)
    } else {
        bank.cue_named(name)
    };
    let Some(cue) = found else {
        return Ok(None);
    };
    let Some(runner) = bank.cue_runner_modelled(&cue, model) else {
        return Ok(None);
    };
    let mut decoder = Decoder {
        rear,
        ..Decoder::default()
    };
    let mut layers = BTreeMap::new();
    for grain in runner.key_ons() {
        if rear.pan(grain.angle).is_none() {
            return Ok(None);
        }
        let Some(mut layer) = decoder.layer(bank, name, grain, ticks_per_second)? else {
            return Ok(None);
        };
        // The range a later `0x1c` bends this voice through.
        layer.bend = Some(Bend {
            draw: 0,
            down: grain.sound.bend_down,
            up: grain.sound.bend_up,
        });
        layers.insert(grain.sound.command, layer);
    }
    let panned =
        rear == RearPan::Fold && (runner.modulates_pan() || layers.values().any(|l| l.angle != 0));
    Ok(Some(Program {
        runner,
        layers,
        ticks_per_second,
        panned,
        limits: copies::of_cue(bank, &cue),
    }))
}

impl Program {
    /// The list with every voice turned by `angle` degrees: the angle a play is started at.
    pub(super) fn turned(&self, angle: i32) -> Self {
        let mut program = self.clone();
        for layer in program.layers.values_mut() {
            layer.angle += angle;
        }
        program.panned |= angle != 0;
        program
    }

    /// The list as a held loop the player relies on runs it ([`Banks::spares_player_loops`]).
    pub(super) fn for_player(&self, banks: &Banks) -> Self {
        let mut program = self.clone();
        if banks.spares_player_loops() {
            program.limits = Limits::default();
        }
        program
    }
}

/// Where the voices of one play go: gain and pan from the cue's placement.
#[derive(Debug, Clone, Copy)]
pub struct Where {
    /// The placement's gain, `1.0` for a dry cue.
    pub gain: f32,
    /// The emitter's pan, or [`None`] for a dry cue.
    pub pan: Option<f32>,
    /// The emitter's place along the listener's forward axis, `1.0` for a dry
    /// cue (see [`oag_audio::Play::front`]).
    pub front: f32,
}

impl Where {
    /// Unplaced and at full volume.
    pub const DRY: Self = Self {
        gain: 1.0,
        pan: None,
        front: 1.0,
    };
}

/// The pan a voice at `angle` takes under `at`.
///
/// A dry cue with all voices centred keeps no pan, as every single-waveform cue
/// did. Once any voice is off-centre every voice takes its authored angle, so a
/// centred grain is not 3 dB louder beside a panned one. A placed cue shifts the
/// emitter's pan by the angle.
pub(super) fn pan_for(at: Where, angle: i32, any_off_centre: bool, rear: RearPan) -> Option<f32> {
    match at.pan {
        Some(pan) if angle == 0 => Some(pan),
        Some(pan) => rear.pan(bearing(at, angle)).or(Some(pan)),
        None if any_off_centre => rear.pan(angle),
        None => None,
    }
}

/// Starts every voice of a play on `mixer`, returning the handles.
///
/// A voice the pool refuses, or one whose cue is at its instance limit, is simply absent from
/// the result (the mixer counts the first as starved).
pub fn start(mixer: &mut Mixer, voices: &[CueVoice], bus: Bus, at: Where) -> Vec<VoiceId> {
    let any_off_centre = voices.iter().any(|v| v.angle != 0);
    start_panned(mixer, voices, bus, at, any_off_centre)
}

/// [`start`] with the caller saying whether the cue has an off-centre voice
/// anywhere, for a list that keys its voices a tick at a time.
pub(super) fn start_panned(
    mixer: &mut Mixer,
    voices: &[CueVoice],
    bus: Bus,
    at: Where,
    any_off_centre: bool,
) -> Vec<VoiceId> {
    let started = start_each(mixer, voices, bus, at, any_off_centre);
    let ids: Vec<VoiceId> = started.ids.into_iter().flatten().collect();
    if voices.iter().filter(|v| v.sound.group_limited()).count() > 1 {
        mixer.group(&ids);
    }
    ids
}

/// What one play of a cue came to.
pub(super) struct Started {
    /// One entry per voice asked for, in order; `None` for one that did not start.
    pub(super) ids: Vec<Option<VoiceId>>,
    /// Whether an instance limit turned any of them away, as against a full pool.
    pub(super) refused: bool,
}

/// Starts every voice of one play, ungrouped ([`Mixer::group`]).
pub(super) fn start_each(
    mixer: &mut Mixer,
    voices: &[CueVoice],
    bus: Bus,
    at: Where,
    any_off_centre: bool,
) -> Started {
    let mut admission = Admission::default();
    let mut attached = Attached::default();
    // A turning cue takes its angles throughout: a centred voice is 3 dB down from an unpanned one.
    let any_off_centre = any_off_centre
        || voices
            .iter()
            .any(|v| v.modulated.as_ref().is_some_and(|m| m.pans()));
    let mut start_one = |voice: &CueVoice| {
        let copies = admission.admit(mixer, &voice.limits, at.gain)?;
        let base = if voice.looping {
            Play::looping(Arc::clone(&voice.sound), bus)
        } else {
            Play::once(Arc::clone(&voice.sound), bus)
        };
        let id = mixer.play(Play {
            gain: at.gain,
            pan: pan_for(at, voice.angle, any_off_centre, voice.rear),
            front: at.front,
            pitch: voice.pitch,
            ..base
        })?;
        for copy in copies {
            mixer.join_copy(copy, id);
        }
        if voice.delay > 0.0 {
            mixer.delay_start(id, voice.delay);
        }
        attached.attach(mixer, voice, id, at);
        Some(id)
    };
    let ids = voices.iter().map(&mut start_one).collect();
    admission.settle(mixer);
    Started {
        ids,
        refused: admission.refused(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound() -> Arc<Sound> {
        Arc::new(Sound::new(vec![1000; 8], 1, 8).unwrap())
    }

    fn layer(delay: f64, angle: i32, bend: Option<Bend>) -> Layer {
        Layer {
            sound: sound(),
            looping: false,
            delay,
            angle,
            rear: RearPan::Front,
            bend,
            limits: Limits::default(),
            handler: 0,
        }
    }

    #[test]
    fn a_bend_draw_is_shared_and_stays_inside_the_descriptor_range() {
        let timeline = Timeline {
            layers: vec![
                layer(
                    0.0,
                    0,
                    Some(Bend {
                        draw: 0,
                        down: 2,
                        up: 2,
                    }),
                ),
                layer(
                    0.5,
                    0,
                    Some(Bend {
                        draw: 0,
                        down: 0,
                        up: 0,
                    }),
                ),
                layer(1.0, 0, None),
            ],
            bends: vec![100],
            modulated: Vec::new(),
        };
        let mut rng = Rng::new(5);
        let mut lowest = f32::MAX;
        let mut highest = f32::MIN;
        for _ in 0..500 {
            let voices = timeline.voices(&mut rng);
            assert_eq!(voices[1].pitch, 1.0, "a zero range cannot detune");
            assert_eq!(voices[2].pitch, 1.0, "no bend, no detune");
            lowest = lowest.min(voices[0].pitch);
            highest = highest.max(voices[0].pitch);
        }
        // Two semitones either way is a factor of 2^(2/12) = 1.1225.
        assert!((0.890..0.93).contains(&lowest), "{lowest}");
        assert!(highest <= 1.1225 && highest > 1.08, "{highest}");
    }

    #[test]
    fn a_dry_cue_pans_only_once_a_voice_is_off_centre() {
        assert_eq!(pan_for(Where::DRY, 0, false, RearPan::Front), None);
        assert_eq!(pan_for(Where::DRY, 0, true, RearPan::Front), Some(0.0));
        let right = pan_for(Where::DRY, 30, true, RearPan::Front).unwrap();
        let left = pan_for(Where::DRY, 330, true, RearPan::Front).unwrap();
        assert!((right - 0.5).abs() < 1e-6 && (left + 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_placed_cue_keeps_its_emitters_pan_for_a_centred_voice_and_shifts_it_otherwise() {
        let at = Where {
            gain: 0.5,
            pan: Some(0.5),
            front: 1.0,
        };
        assert_eq!(pan_for(at, 0, false, RearPan::Front), Some(0.5));
        // 30 degrees from an emitter at 30 degrees is 60.
        let shifted = pan_for(at, 30, true, RearPan::Front).unwrap();
        assert!(
            (shifted - 60f32.to_radians().sin()).abs() < 1e-3,
            "{shifted}"
        );
    }

    #[test]
    fn started_voices_hold_silent_for_their_delay() {
        let voices = vec![
            CueVoice::plain(sound(), false),
            CueVoice {
                delay: 0.5,
                ..CueVoice::plain(sound(), false)
            },
        ];
        let mut mixer = Mixer::new(8);
        mixer.set_limiting(false);
        let ids = start(&mut mixer, &voices, Bus::Sfx, Where::DRY);
        assert_eq!(ids.len(), 2);
        let mut out = vec![0.0; 6 * 2];
        mixer.render(&mut out);
        let left: Vec<f32> = out.chunks(2).map(|f| f[0]).collect();
        // Sound is 8 frames at 8 Hz: the first voice plays all six frames; the
        // second joins at frame 4.
        assert!(left[..4].windows(2).all(|w| w[0] == w[1]), "{left:?}");
        assert!(left[4] > left[3] * 1.9, "{left:?}");
    }
}
