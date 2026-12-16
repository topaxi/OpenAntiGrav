//! [`MenuSfx`]: the front end's navigation sounds, played dry from the title's
//! front-end bank.
//!
//! The race's cues ride a tick of the simulation ([`super::Audio::race_tick`]);
//! these ride a player's press, so they start the moment the menu code asks and
//! hold no state beyond the decoded bank and the generator that picks among a
//! cue's alternates. Every trigger is recovered from Pulse's `BOOT.BIN`
//! (`docs/ghidra/functions/psp-pulse-usa/menu-sounds.md`); the cue names and
//! the bank are each title's own data ([`oag_title::SoundBanks::frontend`]).

use oag_core::Rng;

use super::CueTables;
use super::banks::Reading;
use super::{Audio, Banks, Cue, NameVoices, VoicePlace, start_voices};
use oag_assets::Archives;
use oag_gameplay::cue::TouchCue;

/// A different stream from [`super::SFX_SEED`]: a menu choosing an alternate
/// must not move which collision a later race picks.
const MENU_SEED: u64 = 0x0aa9_5f10_0000_6d65;

impl Banks {
    /// Reads the front end's navigation cues, [`Cue::FRONT_END`], and the results
    /// lines, [`Cue::RESULTS`], out of the
    /// title's front-end bank.
    ///
    /// Empty, with one report line, on a title whose
    /// [`oag_title::SoundBanks::frontend`] is `None`: silence and a line, never
    /// a bank borrowed from another title.
    #[must_use]
    pub fn load_front_end(
        archives: &mut Archives,
        banks: &oag_title::SoundBanks,
        tick: oag_title::SequenceTick,
        fury: bool,
    ) -> Self {
        let Some(front) = banks.frontend else {
            return Self {
                report: vec!["sfx: this title names no front-end sound bank".to_string()],
                ..Default::default()
            };
        };
        // The results bank is its own entry and its own title field: a title
        // that names none loads none of its cues rather than reporting a miss.
        let mut cues = Cue::FRONT_END.to_vec();
        if front.results.is_some() {
            cues.extend(Cue::RESULTS);
        }
        if front.cues.touch.is_some() {
            cues.extend(TouchCue::ALL.map(Cue::Touch));
        }
        // A cue the title names nothing for is silent by its data, not missing.
        cues.retain(|cue| {
            let focus = matches!(
                cue,
                Cue::MenuUp
                    | Cue::MenuDown
                    | Cue::MenuLeft
                    | Cue::MenuRight
                    | Cue::Touch(TouchCue::Focus)
            );
            !focus || cue.front_end_name(&front.cues, fury).is_some()
        });
        let read = match front.hashed {
            Some(tick) => Reading {
                hashed: true,
                ..Reading::plain(tick, banks.cue_level_law.value)
            },
            None => Reading::plain(tick, banks.cue_level_law.value),
        };
        Self::load_cues(archives, banks, false, read, &cues, &|cue| {
            cue.front_end_name(&front.cues, fury).unwrap_or(cue.name())
        })
    }
}

/// The decoded front-end bank and its generator.
#[derive(Debug, Clone)]
pub struct MenuSfx {
    banks: Banks,
    names: NameVoices,
    rng: Rng,
}

impl MenuSfx {
    /// Reads [`Cue::FRONT_END`] out of the title's front-end bank, in the
    /// Fury style when `fury` (HD's `accept_fury` and `reject_fury`). Never fails;
    /// a title without one, or a cue that will not decode, is a line in
    /// [`Self::report`] and silence.
    #[must_use]
    pub fn load(
        archives: &mut oag_assets::Archives,
        banks: &oag_title::SoundBanks,
        tick: oag_title::SequenceTick,
        fury: bool,
    ) -> Self {
        let mut loaded = Banks::load_front_end(archives, banks, tick, fury);
        let names = NameVoices::load(archives, banks, tick);
        loaded.report.extend(names.report().iter().cloned());
        Self {
            banks: loaded,
            names,
            rng: Rng::new(MENU_SEED),
        }
    }

    /// What loading did, one line per cue.
    #[must_use]
    pub fn report(&self) -> &[String] {
        &self.banks.report
    }

    /// Whether `cue` decoded and would sound.
    #[must_use]
    pub fn has(&self, cue: Cue) -> bool {
        self.banks.voices_available(cue)
    }

    /// Starts `cue` on `audio`'s mixer, at full volume and centred.
    ///
    /// Returns whether anything started. Nothing is substituted for a cue that
    /// did not load.
    pub fn play(&mut self, audio: &Audio, cue: Cue) -> bool {
        let Some(voices) = self.banks.voices(cue, &mut self.rng) else {
            return false;
        };
        audio.output.with_mixer(|mixer| {
            !start_voices(mixer, &voices, cue.bus(), VoicePlace::DRY).is_empty()
        })
    }

    /// Whether the team whose `soundregister` is `value` has a name voice.
    #[must_use]
    pub fn has_team_name(&self, value: u8) -> bool {
        self.names.has_team(value)
    }

    /// Whether the circuit whose `soundregister` is `value` has a name voice.
    #[must_use]
    pub fn has_circuit_name(&self, value: u8) -> bool {
        self.names.has_circuit(value)
    }

    /// Speaks the team's name: `TMTX_NAME` with the team's `soundregister`
    /// written to the table slot its guards read. Silent, and `false`, for a
    /// value the bank holds no command for.
    pub fn play_team_name(&mut self, audio: &Audio, value: u8) -> bool {
        self.names.play_team(audio, &mut self.rng, value)
    }

    /// Speaks the circuit's name: `TRTX_NAME` with the circuit's
    /// `soundregister` in its slot. See [`Self::play_team_name`].
    pub fn play_circuit_name(&mut self, audio: &Audio, value: u8) -> bool {
        self.names.play_circuit(audio, &mut self.rng, value)
    }
}
