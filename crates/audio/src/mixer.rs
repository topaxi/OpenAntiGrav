//! The mixer: voices, buses, and the sample loop that turns them into output.
//!
//! Plain data with no device handle, so it runs identically under a real
//! output stream, under the offline dump and under `cargo nextest` on a machine
//! with no sound card. That is the same split
//! [`oag_fx::sparks::Sparks`](../../../render/src/sparks.rs) makes against
//! its GPU pipeline, and for the same reason.
//!
//! # Two clocks
//!
//! Control and audio run at different rates and this module keeps them apart.
//! [`Mixer::play`], [`Mixer::set_pitch`] and [`Mixer::set_gain`] are *control*
//! and belong on the simulation's 60 Hz tick; [`Mixer::render`] is *audio* and
//! fills however many frames the output asks for. Nothing here reads a clock -
//! elapsed time is whatever the caller renders, which is what makes the offline
//! dump reproduce the real-time path exactly rather than approximately.
//!
//! # Not yet `sceSasCore`
//!
//! The original mixes on the PSP's hardware synth, so an accurate path
//! eventually means ADSR envelopes and hardware reverb - see
//! `docs/ghidra/functions/psp-pulse-usa/imports.md`. This implements pitch and
//! gain, which is the part whose law is actually recovered
//! (`Exhaust_UpdateEngineSound`, confidence 80). Envelopes and reverb are a
//! deliberate, recorded deferral, not an oversight.

use std::sync::Arc;

use crate::binaural::{Binaural, LATENCY, VoiceState};
use crate::limiter::Limiter;
use crate::spatial::SpatialMode;

/// Output channel count. Everything is mixed to interleaved stereo.
pub const CHANNELS: usize = 2;

/// How many voices can sound at once.
///
/// The PSP's `sceSasCore` has exactly 32, and matching it means a voice-stealing
/// bug shows up here rather than only on hardware.
pub const MAX_VOICES: usize = 32;

/// The voice pool of a title that mixes on the PS3's SCREAM: the hardware slot
/// table the voice bitmask spans, `0x80` entries (`Scream` voice masks are four
/// words, `0x0062cb10` walks bits `0..0x80`). 62 were in use at once in an HD
/// race scan.
pub const HD_VOICES: usize = 128;

/// A mix bus: one class of sound, with its own gain.
///
/// **Not one per row of the original's options menu.** That menu has two and
/// only two - `"Music Volume"` at `0x08a78658` and `"SFX Volume"` at
/// `0x08a78668` - and this had two variants because of it. The original's own
/// mixer is not built that way: `Audio_SetGroupVolume` (`0x089956d8`) carries
/// **sixteen** group volumes plus a master, and `Audio_UpdateGroupVolumes`
/// drives nine of them every frame, one of them through a duck. Classes below
/// the menu rows are the original's structure, not a port-side invention. See
/// [`audio-levels.md`](../../../../docs/ghidra/functions/psp-pulse-usa/audio-levels.md)
/// and [ADR-0027](../../../../docs/architecture/adr/0027-three-mix-buses.md).
///
/// Three of those classes are exposed here. Which recovered *group index* each
/// corresponds to is not known, so this is a port-side split along a line the
/// original draws, not a transcription of its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bus {
    /// Streamed music.
    Music,
    /// Effects: the engine, collisions, pads, weapons.
    Sfx,
    /// Voice lines - the announcer, and anything else the original keeps in
    /// `speech.bnk` rather than beside the effects.
    Speech,
    /// An authored SCREAM volume group, `userN` in `GlobalAudioConfig.xml`'s
    /// `GroupVolumes`: HD's twelve and 2048's sixteen.
    ///
    /// Pulse and Pure never play on one. A group's per-state row is read by
    /// `docs/formats/hd-xfx.md`, "The authored mix" and
    /// `docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md`.
    Group(u8),
}

/// How many [`Bus::Group`] buses there are, `user1` to `user16`.
pub const GROUPS: usize = 16;

/// The original's own fixed trim on the music bus alone, applied after the
/// `"Music Volume"` slider and independent of it.
///
/// Read live from `_DAT_002bde18` (absolute `0x08ac1e18`), a plain `f32`
/// (`0x3ee147ae` = `0.44`, about -7.13 dB) set once in `MusicPlayer_Init`
/// (`0x08938428`) and read by both copies of the function that turns the
/// music player's `+0x40` volume field into the panned-volume argument
/// (`0`-`0x8000`, the `sceAudio` HAL's own `PSP_AUDIO_VOLUME_MAX`) handed to
/// the call that stages a decoded `sceAtrac3plus` buffer for hardware output
/// (`0x08938090` and `0x0893c208` - the same law, twice, for what look like
/// two playback paths). Corroborated live, mid-race, full eight-craft grid:
/// six samples 4 s apart all read exactly `0.44`, unchanged through the
/// window, alongside the slider fields themselves (`+0x40`/`+0x44`) sitting
/// at their own ceiling (`100`/`100`) the whole time - so this is not
/// something the slider or a duck ever moves, on this evidence. Confidence
/// 92 (static decompile plus live memory read, single binary,
/// `pulse-psp-usa`, not yet corroborated against `pulse-psp-eu`). See
/// [`audio-levels.md`](../../../../docs/ghidra/functions/psp-pulse-usa/audio-levels.md#the-4-db-gap-is-a-fixed-044-trim-on-the-music-bus-alone-found-and-measured-live-2026-09-07).
///
/// This is a trim on [`Bus::Music`] specifically, not on [`Mixer`] as a
/// whole - `Audio_SetSfxFadeTarget`'s chain (the SFX/Speech side) never
/// touches this global at all, so multiplying it into every bus would be
/// exactly the kind of invention this project's rules forbid. The caller
/// (`Audio::apply` in `crates/sound/src/lib.rs`) folds it into the gain it
/// hands [`Mixer::set_bus_gain`] for [`Bus::Music`] alone.
///
/// **A movie's own sound also lands on [`Bus::Music`]** (`Audio::start_movie`
/// in `crates/sound/src/lib.rs`, by this port's own pre-existing design -
/// there is no separate movie bus on the original either) and so now also
/// carries this trim. That is unverified for movies specifically: the
/// original's movie audio decodes through `sceMpegAtracDecode`, a
/// completely different path from the `MusicPlayer`/`sceAtrac3plus` object
/// this constant was measured on (`frontend-video.md`), and whether the
/// original attenuates a movie's own audio the same way, differently, or not
/// at all was not read this pass. If a movie's audio is ever found to need
/// its own answer, it needs its own measurement - this constant should not
/// be assumed to cover it just because the port's own bus does.
pub const MUSIC_MASTER_TRIM: f32 = 0.44;

impl Bus {
    /// Number of buses, for array sizing.
    pub const COUNT: usize = 3 + GROUPS;

    /// This bus's index into a `[_; Bus::COUNT]`.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Music => 0,
            Self::Sfx => 1,
            Self::Speech => 2,
            // Out of range folds onto the last group rather than indexing
            // past the array; a caller names a group `1..=12`.
            Self::Group(n) => 3 + usize::from(n.clamp(1, GROUPS as u8)) - 1,
        }
    }
}

/// Output frames a stopped voice fades over rather than being cut dead.
///
/// About 5.8 ms at 44.1 kHz - long enough that the ramp itself carries no
/// audible energy of its own, and short enough that a cue losing the level of
/// its last few milliseconds is not a cue that sounds shorter.
///
/// **Length is bounded from both ends, which is why it is not shorter.** The
/// first attempt at this held a finished voice's last sample and decayed
/// *that*; 64 frames of it was still audible, because a held value ramped to
/// zero is a unipolar pulse and a unipolar pulse is a thump - and lengthening
/// it only moves the pulse deeper into the bass. Ramping the waveform itself
/// has no such floor, so the fade can be as long as it needs to be.
///
/// **Measured, not chosen for tidiness.** Every held cue on the Pulse discs
/// peaks close to full scale - `~ENGINE` at 0.958, `~SHIELD` at 0.949,
/// `~ROCKLOCK` at 0.949 - and [`Mixer::stop`] used to clear the slot outright,
/// which cuts the waveform wherever the playhead happened to be. A step from
/// most of full scale to zero is a click, and a click through a speaker is
/// heard as a thump rather than as the silence it actually is. A one-shot
/// running to its own end does not need this - the same measurement puts every
/// cue's last sample under 0.02 - but a *stopped* one has no reason to be
/// anywhere near zero.
///
/// **This is not the hardware's envelope.** `__sceSasSetADSR`'s release is real
/// and unrecovered ([ADR-0018](../../../docs/architecture/adr/0018-audio-mixer-architecture.md)
/// defers it); this is the shortest fade that removes a discontinuity, and it
/// is deliberately too short to be mistaken for one.
const RELEASE_FRAMES: u32 = 256;

/// Decoded audio, ready to play.
///
/// Interleaved 16-bit signed, the form both PS-ADPCM decode
/// ([`oag_formats::sblk::decode_adpcm`]) and the PS2 PCM archives already
/// produce, so nothing is converted on the way in.
///
/// No longer `Eq`: [`Sound::pan_volume_gain`] made the struct carry an `f32`,
/// and nothing in the tree compared a `Sound` for equality by way of `Eq`
/// rather than `PartialEq` (checked before this change landed).
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    samples: Arc<Vec<i16>>,
    channels: u16,
    sample_rate: u32,
    pan_volume_gain: f32,
    group_limited: bool,
    volume_group: u8,
}

impl Sound {
    /// Wraps decoded interleaved samples.
    ///
    /// [`Sound::pan_volume_gain`] starts at `1.0`, unity - correct for every
    /// existing caller, none of which has an SBLK cue/waveform pair to read it
    /// from. [`Sound::with_pan_volume_gain`] is the builder that overrides it.
    ///
    /// # Errors
    ///
    /// If `channels` is zero, `sample_rate` is zero, or the sample count is not
    /// a whole number of frames.
    pub fn new(samples: Vec<i16>, channels: u16, sample_rate: u32) -> anyhow::Result<Self> {
        Self::shared(Arc::new(samples), channels, sample_rate)
    }

    /// As [`Sound::new`], over samples other sounds may share: a waveform several cues bind is
    /// decoded once and held once.
    ///
    /// # Errors
    ///
    /// As [`Sound::new`].
    pub fn shared(samples: Arc<Vec<i16>>, channels: u16, sample_rate: u32) -> anyhow::Result<Self> {
        anyhow::ensure!(channels > 0, "a sound needs at least one channel");
        anyhow::ensure!(sample_rate > 0, "a sound needs a non-zero sample rate");
        anyhow::ensure!(
            samples.len().is_multiple_of(channels as usize),
            "{} samples is not a whole number of {channels}-channel frames",
            samples.len()
        );
        Ok(Self {
            samples,
            channels,
            sample_rate,
            pan_volume_gain: 1.0,
            group_limited: false,
            volume_group: 0,
        })
    }

    /// Marks this sound as one of several a cue keys together: [`Mixer::group`] limits them as a
    /// group before they join the mix.
    #[must_use]
    pub fn with_group_limit(mut self) -> Self {
        self.group_limited = true;
        self
    }

    /// Whether [`Self::with_group_limit`] was called.
    #[must_use]
    pub fn group_limited(&self) -> bool {
        self.group_limited
    }

    /// Overrides [`Sound::pan_volume_gain`] on an already-built `Sound`.
    ///
    /// The one caller is `oag_sound::sfx::banks::load_named_cue`, which
    /// has the SBLK cue and waveform this sound came from and therefore the
    /// two bytes [`crate::spatial::pan_volume_gain`] needs - this crate itself
    /// never reads an SBLK bank.
    #[must_use]
    pub fn with_pan_volume_gain(mut self, gain: f32) -> Self {
        self.pan_volume_gain = gain;
        self
    }

    /// The extra gain `Scream_PanVolumePair` (`0x08995a9c`) applies on top of
    /// [`crate::spatial::Emitter::place`]'s own result, `1.0` for a `Sound`
    /// nothing has called [`Sound::with_pan_volume_gain`] on.
    ///
    /// Read here rather than folded into `Play::gain` by the caller: every
    /// caller of [`Mixer::play`] gets it applied uniformly this way, matching
    /// the original, where `Scream_PanVolumePair` runs on every voice's
    /// commit and not only the ones this port happens to place in the world.
    /// See `docs/ghidra/functions/psp-pulse-usa/positional-audio.md`'s
    /// "`Scream_PanVolumePair`'s four terms" section.
    #[must_use]
    pub fn pan_volume_gain(&self) -> f32 {
        self.pan_volume_gain
    }

    /// Frames, meaning sample groups, not individual samples.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels as usize
    }

    /// Channels per frame.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// The rate the samples were recorded at.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Duration in seconds.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        self.frames() as f32 / self.sample_rate as f32
    }

    /// One frame as a stereo pair in `-1.0..=1.0`.
    ///
    /// A mono source is duplicated to both channels; a source with more than
    /// two channels keeps the first two. Out-of-range frames are silence, which
    /// is what makes the interpolator's read one past the end safe.
    fn frame(&self, index: usize) -> [f32; CHANNELS] {
        if index >= self.frames() {
            return [0.0; CHANNELS];
        }
        let at = index * self.channels as usize;
        let left = f32::from(self.samples[at]) / -f32::from(i16::MIN);
        let right = if self.channels == 1 {
            left
        } else {
            f32::from(self.samples[at + 1]) / -f32::from(i16::MIN)
        };
        [left, right]
    }
}

/// Identifies a playing voice for later control.
///
/// Carries a generation, so a handle to a voice that has since finished and
/// been reused addresses nothing rather than silently retargeting whatever took
/// its slot. That matters for the looping cues the original marks with a `~`
/// prefix - `"~ENGINE"` is held for a ship's whole race and must not start
/// steering somebody else's sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VoiceId {
    slot: u16,
    generation: u32,
}

#[derive(Debug, Clone)]
struct Voice {
    sound: Option<Arc<Sound>>,
    bus: Option<Bus>,
    /// Playback position in source frames. Fractional: the step is the rate
    /// ratio times pitch, so a 48 kHz track on a 44.1 kHz device advances by
    /// about 1.088 frames per output frame.
    position: f64,
    pitch: f32,
    gain: f32,
    /// The recovered stereo position, or [`None`] for a voice that has none.
    /// See [`Play::pan`].
    pan: Option<f32>,
    /// See [`Play::front`].
    front: f32,
    /// One-pole low-pass state per ear for [`SpatialMode::RearCue`] and
    /// [`Mixer::set_rear_occlusion`].
    rear_state: [f32; CHANNELS],
    /// The smoothed rear-occlusion cutoff in hertz, or `None` until the first
    /// [`Mixer::set_front`] of a voice that has one.
    occlusion_hz: Option<f32>,
    /// The voice's place in the shared convolver, while it is a headphone
    /// voice.
    hrtf: Option<Box<VoiceState>>,
    /// Set by the per-render ranking: this voice is among the loudest placed
    /// voices and may run the HRTF. See [`Mixer::set_hrtf_voice_cap`].
    hrtf_wanted: bool,
    /// Share of the output taken from the HRTF path, the rest from the rear
    /// cue. 1.0 for a voice that never sounded any other way.
    hrtf_weight: f32,
    /// Frames before a voice that was heard on the rear cue starts to fade
    /// into the HRTF: the convolver's output is silent for [`LATENCY`] frames.
    hrtf_warmup: u32,
    /// The voice has sounded through the rear cue under `headphones`, so its
    /// HRTF output must be faded in rather than started at full level.
    heard_rear: bool,
    looping: bool,
    generation: u32,
    /// Output frames left of the fade a stopped voice goes out on, or `None`
    /// while it is sounding normally. See [`RELEASE_FRAMES`].
    release: Option<u32>,
    /// The generation a releasing voice had, for the copy that still counts it.
    released: u32,
    /// Output frames of silence left before the voice starts. See
    /// [`Mixer::delay_start`].
    delay: u32,
    /// The voice stands still: no playhead, delay or fade moves and nothing is mixed. See
    /// [`Mixer::hold_unstarted`].
    held: bool,
    /// The group limiter this voice sums into before the mix; see [`Mixer::group`].
    group: Option<u8>,
    /// The modulator that moves this voice; see [`Mixer::modulate`].
    modulator: Option<u16>,
    /// The angle in degrees the modulator turns the voice from.
    bearing: i32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            sound: None,
            bus: None,
            position: 0.0,
            pitch: 0.0,
            gain: 0.0,
            pan: None,
            front: 1.0,
            rear_state: [0.0; CHANNELS],
            occlusion_hz: None,
            hrtf: None,
            hrtf_wanted: false,
            hrtf_weight: 1.0,
            hrtf_warmup: 0,
            heard_rear: false,
            looping: false,
            generation: 0,
            release: None,
            released: 0,
            delay: 0,
            held: false,
            group: None,
            modulator: None,
            bearing: 0,
        }
    }
}

impl Voice {
    fn is_free(&self) -> bool {
        self.sound.is_none()
    }

    /// Takes the handle away and starts the fade out.
    ///
    /// Generation zero is the one no [`VoiceId`] can carry - [`Mixer::play`]
    /// increments before it hands one out, so the first is one - which is what
    /// makes a releasing voice unaddressable without a second flag. Called
    /// twice, the fade is not restarted: the second stop of a voice already on
    /// its way out would otherwise make it louder again.
    fn release(&mut self) {
        if self.is_free() {
            return;
        }
        self.released = self.released.max(self.generation);
        self.generation = 0;
        self.held = false;
        self.release.get_or_insert(RELEASE_FRAMES);
    }
}

/// How a voice is started.
#[derive(Debug, Clone)]
pub struct Play {
    /// What to play.
    pub sound: Arc<Sound>,
    /// Which volume controls it.
    pub bus: Bus,
    /// Linear gain, `1.0` being unattenuated.
    pub gain: f32,
    /// Playback rate multiplier, `1.0` being the source's own rate.
    pub pitch: f32,
    /// Where between the speakers this sits: `-1.0` left, `+1.0` right.
    ///
    /// **[`None`] means "this voice has no position", not "centred".** The two
    /// differ by 3 dB and the difference is deliberate: the original's pan
    /// table gives a *centred* source `0.7071` in each channel
    /// ([`crate::spatial::pan_gains`]), so a music stream or a movie run
    /// through the panner at zero would come out quieter than it is meant to
    /// be. A voice whose position was never recovered is left alone.
    pub pan: Option<f32>,
    /// How far ahead of the listener the voice is: `+1.0` dead ahead, `-1.0`
    /// dead behind. Read only for a voice with a [`Self::pan`], and under
    /// `Original` only by [`Mixer::set_rear_occlusion`]'s law.
    pub front: f32,
    /// Whether to restart at the end instead of stopping.
    pub looping: bool,
}

impl Play {
    /// A one-shot on the effects bus at unit gain and unit pitch.
    #[must_use]
    pub fn once(sound: Arc<Sound>, bus: Bus) -> Self {
        Self {
            sound,
            bus,
            gain: 1.0,
            pitch: 1.0,
            pan: None,
            front: 1.0,
            looping: false,
        }
    }

    /// A looping voice, the shape the original's `~`-prefixed cues take.
    #[must_use]
    pub fn looping(sound: Arc<Sound>, bus: Bus) -> Self {
        Self {
            looping: true,
            ..Self::once(sound, bus)
        }
    }
}

/// Placed voices that run the HRTF at once by default; the rest sound as the
/// rear cue. Chosen, not measured: a Deck voice costs ~41 us per 512 frames, so
/// 32 voices are ~8.6% of a core.
pub const HRTF_VOICES: usize = 32;
/// Frames over which a voice hands over between the HRTF and the rear cue.
const HRTF_CROSSFADE_FRAMES: u32 = 256;

/// The voice pool and the bus gains, and the loop that renders them.
#[derive(Debug, Clone)]
pub struct Mixer {
    voices: Vec<Voice>,
    bus_gain: [f32; Bus::COUNT],
    /// A second gain per bus that [`Self::set_bus_gain`] never writes; see [`Self::set_bus_trim`].
    bus_trim: [f32; Bus::COUNT],
    /// See [`Self::music_tap`].
    music_tap: Vec<f32>,
    master_gain: f32,
    /// A fixed gain a title asks for, ahead of the limiter; see [`Self::set_master_trim`].
    master_trim: f32,
    sample_rate: u32,
    spatial: SpatialMode,
    /// `max_frequency` of the original's rear low-pass, or `None` where the
    /// title has none. See [`Self::set_rear_occlusion`].
    rear_occlusion: Option<f32>,
    route_volume_groups: bool,
    /// The shared HRTF convolver, once built. See [`Self::set_binaural`].
    binaural: Option<Binaural>,
    binaural_requested: bool,
    /// Most placed voices that run the HRTF at once.
    hrtf_cap: usize,
    /// Scratch for the per-render ranking, kept so the audio thread never
    /// allocates.
    hrtf_rank: Vec<(f32, bool, u16)>,
    generation: u32,
    /// Voices refused because every slot was busy, for the perf overlay and
    /// for tests. Silent starvation is the failure mode worth being able to
    /// see.
    starved: u64,
    /// Output samples the sum drove past full scale, for the same reason
    /// [`Self::starved`] is counted. See [`Self::render`].
    clipped: u64,
    /// See [`Mixer::set_silent`].
    silent: bool,
    /// The master limiter that runs after the sum.
    limiter: Limiter,
    /// The group limiters, allocated once; see [`Self::group`].
    groups: Vec<Group>,
    copies: copies::Copies,
    modulators: modulate::Modulators,
    /// Whether the limiter runs; see [`Self::set_limiting`].
    limiting: bool,
    /// Sample-rate remainder carried between [`Self::render_tick`] calls.
    ///
    /// **Because `sample_rate / tick_hz` is not always a whole number.** 48,000
    /// and 44,100 both divide by 60 exactly, which is why truncating went
    /// unnoticed until finding U7 of the 2026-08-18 review; a rate that does
    /// not divide dropped up to `tick_hz - 1` frames a second, so the
    /// `--dump-audio` WAV drifted steadily behind the simulation it is supposed
    /// to be comparable with. Carrying the remainder makes the *average* exact
    /// while every individual tick stays within one frame of nominal.
    tick_frame_remainder: u32,
}

impl Mixer {
    /// A mixer rendering at `sample_rate`, all buses open.
    #[must_use]
    pub fn new(sample_rate: u32) -> Self {
        Self {
            voices: vec![Voice::default(); MAX_VOICES],
            bus_gain: [1.0; Bus::COUNT],
            bus_trim: [1.0; Bus::COUNT],
            music_tap: Vec::new(),
            master_gain: 1.0,
            master_trim: 1.0,
            sample_rate: sample_rate.max(1),
            spatial: SpatialMode::Original,
            rear_occlusion: None,
            route_volume_groups: false,
            binaural: None,
            binaural_requested: false,
            hrtf_cap: HRTF_VOICES,
            hrtf_rank: Vec::with_capacity(MAX_VOICES),
            generation: 0,
            starved: 0,
            clipped: 0,
            silent: false,
            limiter: Limiter::new(sample_rate.max(1)),
            groups: (0..LIMIT_GROUPS)
                .map(|_| Group::new(sample_rate.max(1)))
                .collect(),
            copies: copies::Copies::default(),
            modulators: modulate::Modulators::default(),
            limiting: true,
            tick_frame_remainder: 0,
        }
    }

    /// Turns the master limiter on or off (on by default). Off, the sum goes
    /// to the final clamp unchanged and nothing is delayed, which tests that
    /// read exact sample positions rely on.
    pub fn set_limiting(&mut self, on: bool) {
        self.limiting = on;
    }

    /// Grows the voice pool to at least `voices`; a smaller number is ignored.
    ///
    /// For a title whose original mixes more voices than the PSP's 32:
    /// Wipeout HD keeps every layer of every craft's engine resident (nine
    /// layers, two hardware voices each, eight craft) and its own table has 128
    /// slots, [`HD_VOICES`]. Voices already playing are untouched, so this is
    /// safe mid-race. Nothing calls it for a title that does not need it, which
    /// leaves Pulse and Pure on [`MAX_VOICES`] exactly as before.
    pub fn grow_pool(&mut self, voices: usize) {
        if voices > self.voices.len() {
            self.voices.resize(voices, Voice::default());
        }
    }

    /// The rate [`Mixer::render`] produces.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Sets one bus's gain, which is what a volume slider moves.
    pub fn set_bus_gain(&mut self, bus: Bus, gain: f32) {
        self.bus_gain[bus.index()] = gain.max(0.0);
    }

    /// The last [`Self::render`]'s music, mono, before any bus gain, trim or
    /// the master: what the original's band analysis hears, which goes on
    /// reading the music with the music slider at zero
    /// (`docs/ghidra/functions/ps3-hdfury-eu/zone-visualiser.md`, "What a band
    /// measures").
    #[must_use]
    pub fn music_tap(&self) -> &[f32] {
        &self.music_tap
    }

    /// Multiplies one bus by `trim` on top of [`Self::set_bus_gain`]. Kept apart from it so a
    /// caller that rewrites the bus gains every tick (HD's authored mix, the effects fade) does
    /// not undo it, and [`Self::bus_gain`] still reads the level the settings asked for.
    pub fn set_bus_trim(&mut self, bus: Bus, trim: f32) {
        self.bus_trim[bus.index()] = trim.max(0.0);
    }

    /// Reads one bus's trim, `1.0` unless [`Self::set_bus_trim`] moved it.
    #[must_use]
    pub fn bus_trim(&self, bus: Bus) -> f32 {
        self.bus_trim[bus.index()]
    }

    /// Reads one bus's gain.
    #[must_use]
    pub fn bus_gain(&self, bus: Bus) -> f32 {
        self.bus_gain[bus.index()]
    }

    /// Scales everything, after the buses. Used to mute wholesale.
    pub fn set_master_gain(&mut self, gain: f32) {
        self.master_gain = gain.max(0.0);
    }

    /// Scales everything like [`Self::set_master_gain`], but is the title's, not the
    /// player's: the master volume slider does not move it. Applied to every voice before the
    /// sum reaches the limiter, so a mix authored hotter than the limiter's ceiling is brought
    /// down once here instead of being ridden down by the limiter all race.
    pub fn set_master_trim(&mut self, gain: f32) {
        self.master_trim = gain.max(0.0);
    }

    /// How many voices are live - started, not stopped, not finished.
    ///
    /// **A voice on its release fade is not counted, though it is still
    /// sounding and still holding its slot** for up to [`RELEASE_FRAMES`]
    /// output frames. Every caller reads this as "did the thing I started get
    /// released", which is a question about the handle rather than about the
    /// last millisecond and a half of its tail; counting the fade would make
    /// "stopped" mean "stopped, then rendered", which is a distinction no
    /// caller has.
    #[must_use]
    pub fn active_voices(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| !v.is_free() && v.release.is_none())
            .count()
    }

    /// How many starts have been refused for want of a free slot.
    #[must_use]
    pub fn starved(&self) -> u64 {
        self.starved
    }

    /// How many output samples reached the hard clamp after the limiter.
    ///
    /// Zero is the limiter doing its job; see [`Self::render`].
    #[must_use]
    pub fn clipped(&self) -> u64 {
        self.clipped
    }

    /// The largest absolute sample the voice sum has produced, before the
    /// limiter.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.limiter.peak()
    }

    /// Frames the limiter pulled down.
    #[must_use]
    pub fn limited(&self) -> u64 {
        self.limiter.limited()
    }

    /// Frames with limiter gain below 0.94, 0.7 and 0.5.
    #[must_use]
    pub fn limit_depth_frames(&self) -> [u64; 3] {
        self.limiter.depth_frames()
    }

    /// The lowest limiter gain applied so far (1.0 means it never acted).
    #[must_use]
    pub fn deepest_limit(&self) -> f32 {
        self.limiter.deepest()
    }

    /// Starts a voice, returning a handle to steer it with.
    ///
    /// Returns `None` when every slot is busy, or when the play could never
    /// finish. How many copies of a cue sound is [`Self::admit_copy`]'s.
    pub fn play(&mut self, play: Play) -> Option<VoiceId> {
        // **A pitch of zero is refused, not clamped to zero.** `pitch.max(0.0)`
        // accepted it, and a voice whose playhead never advances emits a
        // constant DC offset - inaudible, but a bias on the bus - and holds its
        // slot until something stops it by handle, which for a fire-and-forget
        // cue is never. It counts as starvation because that is what it causes:
        // one fewer slot, visible in the overlay rather than silent. Finding U6
        // of the 2026-08-18 review. A negative or NaN pitch goes the same way.
        if play.pitch <= 0.0 || play.pitch.is_nan() {
            self.starved += 1;
            return None;
        }
        let slot = self.voices.iter().position(Voice::is_free).or_else(|| {
            self.starved += 1;
            None
        })?;
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        // Read before `play.sound` moves into the voice below.
        let pan_volume_gain = play.sound.pan_volume_gain();
        let bus = self.routed(&play.sound, play.bus);
        self.voices[slot] = Voice {
            sound: Some(play.sound),
            bus: Some(bus),
            position: 0.0,
            pitch: play.pitch,
            gain: (play.gain * pan_volume_gain).max(0.0),
            pan: play.pan,
            front: play.front,
            looping: play.looping,
            generation,
            ..Voice::default()
        };
        Some(VoiceId {
            slot: slot as u16,
            generation,
        })
    }

    /// Holds a just-started voice silent for `seconds` before it begins.
    ///
    /// For a cue whose command list starts a grain some master ticks after the
    /// cue itself: the voice exists (and counts against the pool) from now, and
    /// its playhead does not move until the delay has run out. Converted to
    /// whole output frames, rounded to nearest. A stale handle does nothing.
    pub fn delay_start(&mut self, id: VoiceId, seconds: f64) {
        let frames = (seconds.max(0.0) * f64::from(self.sample_rate)).round();
        if let Some(voice) = self.voice_mut(id) {
            voice.delay = frames.min(f64::from(u32::MAX)) as u32;
        }
    }

    /// Stops a voice. A stale handle does nothing.
    ///
    /// The handle is dead the moment this returns - [`Self::is_playing`] says
    /// no and nothing can retune it - but the slot is held for
    /// [`RELEASE_FRAMES`] more output frames while the voice fades, because
    /// clearing it here is what put a step into the mix. See that constant.
    pub fn stop(&mut self, id: VoiceId) {
        if let Some(voice) = self.voice_mut(id) {
            voice.release();
        }
    }

    /// Stops everything on one bus, which is how a race teardown silences its
    /// engines without touching the music.
    pub fn stop_bus(&mut self, bus: Bus) {
        for voice in &mut self.voices {
            if voice.bus == Some(bus) {
                voice.release();
            }
        }
    }

    /// Stops every voice.
    pub fn stop_all(&mut self) {
        for voice in &mut self.voices {
            voice.release();
        }
    }

    /// Retunes a live voice. This is the per-tick engine-note control.
    pub fn set_pitch(&mut self, id: VoiceId, pitch: f32) {
        if let Some(voice) = self.voice_mut(id) {
            voice.pitch = pitch.max(0.0);
        }
    }

    /// Re-levels a live voice.
    ///
    /// **`gain` is the caller's positional level alone, not the final gain.**
    /// [`Sound::pan_volume_gain`] is folded in here exactly as [`Self::play`]
    /// folds it in at the start, so a held voice re-levelled every tick -
    /// `~ENGINE`'s own per-frame update and a track emitter's, `sfx::engine`
    /// and `sfx::track`'s callers - carries it for as long as it sounds and
    /// not only on its first frame.
    pub fn set_gain(&mut self, id: VoiceId, gain: f32) {
        if let Some(voice) = self.voice_mut(id) {
            let pan_volume_gain = voice.sound.as_ref().map_or(1.0, |s| s.pan_volume_gain());
            voice.gain = (gain * pan_volume_gain).max(0.0);
        }
    }

    /// Moves a live voice between the speakers, or takes its position away.
    ///
    /// The per-tick half of positional audio: the original recomputes an
    /// emitter's angle every frame and pushes it at the sounding instance
    /// (`SoundInstance_UpdateSpatial`), so a craft that overtakes the camera
    /// crosses the stereo field rather than jumping at its next cue.
    pub fn set_pan(&mut self, id: VoiceId, pan: Option<f32>) {
        if let Some(voice) = self.voice_mut(id) {
            voice.pan = pan;
        }
    }

    /// Where a live voice is along the listener's forward axis. See
    /// [`Play::front`].
    pub fn set_front(&mut self, id: VoiceId, front: f32) {
        let max = self.rear_occlusion;
        if let Some(voice) = self.voice_mut(id) {
            voice.front = front;
            if let Some(max) = max {
                let target = crate::spatial::rear_occlusion_cutoff(front, max);
                voice.occlusion_hz = Some(voice.occlusion_hz.map_or(target, |previous| {
                    crate::spatial::smooth_occlusion(previous, target)
                }));
            }
        }
    }

    /// Turns on the original's rear low-pass under [`SpatialMode::Original`]:
    /// a placed voice behind the listener is low-passed by
    /// [`crate::spatial::rear_occlusion_cutoff`] with this `max_frequency`
    /// (the title's own `GlobalAudioConfig.xml` value). `None` is off, which is
    /// bit-identical to a mixer without it, and what a title or circuit whose
    /// original has no such filter asks for. The cutoff steps once per
    /// [`Self::set_front`], the call every voice makes each tick.
    pub fn set_rear_occlusion(&mut self, max_frequency: Option<f32>) {
        if self.rear_occlusion != max_frequency {
            self.rear_occlusion = max_frequency;
            for voice in &mut self.voices {
                voice.occlusion_hz = None;
            }
        }
    }

    /// The rear low-pass's `max_frequency`, or `None` where it is off.
    #[must_use]
    pub fn rear_occlusion(&self) -> Option<f32> {
        self.rear_occlusion
    }

    /// Chooses how placed voices are rendered. See [`SpatialMode`].
    pub fn set_spatial_mode(&mut self, mode: SpatialMode) {
        self.spatial = mode;
    }

    /// Installs the HRTF convolver [`SpatialMode::Headphones`] needs. Built by
    /// [`Binaural::new`] off the audio thread; until it is here that mode
    /// sounds as the rear cue.
    pub fn set_binaural(&mut self, binaural: Option<Binaural>) {
        self.binaural = binaural;
        self.binaural_requested = false;
    }

    /// Whether the caller should now build the HRTF convolver: `true` once,
    /// until [`Self::set_binaural`] lands or fails.
    pub fn request_binaural(&mut self) -> bool {
        let wanted = self.binaural.is_none() && !self.binaural_requested;
        self.binaural_requested |= wanted;
        wanted
    }

    /// Whether the HRTF convolver is installed.
    #[must_use]
    pub fn has_binaural(&self) -> bool {
        self.binaural.is_some()
    }

    /// Sets how many placed voices run the HRTF at once under
    /// [`SpatialMode::Headphones`]; the rest sound as the rear cue.
    pub fn set_hrtf_voice_cap(&mut self, cap: usize) {
        self.hrtf_cap = cap;
    }

    /// Voices currently sounding through the HRTF (fully or fading).
    #[must_use]
    pub fn hrtf_voices(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| v.hrtf.is_some() && v.hrtf_weight > 0.0)
            .count()
    }

    /// Marks the `hrtf_cap` most audible placed voices as wanting the HRTF.
    /// Audibility is the voice's own gain through its bus; ties keep a voice
    /// that already holds a convolver, then take the lower slot, so the choice
    /// is stable from render to render.
    fn rank_hrtf_voices(&mut self) {
        let mut rank = std::mem::take(&mut self.hrtf_rank);
        rank.clear();
        for (slot, voice) in self.voices.iter_mut().enumerate() {
            voice.hrtf_wanted = false;
            if voice.sound.is_none() || voice.pan.is_none() || voice.held {
                continue;
            }
            let Some(bus) = voice.bus else { continue };
            let level = voice.gain * self.bus_gain[bus.index()] * self.bus_trim[bus.index()];
            rank.push((level, voice.hrtf.is_some(), slot as u16));
        }
        if rank.len() > self.hrtf_cap {
            rank.sort_unstable_by(|a, b| {
                b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2))
            });
        }
        for &(_, _, slot) in rank.iter().take(self.hrtf_cap) {
            self.voices[usize::from(slot)].hrtf_wanted = true;
        }
        self.hrtf_rank = rank;
    }

    /// The current [`SpatialMode`].
    #[must_use]
    pub fn spatial_mode(&self) -> SpatialMode {
        self.spatial
    }

    /// Whether the handle still addresses a sounding voice.
    #[must_use]
    pub fn is_playing(&self, id: VoiceId) -> bool {
        self.voice(id).is_some()
    }

    /// The gain a voice is currently levelled at (before its bus), as [`Self::set_gain`] left it.
    /// `None` once the handle is stale, like [`Self::position`].
    #[must_use]
    pub fn gain(&self, id: VoiceId) -> Option<f32> {
        self.voice(id).map(|voice| voice.gain)
    }

    /// The rate multiplier a voice is currently playing at, as
    /// [`Self::set_pitch`] left it. `None` once the handle is stale, like
    /// [`Self::position`].
    #[must_use]
    pub fn pitch(&self, id: VoiceId) -> Option<f32> {
        self.voice(id).map(|voice| voice.pitch)
    }

    /// How far into its own source a voice has played, in seconds.
    ///
    /// The source's clock, not the device's: [`Voice::position`] counts source
    /// frames, so a 48 kHz track on a 44.1 kHz device reports the second of
    /// itself that is sounding rather than the second of output that carried
    /// it. That is what a caller pacing something else against this wants -
    /// `crate::mixer` is the only place that knows the resampling step, and a
    /// playhead in output seconds would make every consumer undo it.
    ///
    /// `None` for a handle that no longer addresses a sounding voice, which is
    /// the same answer [`Self::is_playing`] gives and for the same reason: a
    /// finished voice's slot may already belong to somebody else.
    #[must_use]
    pub fn position(&self, id: VoiceId) -> Option<f64> {
        let voice = self.voice(id)?;
        let sound = voice.sound.as_ref()?;
        Some(voice.position / f64::from(sound.sample_rate()))
    }

    /// Moves a live voice's playhead to `seconds` into its own source.
    ///
    /// **The source's clock, not the device's**, exactly as [`Self::position`]
    /// reports it - the two are each other's inverse, and that is the whole
    /// reason this takes seconds rather than frames. Handing one voice's frame
    /// count to another voice at a different rate is the mistake it exists to
    /// make impossible: 48,000 frames into a 48 kHz track is one second, and
    /// into a 44,100 Hz one it is 1.088.
    ///
    /// Past the end of a looping sound this wraps rather than ending the voice,
    /// which is the same rule [`Self::render`] applies when the playhead runs
    /// off the end of one. On a one-shot it lands past the end and the voice
    /// finishes on the next render. A negative or non-finite `seconds` is
    /// clamped to the start rather than refused: there is nothing a caller
    /// could usefully do with a failure here, and a voice at a NaN position
    /// would silently render nothing for ever.
    ///
    /// Returns whether the handle still addressed a sounding voice.
    pub fn seek(&mut self, id: VoiceId, seconds: f64) -> bool {
        let Some(voice) = self.voice_mut(id) else {
            return false;
        };
        let Some(sound) = voice.sound.as_ref() else {
            return false;
        };
        let frames = sound.frames() as f64;
        let rate = f64::from(sound.sample_rate());
        let mut position = if seconds.is_finite() {
            (seconds * rate).max(0.0)
        } else {
            0.0
        };
        if voice.looping && frames > 0.0 {
            position %= frames;
        }
        voice.position = position;
        true
    }

    fn voice(&self, id: VoiceId) -> Option<&Voice> {
        self.voices
            .get(usize::from(id.slot))
            .filter(|v| !v.is_free() && v.generation == id.generation)
    }

    fn voice_mut(&mut self, id: VoiceId) -> Option<&mut Voice> {
        self.voices
            .get_mut(usize::from(id.slot))
            .filter(|v| !v.is_free() && v.generation == id.generation)
    }

    /// Renders `out.len() / CHANNELS` frames of interleaved stereo, summing
    /// every live voice.
    ///
    /// Overwrites `out` rather than adding to it, and always fills it whole -
    /// silence is a buffer of zeroes, never a short write, because a short
    /// write to an output callback is a click.
    ///
    /// # The sum saturates, and that is the console's own answer
    ///
    /// Eight craft on the grid hold eight `~ENGINE` voices inside the flare's
    /// 50-unit radius at once, so the sum leaves full scale long before
    /// anything unusual has happened. The original reserves no headroom for
    /// that (`Audio_Init_q` `0x089906e4` and `Audio_OutputThread_q`
    /// `0x0898ca54` run unity end to end into a clamping 16-bit buffer,
    /// [`audio-levels.md`](../../../../docs/ghidra/functions/psp-pulse-usa/audio-levels.md)),
    /// and a hard clamp of a mix that far over is audible as crackle.
    ///
    /// So the sum goes through [`Limiter`] before the final clamp: per-cue
    /// levels stay as authored and only the peaks that would leave full scale
    /// are pulled down, ahead of time. [`Self::clipped`] now counts what still
    /// reached the clamp after the limiter, which should be nothing.
    /// [`Self::peak`], [`Self::limited`] and [`Self::deepest_limit`] report
    /// what the limiter saw.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        self.music_tap.clear();
        let frames = out.len() / CHANNELS;
        if self.silent && self.binaural.is_none() {
            self.advance_voices(frames);
            self.retire_groups(frames);
            return;
        }
        self.music_tap.resize(frames, 0.0);
        // Whole, unless a modulator steps inside it.
        let mut at = 0;
        while at < frames {
            let span = self.modulators.span(frames - at);
            self.render_span(&mut out[at * CHANNELS..(at + span) * CHANNELS], at);
            self.step_modulators(span);
            at += span;
        }
    }

    /// [`Self::render`] between two steps of the modulators: `out` starts at frame `from` of
    /// the buffer.
    fn render_span(&mut self, out: &mut [f32], from: usize) {
        let master = self.master_gain * self.master_trim;
        let bus_gain = self.bus_gain;
        let bus_trim = self.bus_trim;
        let rate = f64::from(self.sample_rate);
        let spatial = self.spatial;
        let rear_occlusion = self.rear_occlusion;
        if spatial == SpatialMode::Headphones && self.binaural.is_some() {
            self.rank_hrtf_voices();
        } else {
            // Leaving `Headphones` mid-race: no voice wants the convolver, so
            // each fades out over `HRTF_CROSSFADE_FRAMES` instead of cutting.
            for voice in &mut self.voices {
                voice.hrtf_wanted = false;
            }
        }
        let binaural = &mut self.binaural;
        let music_tap = &mut self.music_tap[from..];
        let modulators = &self.modulators;
        let groups = &mut self.groups;
        for group in groups.iter_mut().filter(|g| g.open) {
            group.sum.clear();
            group.sum.resize(out.len(), 0.0);
        }

        for voice in &mut self.voices {
            if voice.held {
                continue;
            }
            let Some(sound) = voice.sound.clone() else {
                continue;
            };
            let Some(bus) = voice.bus else {
                continue;
            };
            let modulation = modulators.now(voice.modulator);
            let gain = voice.gain
                * modulation.gain
                * bus_gain[bus.index()]
                * bus_trim[bus.index()]
                * master;
            let pan = if modulation.degrees == 0 {
                voice.pan
            } else {
                let bearing = voice.bearing + modulation.degrees;
                Some(crate::spatial::pan_of_angle_folded(bearing))
            };
            // One pair for the whole buffer. The original moves a pan over a
            // ramp inside SCREAM rather than per sample, and a tick is short
            // enough that stepping it here would model an interpolator we have
            // not read.
            let channel_gain = pan.map_or([1.0; CHANNELS], crate::spatial::pan_gains);
            // A headphone voice goes through the convolver; asked for before the
            // sphere has loaded, it takes the rear cue meanwhile.
            // `Original` drops the convolver at once (it is bit-identical to a
            // mixer that never had one); `RearCue` lets a live one fade out.
            let hrtf_ready =
                spatial != SpatialMode::Original && pan.is_some() && binaural.is_some();
            let want_hrtf = spatial == SpatialMode::Headphones && hrtf_ready && voice.hrtf_wanted;
            if want_hrtf && voice.hrtf.is_none() {
                voice.hrtf = Some(Box::new(VoiceState::new()));
                if voice.heard_rear {
                    voice.hrtf_weight = 0.0;
                    voice.hrtf_warmup = LATENCY as u32;
                } else {
                    voice.hrtf_weight = 1.0;
                    voice.hrtf_warmup = 0;
                }
            }
            if !hrtf_ready {
                voice.hrtf = None;
                voice.hrtf_weight = 1.0;
            }
            let hrtf_step = 1.0 / HRTF_CROSSFADE_FRAMES as f32;
            let mut hrtf_weight = voice.hrtf_weight;
            let mut hrtf_warmup = voice.hrtf_warmup;
            let mut heard_rear = voice.heard_rear;
            // The rear cue runs whenever the voice may sound through it at all.
            let rear_active = spatial != SpatialMode::Original
                && pan.is_some()
                && (voice.hrtf.is_none() || hrtf_weight < 1.0 || !want_hrtf);
            let (rear_coeff, rear_gain) = if rear_active {
                rear_cue(voice.front, self.sample_rate)
            } else if let (SpatialMode::Original, Some(max), true) =
                (spatial, rear_occlusion, pan.is_some())
            {
                let hz = voice
                    .occlusion_hz
                    .unwrap_or_else(|| crate::spatial::rear_occlusion_cutoff(voice.front, max));
                (
                    crate::spatial::low_pass_coefficient(hz, self.sample_rate),
                    1.0,
                )
            } else {
                (1.0, 1.0)
            };
            let (side, front) = (pan.unwrap_or(0.0), voice.front);
            let step =
                f64::from(sound.sample_rate()) / rate * f64::from(voice.pitch * modulation.rate);
            let frames = sound.frames();

            let mut finished = false;
            // Counted down inside the loop so the fade is per output frame
            // rather than per buffer: a 512-frame buffer would otherwise take
            // the whole release in one step, which is the click this removes.
            let mut release = voice.release;
            // How many source frames before the end the closing fade starts,
            // which is `RELEASE_FRAMES` of *output* converted into the source's
            // own clock by the resampling step. See `RELEASE_FRAMES`.
            // ...and never more than a quarter of the source, so that a cue
            // shorter than the fade is shortened rather than swallowed.
            let closing = (f64::from(RELEASE_FRAMES) * step.abs()).min(frames as f64 / 4.0);
            let mut delay = voice.delay;
            let into: &mut [f32] = match voice.group {
                Some(index) => &mut groups[usize::from(index)].sum,
                None => &mut *out,
            };
            'frames: for (at, chunk) in into.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
                let mut ended = false;
                'frame: {
                    let fade = match voice_gate(
                        &mut delay,
                        &mut release,
                        &mut voice.position,
                        frames,
                        voice.looping,
                    ) {
                        Gate::Waiting => continue 'frames,
                        Gate::Ended => {
                            ended = true;
                            break 'frame;
                        }
                        Gate::Sounding { fade } => fade,
                    };

                    let index = voice.position as usize;
                    let frac = (voice.position - index as f64) as f32;
                    let a = sound.frame(index);
                    let b = if voice.looping && index + 1 >= frames {
                        sound.frame(0)
                    } else {
                        sound.frame(index + 1)
                    };
                    // **The closing fade, on the waveform rather than after it.** A
                    // one-shot that stops mid-signal is cut at whatever value it
                    // reached, and on Wipeout HD that is routinely most of full
                    // scale - so the last stretch of the source is ramped down
                    // instead. Ramping the *signal* rather than holding its last
                    // sample and decaying that matters: a held value ramped to zero
                    // is a unipolar pulse, which is itself a low-frequency thump,
                    // and the longer the ramp the deeper it sits. This costs the
                    // cue the level of its final few milliseconds and adds nothing.
                    let closing_fade = if voice.looping {
                        1.0
                    } else {
                        let left = frames as f64 - voice.position;
                        if closing > 0.0 && left < closing {
                            (left / closing).clamp(0.0, 1.0) as f32
                        } else {
                            1.0
                        }
                    };
                    let mut raw = [0.0; CHANNELS];
                    let mut heard = [0.0; CHANNELS];
                    for c in 0..CHANNELS {
                        let x = a[c] + (b[c] - a[c]) * frac;
                        raw[c] = x;
                        heard[c] = if rear_coeff < 1.0 {
                            let state = &mut voice.rear_state[c];
                            *state += rear_coeff * (x - *state);
                            *state
                        } else {
                            voice.rear_state[c] = x;
                            x
                        };
                    }
                    if bus == Bus::Music {
                        music_tap[at] += 0.5 * (raw[0] + raw[1]) * voice.gain * fade * closing_fade;
                    }
                    if let (Some(state), Some(bin)) = (voice.hrtf.as_deref_mut(), binaural.as_mut())
                    {
                        // A convolver entered mid-signal starts from silence; the
                        // source is faded in over the warm-up so that start is
                        // not a step the crossfade then has to hide.
                        let fade_in = 1.0 - hrtf_warmup as f32 / LATENCY as f32;
                        if hrtf_warmup > 0 {
                            hrtf_warmup -= 1;
                        } else if want_hrtf {
                            hrtf_weight = (hrtf_weight + hrtf_step).min(1.0);
                        } else {
                            hrtf_weight = (hrtf_weight - hrtf_step).max(0.0);
                        }
                        let mono = 0.5 * (raw[0] + raw[1]) * gain * fade * closing_fade * fade_in;
                        let (l, r) = state.push(bin, mono, side, front);
                        chunk[0] += l * hrtf_weight;
                        chunk[1] += r * hrtf_weight;
                        let rear_weight = 1.0 - hrtf_weight;
                        if rear_weight > 0.0 {
                            heard_rear = true;
                            for (c, sample) in chunk.iter_mut().enumerate() {
                                *sample += heard[c]
                                    * rear_gain
                                    * gain
                                    * channel_gain[c]
                                    * fade
                                    * closing_fade
                                    * rear_weight;
                            }
                        }
                    } else {
                        if spatial != SpatialMode::Original && pan.is_some() {
                            heard_rear = true;
                        }
                        for (c, sample) in chunk.iter_mut().enumerate() {
                            *sample +=
                                heard[c] * rear_gain * gain * channel_gain[c] * fade * closing_fade;
                        }
                    }
                    voice.position += step;
                }
                if ended {
                    let tail = match (voice.hrtf.as_deref_mut(), binaural.as_mut()) {
                        (Some(state), Some(bin)) => state.flush(bin, side, front),
                        _ => None,
                    };
                    let Some((l, r)) = tail else {
                        finished = true;
                        break;
                    };
                    chunk[0] += l * hrtf_weight;
                    chunk[1] += r * hrtf_weight;
                }
            }

            if !finished && voice.hrtf.is_some() && hrtf_weight <= 0.0 && !want_hrtf {
                voice.hrtf = None;
                hrtf_weight = 1.0;
            }
            voice.hrtf_weight = hrtf_weight;
            voice.hrtf_warmup = hrtf_warmup;
            voice.heard_rear = heard_rear;
            if finished {
                *voice = Voice::default();
            } else {
                voice.release = release;
                voice.delay = delay;
            }
        }

        self.sum_groups(out);
        self.retire_groups(out.len() / CHANNELS);

        if self.limiting {
            self.limiter.process(out);
        }
        for sample in out.iter_mut() {
            if *sample < -1.0 || *sample > 1.0 {
                self.clipped += 1;
                *sample = sample.clamp(-1.0, 1.0);
            }
        }
    }

    /// Moves every voice on by `frames` output frames without mixing any of them: the same
    /// delay, release, loop and end bookkeeping as [`Self::render`] (one [`voice_gate`]), so a
    /// voice ends and frees its slot on the frame it would have been heard to.
    fn advance_voices(&mut self, frames: usize) {
        let mut left = frames;
        while left > 0 {
            let span = self.modulators.span(left);
            self.advance_span(span);
            self.step_modulators(span);
            left -= span;
        }
    }

    fn advance_span(&mut self, frames: usize) {
        let rate = f64::from(self.sample_rate);
        for voice in &mut self.voices {
            if voice.held {
                continue;
            }
            let (Some(sound), Some(_)) = (&voice.sound, voice.bus) else {
                continue;
            };
            let step = f64::from(sound.sample_rate()) / rate
                * f64::from(voice.pitch * self.modulators.now(voice.modulator).rate);
            let source_frames = sound.frames();
            // A sounding voice that cannot reach its end or its wrap within this tick only
            // moves: the same additions, none of the checks.
            if voice.delay == 0
                && voice.release.is_none()
                && step >= 0.0
                && voice.position + step * ((frames + 1) as f64) < source_frames as f64
            {
                for _ in 0..frames {
                    voice.position += step;
                }
                continue;
            }
            let (mut delay, mut release) = (voice.delay, voice.release);
            let mut finished = false;
            for _ in 0..frames {
                match voice_gate(
                    &mut delay,
                    &mut release,
                    &mut voice.position,
                    source_frames,
                    voice.looping,
                ) {
                    Gate::Waiting => {}
                    Gate::Ended => {
                        finished = true;
                        break;
                    }
                    Gate::Sounding { .. } => voice.position += step,
                }
            }
            if finished {
                *voice = Voice::default();
            } else {
                voice.release = release;
                voice.delay = delay;
            }
        }
    }

    /// Whether [`Self::render`] leaves the signal out and only moves the voices
    /// ([`Self::set_silent`]).
    #[must_use]
    pub fn is_silent(&self) -> bool {
        self.silent
    }

    /// Makes [`Self::render`] and [`Self::render_tick`] move the voices on and write zeroes, mixing
    /// nothing. For an output no one hears and nothing reads (`--no-audio` with no dump): the
    /// voice state the game polls (a song ending, a freed slot) advances as it would, the
    /// per-sample mixing, filters and limiter are skipped. A mixer with a convolver loaded
    /// still renders in full, because a voice's tail there is part of when it ends.
    pub fn set_silent(&mut self, silent: bool) {
        self.silent = silent;
    }

    /// One simulation tick of a mixer whose samples nobody takes: the frame count and its
    /// remainder as [`Self::render_tick`] has them, and no buffer at all when the mixer is
    /// [silent](Self::set_silent). Otherwise the tick is rendered and dropped.
    pub fn advance_tick(&mut self, tick_hz: u32) {
        if self.silent && self.binaural.is_none() {
            let total = self.sample_rate + self.tick_frame_remainder;
            let tick_hz = tick_hz.max(1);
            self.tick_frame_remainder = total % tick_hz;
            self.music_tap.clear();
            self.advance_voices((total / tick_hz) as usize);
        } else {
            self.render_tick(tick_hz, &mut Vec::new());
        }
    }

    /// Renders exactly one simulation tick's worth of audio, appending to
    /// `out`.
    ///
    /// The frame count comes from the tick rate alone, never a wall clock, so
    /// the offline dump and a real-time stream produce the same samples for the
    /// same control sequence. Returns how many frames were written.
    pub fn render_tick(&mut self, tick_hz: u32, out: &mut Vec<f32>) -> usize {
        let tick_hz = tick_hz.max(1);
        // Whole frames plus whatever the last ticks left over - see
        // [`Mixer::tick_frame_remainder`].
        let total = self.sample_rate + self.tick_frame_remainder;
        let frames = (total / tick_hz) as usize;
        self.tick_frame_remainder = total % tick_hz;
        let at = out.len();
        out.resize(at + frames * CHANNELS, 0.0);
        self.render(&mut out[at..]);
        frames
    }
}

/// Low-pass coefficient and gain for a voice `front` of the listener under
/// [`SpatialMode::RearCue`]: `(1.0, 1.0)` ahead (the filter is then a bit-exact
/// pass), easing to the rear values dead behind.
///
/// **Chosen, not measured**: Pulse's original cannot tell front from back
/// (`docs/ghidra/functions/psp-pulse-usa/positional-audio.md`, "The angle loses
/// front from back"); HD's can, and plays its own law under
/// [`SpatialMode::Original`] ([`Mixer::set_rear_occlusion`]). Dead behind: one pole at [`REAR_CUTOFF_HZ`] and
/// [`REAR_GAIN`], both eased linearly in the rear half only.
fn rear_cue(front: f32, sample_rate: u32) -> (f32, f32) {
    let behind = (-front).clamp(0.0, 1.0);
    if behind <= 0.0 {
        return (1.0, 1.0);
    }
    let full = 1.0 - (-std::f32::consts::TAU * REAR_CUTOFF_HZ / sample_rate as f32).exp();
    (
        1.0 + behind * (full - 1.0),
        1.0 + behind * (REAR_GAIN - 1.0),
    )
}

/// Cutoff of the rear-cue low-pass for a voice dead behind the listener.
pub const REAR_CUTOFF_HZ: f32 = 2_500.0;

/// Gain of a voice dead behind the listener under the rear cue.
pub const REAR_GAIN: f32 = 0.8;

mod copies;
mod gate;
mod group;
mod hold;
mod modulate;
pub use copies::{CopyId, CopyLimit};
pub use modulate::{Modulate, Modulation, ModulatorId};

use gate::{Gate, voice_gate};
use group::{Group, LIMIT_GROUPS};

#[cfg(test)]
mod tests;
