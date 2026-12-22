//! A held cue's voices that ride a craft, one list per grid slot: the magstrip hum
//! ([`Cue::Magstrip`]), a destroyed craft's `~SHIP_DESTROYED` and `~SHIP_ONFIRE`, and
//! the `~SHIELD` of every craft but the player's.
//!
//! The start cue starts a craft's voices and its stop cue ends them; between, they
//! follow the craft, as the original's group is anchored to the ship's transform.
//! Neither reaches the one-shot path ([`Cue::held`]). A cue whose list runs
//! ([`Banks::program`]) holds the open list in place of drawn voices.

use oag_audio::{Mixer, VoiceId};
use oag_core::Rng;
use oag_core::math::Vec3;

use super::CueTables;
use super::layers::{self, Program, Where as VoicePlace};
use super::ranges::Range;
use super::repeating::TICK_SECONDS;
use super::{Banks, Cue, CueEvent, Playing, place};

/// One start cue's voices, by grid slot.
#[derive(Debug)]
pub(super) struct Voices {
    cue: Cue,
    /// Whether these ride crafts other than the player's: they run
    /// [`Banks::others_program`] and are silent where there is none.
    others: bool,
    /// The authored range of the craft's emitter, where the title has one.
    range: Option<Range>,
    held: [Vec<VoiceId>; oag_gameplay::MAX_SHIPS],
    playing: [Option<Box<Playing>>; oag_gameplay::MAX_SHIPS],
}

/// How loud and where `slot` is heard from. A craft out of range or with no pose
/// is silent, not refused: the hum is held and the craft may return to range.
fn heard(
    (cue, range): (Cue, Option<Range>),
    slot: usize,
    listener: &oag_audio::Listener,
    craft: &[Option<(Vec3, f32)>],
) -> VoicePlace {
    if let Some(range) = range {
        let at = craft.get(slot).and_then(Option::as_ref);
        return at
            .and_then(|&(at, _)| range.heard(at, 1.0, listener))
            .unwrap_or(VoicePlace {
                gain: 0.0,
                pan: None,
                front: 1.0,
            });
    }
    // Placed off its craft whoever owns it, so no seat is the dry one.
    let placed = place(CueEvent::new(cue, slot), listener, craft, usize::MAX);
    VoicePlace {
        gain: placed.map_or(0.0, |p| p.gain),
        pan: placed.and_then(|p| p.pan),
        front: placed.map_or(1.0, |p| p.front),
    }
}

/// How many draws to spend finding a looping waveform.
const DRAWS: usize = 64;

/// One draw of `cue` that loops, or failing that the first draw.
///
/// Chosen, not measured. `~magstrip01` is a tree of 35 waveforms the reader flattens
/// into uniform alternates (the load report says so), about seven looping. The
/// original starts it by name and stops the group on the falling edge, so what it
/// holds is a loop; this port cannot yet tell which leaf the tree resolves to,
/// and a one-shot would end a second into a visit it should last, so it draws
/// until one loops. The destroyed craft's two loops are drawn the same way.
fn held_draw(cue: Cue, banks: &Banks, rng: &mut Rng) -> Option<Vec<layers::CueVoice>> {
    // A Wwise event marks its own loops: every layer it starts sounds.
    if let Some(event) = banks.held_voices(cue, rng) {
        return Some(event);
    }
    let first = banks.voices(cue, rng)?;
    if first.iter().all(|voice| voice.looping) {
        return Some(first);
    }
    for _ in 0..DRAWS {
        if let Some(draw) = banks.voices(cue, rng)
            && draw.iter().all(|voice| voice.looping)
        {
            return Some(draw);
        }
    }
    Some(first)
}

impl Voices {
    /// A holder of `cue`'s voices.
    pub(super) fn new(cue: Cue) -> Self {
        Self {
            cue,
            others: false,
            range: None,
            held: Default::default(),
            playing: Default::default(),
        }
    }

    /// [`Self::new`] for crafts other than the player's.
    fn others(cue: Cue) -> Self {
        Self {
            others: true,
            ..Self::new(cue)
        }
    }

    fn program<'a>(&self, banks: &'a Banks) -> Option<&'a Program> {
        if self.others {
            banks.others_program(self.cue)
        } else {
            banks.program(self.cue)
        }
    }

    /// Follows a level per slot, as against the start and stop cues: opens each
    /// slot's list when it goes up and releases it when it drops. Does nothing
    /// where the title has no list for it.
    pub(super) fn level(
        &mut self,
        up: [bool; oag_gameplay::MAX_SHIPS],
        mixer: &mut Mixer,
        banks: &Banks,
        rng: &mut Rng,
        listener: &oag_audio::Listener,
        craft: &[Option<(Vec3, f32)>],
    ) {
        if self.program(banks).is_none() {
            return;
        }
        self.range = banks.range(self.cue);
        for (slot, up) in up.into_iter().enumerate() {
            // An emitter with an authored range ends its held cues out of it, and starts them
            // over on the way back in.
            let up = up
                && (self.range.is_none()
                    || heard((self.cue, self.range), slot, listener, craft)
                        .pan
                        .is_some());
            match (up, self.playing[slot].is_some()) {
                (true, false) => self.start(slot, mixer, banks, rng, listener, craft),
                (false, true) => self.stop(slot, mixer, rng),
                _ => {}
            }
        }
    }

    /// Raises `slot`'s hum, replacing any it still holds.
    pub(super) fn start(
        &mut self,
        slot: usize,
        mixer: &mut Mixer,
        banks: &Banks,
        rng: &mut Rng,
        listener: &oag_audio::Listener,
        craft: &[Option<(Vec3, f32)>],
    ) {
        self.stop(slot, mixer, rng);
        self.range = banks.range(self.cue);
        if let Some(program) = self.program(banks) {
            let exponent = banks.ship_exponent(listener, craft);
            let range = self.range.map(|range| range.under(exponent));
            let at = heard((self.cue, range), slot, listener, craft);
            if let Some(playing) = self.playing.get_mut(slot) {
                let opened = Playing::open(program, mixer, self.cue.bus(), at, rng);
                *playing = Some(Box::new(opened));
                log::trace!(
                    "sfx: held {:?} opened on slot {slot}, running its list",
                    self.cue
                );
            }
            return;
        }
        if self.others {
            return;
        }
        let Some(started) = held_draw(self.cue, banks, rng) else {
            return;
        };
        if let Some(held) = self.held.get_mut(slot) {
            *held = layers::start(
                mixer,
                &started,
                self.cue.bus(),
                heard((self.cue, self.range), slot, listener, craft),
            );
            log::trace!(
                "sfx: held {:?} opened on slot {slot}, {} voice(s)",
                self.cue,
                held.len()
            );
        }
    }

    /// Ends `slot`'s hum, as the game stops the handle.
    pub(super) fn stop(&mut self, slot: usize, mixer: &mut Mixer, rng: &mut Rng) {
        if let Some(playing) = self.playing.get_mut(slot).and_then(Option::take) {
            log::trace!("sfx: held {:?} released on slot {slot}", self.cue);
            playing.release(mixer, self.cue.bus(), rng);
        }
        if let Some(held) = self.held.get_mut(slot) {
            if !held.is_empty() {
                log::trace!(
                    "sfx: held {:?} released on slot {slot}, {} voice(s)",
                    self.cue,
                    held.len()
                );
            }
            for id in held.drain(..) {
                mixer.stop(id);
            }
        }
    }

    /// Moves every held hum with its craft, runs an open list on, and forgets a
    /// voice the pool took back.
    pub(super) fn follow(
        &mut self,
        mixer: &mut Mixer,
        rng: &mut Rng,
        listener: &oag_audio::Listener,
        craft: &[Option<(Vec3, f32)>],
        exponent: Option<f32>,
    ) {
        let range = self.range.map(|range| range.under(exponent));
        for (slot, playing) in self.playing.iter_mut().enumerate() {
            if let Some(playing) = playing {
                let at = heard((self.cue, range), slot, listener, craft);
                playing.place(mixer, at);
                playing.advance(TICK_SECONDS, mixer, self.cue.bus(), at, rng);
            }
        }
        for (slot, held) in self.held.iter_mut().enumerate() {
            held.retain(|&id| mixer.is_playing(id));
            if held.is_empty() {
                continue;
            }
            let at = heard((self.cue, range), slot, listener, craft);
            for &id in held.iter() {
                mixer.set_gain(id, at.gain);
                mixer.set_pan(id, at.pan);
                mixer.set_front(id, at.front);
            }
        }
    }

    /// Ends every hum without a release, for leaving the race.
    pub(super) fn stop_all(&mut self, mixer: &mut Mixer) {
        for playing in self.playing.iter_mut().filter_map(Option::take) {
            playing.stop(mixer);
        }
        for id in self.held.iter_mut().flat_map(|held| held.drain(..)) {
            mixer.stop(id);
        }
    }
}

/// The start and stop cue of every held voice that rides a craft.
const PAIRS: [(Cue, Cue); 3] = [
    (Cue::Magstrip, Cue::MagstripStop),
    (Cue::ShipDestroyed, Cue::ShipDestroyedStop),
    (Cue::ShipOnFire, Cue::ShipOnFireStop),
];

/// Every [`PAIRS`] holder, and the shields of the crafts other than the player's.
#[derive(Debug)]
pub(super) struct Set {
    voices: [Voices; PAIRS.len()],
    shields: Voices,
}

impl Default for Set {
    fn default() -> Self {
        Self {
            voices: PAIRS.map(|(start, _)| Voices::new(start)),
            shields: Voices::others(Cue::Shield),
        }
    }
}

impl Set {
    /// Acts on `cue` when it starts or stops one of the pairs; `false` for any other cue.
    pub(super) fn handle(
        &mut self,
        event: CueEvent,
        mixer: &mut Mixer,
        banks: &Banks,
        rng: &mut Rng,
        listener: &oag_audio::Listener,
        craft: &[Option<(Vec3, f32)>],
    ) -> bool {
        let (cue, slot) = (event.cue, usize::from(event.slot));
        for (voices, (start, stop)) in self.voices.iter_mut().zip(PAIRS) {
            if cue == start {
                voices.start(slot, mixer, banks, rng, listener, craft);
                return true;
            }
            if cue == stop {
                voices.stop(slot, mixer, rng);
                return true;
            }
        }
        false
    }

    /// Holds `~SHIELD` on the emitter of every shielded craft but `player_slot`'s,
    /// which plays dry ([`super::repeating::Held::drive_shield`]).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shields(
        &mut self,
        mut shielded: [bool; oag_gameplay::MAX_SHIPS],
        player_slot: usize,
        mixer: &mut Mixer,
        banks: &Banks,
        rng: &mut Rng,
        listener: &oag_audio::Listener,
        craft: &[Option<(Vec3, f32)>],
    ) {
        if let Some(player) = shielded.get_mut(player_slot) {
            *player = false;
        }
        self.shields
            .level(shielded, mixer, banks, rng, listener, craft);
    }

    /// Where `slot`'s `~SHIELD` is heard from, gain and pan, and how many of its
    /// voices sound, while it is open.
    pub(super) fn shield_at(
        &self,
        slot: usize,
        mixer: &Mixer,
    ) -> Option<(f32, Option<f32>, usize)> {
        let playing = self.shields.playing.get(slot)?.as_ref()?;
        let at = playing.at();
        Some((at.gain, at.pan, playing.sounding(mixer)))
    }

    /// Moves every held voice with its craft.
    pub(super) fn follow(
        &mut self,
        mixer: &mut Mixer,
        rng: &mut Rng,
        banks: &Banks,
        listener: &oag_audio::Listener,
        craft: &[Option<(Vec3, f32)>],
    ) {
        let exponent = banks.ship_exponent(listener, craft);
        for voices in self.voices.iter_mut().chain([&mut self.shields]) {
            voices.follow(mixer, rng, listener, craft, exponent);
        }
    }

    /// Ends every held voice.
    pub(super) fn stop_all(&mut self, mixer: &mut Mixer) {
        for voices in self.voices.iter_mut().chain([&mut self.shields]) {
            voices.stop_all(mixer);
        }
    }
}
