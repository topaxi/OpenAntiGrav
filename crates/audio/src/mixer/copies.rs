//! The instance limit of a cue: how many copies of it sound at once, and which is cut for one
//! more (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`).
//!
//! The mixer keeps the register because the limit is counted over everything that sounds, whoever
//! started it. A cue without a limit never enters it.

use super::{Mixer, VoiceId};

/// How many copies of one cue may sound at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyLimit {
    /// Names the cue: equal for every start of it, and for no other cue.
    pub cue: u64,
    /// The most copies at once. Zero refuses every start.
    pub copies: i8,
    /// Whether the quietest copy may be cut, which goes before [`Self::cut_oldest`].
    pub cut_quietest: bool,
    /// Whether the oldest copy may be cut. With neither, a start at the limit is refused.
    pub cut_oldest: bool,
}

/// One admitted copy of a cue. Stale once the copy has ended or been cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyId(u64);

/// A copy the register counts.
#[derive(Debug, Clone)]
struct Copy {
    id: u64,
    cue: u64,
    voices: Vec<VoiceId>,
    /// The gain it was started at, which stands until a voice joins.
    gain: f32,
    /// What the copy's own level is of its voices' gain ([`Mixer::admit_copy`]).
    scale: f32,
    /// Whether the copy lives on with no voice sounding ([`Mixer::keep_copy`]).
    kept: bool,
}

/// Every copy that may still sound, oldest first.
#[derive(Debug, Clone, Default)]
pub(super) struct Copies {
    live: Vec<Copy>,
    next: u64,
}

impl Mixer {
    /// Admits one more copy of the cue `limit` names, cutting the copy that gives way when the
    /// cue is at its limit. `None` refuses the start.
    ///
    /// `gain` is what the copy's voices are to be played at and `scale` the part of its level
    /// that is not in their gain; the quietest is the copy with the smallest product now, and
    /// the earlier one of two equals.
    ///
    /// A cut copy's voices stop as [`Self::stop`] stops them, and from then on it is not
    /// counted, though they are still fading.
    pub fn admit_copy(&mut self, limit: &CopyLimit, gain: f32, scale: f32) -> Option<CopyId> {
        let mut live = std::mem::take(&mut self.copies.live);
        live.retain(|copy| copy.kept || copy.voices.iter().any(|&id| self.is_playing(id)));
        let mut counted = 0_i32;
        let mut quietest: Option<(usize, f32)> = None;
        let mut oldest = None;
        for (at, copy) in live.iter().enumerate() {
            if copy.cue != limit.cue {
                continue;
            }
            counted += 1;
            oldest = oldest.or(Some(at));
            let level = self.level_of_copy(copy);
            if quietest.is_none_or(|(_, least)| level < least) {
                quietest = Some((at, level));
            }
        }
        let admitted = if counted < i32::from(limit.copies) {
            true
        } else {
            let victim = quietest
                .filter(|_| limit.cut_quietest)
                .map(|(at, _)| at)
                .or(oldest.filter(|_| limit.cut_oldest))
                .filter(|_| limit.copies != 0);
            if let Some(at) = victim {
                for id in live.remove(at).voices {
                    self.stop(id);
                }
            }
            victim.is_some()
        };
        let id = admitted.then(|| {
            self.copies.next += 1;
            live.push(Copy {
                id: self.copies.next,
                cue: limit.cue,
                voices: Vec::new(),
                gain,
                scale,
                kept: false,
            });
            CopyId(self.copies.next)
        });
        self.copies.live = live;
        id
    }

    /// Makes `voice` part of `copy`: the copy lives while any of its voices does, and is cut with
    /// all of them. A stale copy does nothing.
    pub fn join_copy(&mut self, copy: CopyId, voice: VoiceId) {
        if let Some(copy) = self.copies.live.iter_mut().find(|c| c.id == copy.0) {
            copy.voices.push(voice);
        }
    }

    /// Counts `copy` until [`Self::retire_copy`] or a cut, its voices sounding or not, as a cue
    /// whose list still runs does between its key-ons. A stale copy does nothing.
    pub fn keep_copy(&mut self, copy: CopyId) {
        if let Some(copy) = self.copies.live.iter_mut().find(|c| c.id == copy.0) {
            copy.kept = true;
        }
    }

    /// Undoes [`Self::keep_copy`]: `copy` counts while a voice of it sounds. A stale copy does
    /// nothing.
    pub fn settle_copy(&mut self, copy: CopyId) {
        if let Some(copy) = self.copies.live.iter_mut().find(|c| c.id == copy.0) {
            copy.kept = false;
        }
    }

    /// Takes `copy` out of the count without stopping its voices: a cue its game has stopped no
    /// longer counts, whatever tail it still plays.
    pub fn retire_copy(&mut self, copy: CopyId) {
        self.copies.live.retain(|c| c.id != copy.0);
    }

    /// Whether `copy` has not been cut or retired. One whose voices have all ended is forgotten
    /// at the next [`Self::admit_copy`], unless it is [kept](Self::keep_copy).
    #[must_use]
    pub fn has_copy(&self, copy: CopyId) -> bool {
        self.copies.live.iter().any(|c| c.id == copy.0)
    }

    /// How many copies of `cue` ([`CopyLimit::cue`]) sound now.
    #[must_use]
    pub fn copies_of(&self, cue: u64) -> usize {
        self.copies
            .live
            .iter()
            .filter(|c| c.cue == cue)
            .filter(|c| c.kept || c.voices.iter().any(|&id| self.is_playing(id)))
            .count()
    }

    /// How loud `copy` is now: the gain its first live voice is played at, without the share of
    /// it the waveform brings ([`super::Sound::pan_volume_gain`]), times the copy's own scale.
    fn level_of_copy(&self, copy: &Copy) -> f32 {
        let gain = copy.voices.iter().find_map(|&id| {
            let voice = self.voice(id)?;
            let own = voice.sound.as_ref()?.pan_volume_gain();
            (own > 0.0).then(|| voice.gain / own)
        });
        gain.unwrap_or(copy.gain) * copy.scale
    }
}

#[cfg(test)]
mod tests;
