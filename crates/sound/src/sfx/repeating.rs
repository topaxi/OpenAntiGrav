//! A cue whose command list runs while it is held, played for as long as it is.
//!
//! `~BLOWUP` re-keys a waveform on a loop while the explosion holds
//! the handler, and `~ROCKLOCK` beeps at the tempo a cue parameter picks; HD's
//! `~AUTOPILOT` and travel loops do the same over a longer list, and HD's
//! `~SHIELD` and `~LEACHATTACH` keep modulating after theirs ends. All stop only
//! when the game releases the handle, so none is a finite
//! [`Timeline`](super::layers::Timeline). [`Playing`] drives the list's
//! [`Runner`](oag_formats::sblk::runner::Runner) from the simulation tick and
//! starts each key-on with the sub-tick delay that keeps beeps at their authored
//! spacing, not a 60 Hz grid.

use oag_audio::{Bus, CopyId, Mixer, ModulatorId, Play, VoiceId};
use oag_core::Rng;

use super::CueTables;
use super::layers::{CueVoice, Program, RearPan, Where, bend_pitch, pan_for, start_panned};
use super::modulated::{Modulated, bearing};
use super::{Banks, Cue};

/// One voice a handle has keyed that may still be sounding.
#[derive(Debug, Clone, Copy)]
struct Live {
    id: VoiceId,
    /// The bend range of its descriptor, down and up.
    range: (i8, i8),
    angle: i32,
    rear: RearPan,
    /// Whether the voices of its play take their authored angles.
    panned: bool,
}

/// A held cue's open handle: its list part-way through, and the voices it
/// has keyed that may still be sounding.
#[derive(Debug, Clone)]
pub struct Playing {
    program: Program,
    /// Seconds of play the list has been advanced through.
    now: f64,
    voices: Vec<Live>,
    /// Where the handle was last heard, which its release plays from.
    at: Where,
    /// The handler's bend the live voices were last set to.
    bend: i16,
    /// The pan offset and level the live voices were last set to, which a
    /// modulator moves.
    pan_offset: i32,
    level: f32,
    /// 2048's modulators of this handler, which the mixer steps.
    modulator: Option<ModulatorId>,
    keyed: usize,
    /// What the handle counts as against its cue's instance limit, where it has one.
    copy: Option<CopyId>,
    /// Its cue was at the limit when it opened, or another copy has cut it since: it keys
    /// nothing more, and stays silent until its owner lets go of it.
    cut: bool,
}

impl Playing {
    /// Opens `program` and runs its zero-delay prefix, as `Scream_StartSound`
    /// does before it hands the handle back.
    pub fn open(program: &Program, mixer: &mut Mixer, bus: Bus, at: Where, rng: &mut Rng) -> Self {
        Self::open_with(program, mixer, bus, at, rng, None)
    }

    /// [`Self::open`] with `severity` as cue variable 0, where the caller's
    /// emitter holds one: the list may branch on it before it keys anything.
    pub fn open_with(
        program: &Program,
        mixer: &mut Mixer,
        bus: Bus,
        at: Where,
        rng: &mut Rng,
        severity: Option<i8>,
    ) -> Self {
        let mut playing = Self {
            program: program.clone(),
            now: 0.0,
            voices: Vec::new(),
            at,
            bend: 0,
            pan_offset: 0,
            level: 1.0,
            modulator: None,
            keyed: 0,
            copy: None,
            cut: false,
        };
        if let Some(own) = program.limits.first() {
            playing.copy = mixer.admit_copy(&own.limit(), at.gain, 1.0);
            playing.cut = playing.copy.is_none();
        }
        if let Some(severity) = severity {
            playing.set_parameter(0, severity);
        }
        let grains = playing.program.runner.start(&mut || rng.next_u32());
        playing.key(grains, 0.0, mixer, bus, at);
        playing.keep(mixer);
        playing
    }

    /// Counts the handle for as long as its list runs or a voice of it sounds.
    fn keep(&mut self, mixer: &mut Mixer) {
        if self.program.runner.live() || self.is_sounding(mixer) {
            if let Some(copy) = self.copy {
                mixer.keep_copy(copy);
            }
        } else {
            self.retire(mixer);
        }
    }

    /// Takes the handle out of its cue's count.
    fn retire(&mut self, mixer: &mut Mixer) {
        if let Some(copy) = self.copy.take() {
            mixer.retire_copy(copy);
        }
    }

    /// Whether the instance limit has silenced the handle.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.cut
    }

    /// Moves the live voices to `at`, each keeping its own angle from the
    /// emitter, as the original's emitter update does for a held cue.
    pub fn place(&mut self, mixer: &mut Mixer, at: Where) {
        self.at = at;
        self.refresh(mixer);
    }

    /// Writes the handle's gain, pan and front onto every live voice.
    fn refresh(&self, mixer: &mut Mixer) {
        let at = self.at;
        for voice in &self.voices {
            mixer.set_gain(voice.id, at.gain * self.level);
            let angle = voice.angle + self.pan_offset;
            mixer.set_pan(voice.id, pan_for(at, angle, voice.panned, voice.rear));
            if self.modulator.is_some() {
                mixer.set_bearing(voice.id, bearing(at, angle));
            }
            mixer.set_front(voice.id, at.front);
        }
    }

    /// How many of the list's voices are still sounding.
    #[must_use]
    pub fn sounding(&self, mixer: &Mixer) -> usize {
        self.voices
            .iter()
            .filter(|v| mixer.is_playing(v.id))
            .count()
    }

    /// Whether any voice the list has keyed is still sounding.
    #[must_use]
    pub fn is_sounding(&self, mixer: &Mixer) -> bool {
        self.voices.iter().any(|v| mixer.is_playing(v.id))
    }

    /// The degrees a modulator adds to the voices' pan, and the gain it takes
    /// them to.
    #[must_use]
    pub fn modulation(&self) -> (i32, f32) {
        (self.pan_offset, self.level)
    }

    /// Where the handle was last heard.
    #[must_use]
    pub fn at(&self) -> Where {
        self.at
    }

    /// The handler's bend as the list has left it.
    #[must_use]
    pub fn bend(&self) -> i16 {
        self.program.runner.bend()
    }

    /// How many voices the list has keyed on since it opened, sounding or not.
    #[must_use]
    pub fn keyed(&self) -> usize {
        self.keyed
    }

    /// Writes the handle's cue parameter, as `Scream_SetCueParameter` does.
    pub fn set_parameter(&mut self, index: usize, value: i8) {
        self.program.runner.set_parameter(index, value);
    }

    /// Advances the list by `seconds` of simulation time, keying on whatever
    /// falls due and holding it back by how far into the tick it falls.
    pub fn advance(&mut self, seconds: f64, mixer: &mut Mixer, bus: Bus, at: Where, rng: &mut Rng) {
        self.at = at;
        self.voices.retain(|v| mixer.is_playing(v.id));
        if self.copy.is_some_and(|copy| !mixer.has_copy(copy)) {
            // Cut by a newer copy, which ends it as its game would: with its list's tail.
            self.copy = None;
            let grains = self.program.runner.release(&mut || rng.next_u32());
            self.key(grains, 0.0, mixer, bus, at);
            self.voices.clear();
            self.cut = true;
        }
        if self.cut {
            return;
        }
        let end = self.now + seconds;
        loop {
            let next =
                f64::from(self.program.runner.tick_count() + 1) / self.program.ticks_per_second;
            if next >= end || !self.program.runner.live() {
                break;
            }
            let grains = self.program.runner.tick(&mut || rng.next_u32());
            self.key(grains, (next - self.now).max(0.0), mixer, bus, at);
        }
        self.now = end;
        self.keep(mixer);
    }

    /// Ends the handle without its release: every voice it keyed stops,
    /// sounding or not yet. For leaving a race.
    pub fn stop(mut self, mixer: &mut Mixer) {
        self.retire(mixer);
        for voice in self.voices {
            mixer.stop(voice.id);
        }
    }

    /// Freezes the handle's voices for a pause; the mixer's release of its held voices lets
    /// them run on.
    pub(super) fn hold(&self, mixer: &mut Mixer) {
        for voice in &self.voices {
            mixer.hold(voice.id);
        }
    }

    /// The game's stop of the handle: its voices stop, then the commands after
    /// the list's `0x2b` play, untracked
    /// ([`Runner::release`](oag_formats::sblk::runner::Runner::release)).
    pub fn release(mut self, mixer: &mut Mixer, bus: Bus, rng: &mut Rng) {
        for voice in self.voices.drain(..) {
            mixer.stop(voice.id);
        }
        self.retire(mixer);
        let grains = self.program.runner.release(&mut || rng.next_u32());
        let at = self.at;
        self.key(grains, 0.0, mixer, bus, at);
    }

    /// Gives the mixer the modulators a step has just started, with the voices already keyed,
    /// and starts them again for a `keying` step whose voices before it have all ended.
    fn modulate(&mut self, mixer: &mut Mixer, offset: f64, keying: bool) {
        let runner = &mut self.program.runner;
        let started = runner.take_modulators();
        let alive = self.modulator.is_some_and(|id| mixer.has_modulator(id));
        let modulators = match started {
            Some(modulators) => modulators,
            None if keying && !alive => match runner.running_modulators() {
                Some(modulators) => modulators.clone(),
                None => return,
            },
            None => return,
        };
        let modulated = Modulated::new(modulators, self.program.ticks_per_second);
        if let Some(id) = self.modulator
            && modulated.replace(mixer, id, offset)
        {
            return;
        }
        let id = modulated.start(mixer, offset);
        self.modulator = Some(id);
        for voice in &self.voices {
            let angle = voice.angle + self.pan_offset;
            mixer.modulate(id, voice.id, bearing(self.at, angle));
        }
    }

    fn key(
        &mut self,
        grains: Vec<oag_formats::sblk::timeline::Grain>,
        offset: f64,
        mixer: &mut Mixer,
        bus: Bus,
        at: Where,
    ) {
        if self.cut {
            return;
        }
        // 2048's `0x29`: what the handler holds stops before this step's key-ons.
        if self.program.runner.take_key_off() {
            for voice in self.voices.drain(..) {
                mixer.stop(voice.id);
            }
        }
        // `Scream_SetVoiceBend` is the handler's: it reaches the voices already
        // keyed as well as the ones keyed after it.
        let bend = self.program.runner.bend();
        if bend != self.bend {
            self.bend = bend;
            for voice in &self.voices {
                let (down, up) = voice.range;
                mixer.set_pitch(voice.id, bend_pitch(f32::from(bend), down, up));
            }
        }
        let modulation = (
            self.program.runner.pan_offset(),
            self.program.runner.level(),
        );
        if modulation != self.modulation() {
            (self.pan_offset, self.level) = modulation;
            self.at = at;
            self.refresh(mixer);
        }
        self.modulate(mixer, offset, !grains.is_empty());
        let panned = self.program.panned || grains.iter().any(|g| g.angle != 0);
        for grain in &grains {
            let Some(layer) = self.program.layers.get(&grain.sound.command) else {
                continue;
            };
            let range = layer.bend.map_or((0, 0), |b| (b.down, b.up));
            let voice = CueVoice {
                sound: layer.sound.clone(),
                looping: layer.looping,
                delay: offset,
                angle: layer.angle + self.pan_offset,
                rear: layer.rear,
                pitch: bend_pitch(f32::from(bend), range.0, range.1),
                // The list as a whole is the copy, not each voice it keys.
                limits: Default::default(),
                // Handed over below: the handler outlives this key-on.
                modulated: None,
            };
            let heard = Where {
                gain: at.gain * self.level,
                ..at
            };
            let ids = start_panned(mixer, std::slice::from_ref(&voice), bus, heard, panned);
            self.keyed += 1;
            for (copy, &id) in self.copy.iter().zip(&ids) {
                mixer.join_copy(*copy, id);
            }
            if let Some(modulator) = self.modulator {
                for &id in &ids {
                    mixer.modulate(modulator, id, bearing(at, voice.angle));
                }
            }
            self.voices.extend(ids.into_iter().map(|id| Live {
                id,
                range,
                angle: layer.angle,
                rear: layer.rear,
                panned,
            }));
        }
    }
}

/// The race's open unplaced handles: the explosion, the lock-on tone, the
/// Autopilot and the player's shield. Each drive method returns whether a
/// program played the cue, so a title with none keeps its caller's one-shot path.
#[derive(Default)]
pub struct Held {
    shield: Option<Playing>,
    blowup: Option<Playing>,
    lock: Option<Playing>,
    autopilot: Option<Playing>,
    /// The lock tone on a title whose list does not run: the one voice it holds
    /// and the reticle state it was last started for.
    lock_voice: Option<VoiceId>,
    lock_state: oag_race::sight::State,
}

pub(super) const TICK_SECONDS: f64 = 1.0 / super::super::TICK_HZ as f64;

impl Held {
    /// The player's `~SHIELD`: opened when the shield comes up and released when it
    /// drops. HD plays it on the craft's emitter (`Craft_ActivateShield`); this
    /// port plays the player's dry, the other crafts' on theirs
    /// ([`super::slot_held::Set::shields`]). See [`Cue::Shield`].
    pub fn drive_shield(
        &mut self,
        up: bool,
        banks: &Banks,
        mixer: &mut Mixer,
        rng: &mut Rng,
        cockpit: bool,
    ) -> bool {
        let Some(program) = banks.seen_program(Cue::Shield, cockpit) else {
            return false;
        };
        let program = &program.for_player(banks);
        let bus = Cue::Shield.bus();
        match (up, self.shield.is_some()) {
            (true, false) => {
                self.shield = Some(Playing::open(program, mixer, bus, Where::DRY, rng));
                log::trace!("sfx: held Shield opened, running its list");
            }
            (false, true) => {
                if let Some(playing) = self.shield.take() {
                    log::trace!("sfx: held Shield released");
                    playing.release(mixer, bus, rng);
                }
            }
            _ => {}
        }
        if let Some(playing) = &mut self.shield {
            playing.advance(TICK_SECONDS, mixer, bus, Where::DRY, rng);
        }
        true
    }

    /// `~BLOWUP`: opened when the player's craft starts exploding, re-keying its
    /// list until it ends. See [`Cue::Blowup`].
    pub fn drive_blowup(
        &mut self,
        exploding: bool,
        banks: &Banks,
        mixer: &mut Mixer,
        rng: &mut Rng,
    ) -> bool {
        let Some(program) = banks.program(Cue::Blowup) else {
            return false;
        };
        let bus = Cue::Blowup.bus();
        match (exploding, self.blowup.is_some()) {
            (true, false) => {
                self.blowup = Some(Playing::open(program, mixer, bus, Where::DRY, rng));
            }
            (false, true) => {
                if let Some(playing) = self.blowup.take() {
                    playing.stop(mixer);
                }
            }
            _ => {}
        }
        if let Some(playing) = &mut self.blowup {
            playing.advance(TICK_SECONDS, mixer, bus, Where::DRY, rng);
        }
        true
    }

    /// `~AUTOPILOT`: opened when the player's Autopilot starts running and
    /// released when it ends, which plays the list's tail. HD fires it unplaced
    /// (`Sound_PlayBankCue`) and stops it in `Autopilot_Update`; so does Pulse
    /// (`docs/ghidra/functions/psp-pulse-usa/autopilot-sound-end.md`). See
    /// [`Cue::Autopilot`].
    pub fn drive_autopilot(
        &mut self,
        active: bool,
        banks: &Banks,
        mixer: &mut Mixer,
        rng: &mut Rng,
    ) -> bool {
        let Some(program) = banks.program(Cue::Autopilot) else {
            return false;
        };
        let bus = Cue::Autopilot.bus();
        match (active, self.autopilot.is_some()) {
            (true, false) => {
                self.autopilot = Some(Playing::open(program, mixer, bus, Where::DRY, rng));
                log::trace!("sfx: held Autopilot opened, running its list");
            }
            (false, true) => {
                if let Some(playing) = self.autopilot.take() {
                    log::trace!("sfx: held Autopilot released");
                    playing.release(mixer, bus, rng);
                }
            }
            _ => {}
        }
        if let Some(playing) = &mut self.autopilot {
            playing.advance(TICK_SECONDS, mixer, bus, Where::DRY, rng);
        }
        true
    }

    /// `~ROCKLOCK`: one handle from the first frame the reticle has anything,
    /// parameter `0` seeking and `1` locked, stopped when the target goes
    /// (`HudSight_UpdateTone`'s shape). See [`Cue::LockOn`].
    ///
    /// Where the list does not run, one of the cue's two waveforms stands for
    /// each state and at most one voice of it is ever held: a looping waveform
    /// is restarted on each change of state and stopped when the target goes, a
    /// one-shot blips on the forward changes alone (locked back to seeking, a
    /// target sliding off the nose, would chatter).
    pub fn drive_sight(
        &mut self,
        state: oag_race::sight::State,
        banks: &Banks,
        mixer: &mut Mixer,
        rng: &mut Rng,
    ) {
        use oag_race::sight::State;
        let bus = Cue::LockOn.bus();
        let previous = std::mem::replace(&mut self.lock_state, state);
        if state != previous {
            log::trace!("sfx: lock tone {state:?}");
        }
        if let Some(program) = banks.program(Cue::LockOn) {
            match state {
                State::Absent => {
                    if let Some(playing) = self.lock.take() {
                        playing.stop(mixer);
                    }
                }
                State::Seeking | State::Locked => {
                    let playing = self
                        .lock
                        .get_or_insert_with(|| Playing::open(program, mixer, bus, Where::DRY, rng));
                    playing.set_parameter(0, i8::from(state == State::Locked));
                    playing.advance(TICK_SECONDS, mixer, bus, Where::DRY, rng);
                }
            }
            return;
        }
        if state == previous {
            return;
        }
        let index = match state {
            State::Absent => {
                if let Some(id) = self.lock_voice.take() {
                    mixer.stop(id);
                }
                return;
            }
            State::Seeking => 0,
            State::Locked => 1,
        };
        let Some((sound, looping)) = banks.pick_at(Cue::LockOn, index) else {
            return;
        };
        let forward = matches!(
            (previous, state),
            (State::Absent, State::Seeking) | (State::Seeking, State::Locked)
        );
        if !(looping || forward) {
            return;
        }
        if let Some(id) = self.lock_voice.take() {
            mixer.stop(id);
        }
        self.lock_voice = mixer.play(if looping {
            Play::looping(sound, bus)
        } else {
            Play::once(sound, bus)
        });
    }

    /// Takes the `~AUTOPILOT` handle out, held, so that ending the race's other sounds leaves
    /// it to the resume.
    pub(super) fn hold_autopilot(&mut self, mixer: &mut Mixer) -> Option<Playing> {
        if let Some(playing) = &self.autopilot {
            playing.hold(mixer);
        }
        self.autopilot.take()
    }

    /// Gives back what [`Self::hold_autopilot`] took.
    pub(super) fn restore_autopilot(&mut self, playing: Option<Playing>) {
        self.autopilot = playing;
    }

    /// Releases every open handle, on leaving the race.
    pub fn stop_all(&mut self, mixer: &mut Mixer) {
        let open = [
            self.shield.take(),
            self.blowup.take(),
            self.lock.take(),
            self.autopilot.take(),
        ];
        for playing in open.into_iter().flatten() {
            playing.stop(mixer);
        }
        if let Some(id) = self.lock_voice.take() {
            mixer.stop(id);
        }
        self.lock_state = oag_race::sight::State::Absent;
    }
}
