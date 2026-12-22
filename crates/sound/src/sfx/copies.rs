//! A bank cue's instance limit on its way to the mixer: which handlers of a play have one, and
//! the admission of a play's voices against them
//! (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`).
//!
//! A hashed bank (2048's `SBlk` version 5) is played by the Vita's rule. On an older bank a
//! cue is limited only where the loader set the title's [`LimitRule`] on the bank: the weapons
//! bank's cues.

use std::sync::Arc;

use oag_audio::{CopyId, CopyLimit, Mixer};
use oag_formats::sblk::timeline::Handler;
use oag_formats::sblk::{Bank, Cue, LimitRule};

use super::layers::CueVoice;

/// One limited handler of a play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandlerLimit {
    /// Which handler of the play this is: the voices that name it are one copy.
    handler: usize,
    /// The handler's share of the cue's level ([`Handler::scale`]).
    scale: f32,
    limit: CopyLimit,
}

impl HandlerLimit {
    /// What the handler's cue allows.
    #[must_use]
    pub fn limit(&self) -> CopyLimit {
        self.limit
    }
}

/// The copy limits of the handlers a voice belongs to, outermost first.
pub(super) fn limits_of(limits: &Limits) -> Vec<CopyLimit> {
    limits.iter().map(HandlerLimit::limit).collect()
}

/// The limited handlers a voice belongs to, outermost first; empty where nothing limits it.
pub type Limits = Arc<[HandlerLimit]>;

fn rule_of(bank: &Bank) -> Option<LimitRule> {
    if bank.is_hashed() {
        Some(LimitRule::VITA)
    } else {
        bank.limit_rule
    }
}

fn copy_limit(bank: &Bank, cue: &Cue) -> Option<CopyLimit> {
    let rule = rule_of(bank)?;
    let limit = cue.instance_limit()?;
    Some(CopyLimit {
        cue: (u64::from(bank.cue_table_hash()) << 16) | u64::from(cue.index),
        copies: limit.copies,
        cut_quietest: limit.cut_quietest,
        cut_oldest: limit.cut_oldest,
        quietest_needs_louder: rule.quietest_needs_louder,
        counts_stopping: rule.counts_stopping,
    })
}

/// The limit of a play of `cue` that has the one handler.
pub(super) fn of_cue(bank: &Bank, cue: &Cue) -> Limits {
    let one = copy_limit(bank, cue).map(|limit| HandlerLimit {
        handler: 0,
        scale: 1.0,
        limit,
    });
    one.into_iter().collect()
}

/// Per handler of a walked play, its own limit and those of the handlers it ends with.
pub(super) fn of_handlers(bank: &Bank, handlers: &[Handler]) -> Vec<Limits> {
    let mut out: Vec<Limits> = Vec::with_capacity(handlers.len());
    for (index, handler) in handlers.iter().enumerate() {
        let mut chain = handler
            .parent
            .and_then(|parent| out.get(parent))
            .map_or_else(Vec::new, |limits| limits.to_vec());
        let asked = handler.parent.is_none() || rule_of(bank).is_some_and(|r| r.children_asked);
        let own = asked
            .then(|| bank.cue(handler.cue))
            .flatten()
            .and_then(|cue| copy_limit(bank, &cue));
        chain.extend(own.map(|limit| HandlerLimit {
            handler: index,
            scale: handler.scale,
            limit,
        }));
        out.push(chain.into());
    }
    out
}

/// `voices` counting against no cue.
pub(super) fn unlimited(voices: Vec<CueVoice>) -> Vec<CueVoice> {
    voices
        .into_iter()
        .map(|voice| voice.limited(&Limits::default()))
        .collect()
}

/// The handlers of one play the mixer has answered for, so the voices of one handler join one
/// copy.
#[derive(Debug, Default)]
pub(super) struct Admission {
    answered: Vec<(usize, Option<CopyId>)>,
}

impl Admission {
    /// The copies a voice under `limits` joins, played at `gain`; `None` where one of its
    /// handlers was refused and the voice does not start.
    ///
    /// A child's limit is asked as the play starts, though the original asks it when the list
    /// reaches the child: an approximation for a child behind a delay.
    pub(super) fn admit(
        &mut self,
        mixer: &mut Mixer,
        limits: &Limits,
        gain: f32,
    ) -> Option<Vec<CopyId>> {
        let mut copies = Vec::with_capacity(limits.len());
        for own in limits.iter() {
            let known = self.answered.iter().find(|(h, _)| *h == own.handler);
            let answer = match known {
                Some(&(_, answer)) => answer,
                None => {
                    let answer = mixer.admit_copy(&own.limit, gain, own.scale);
                    // It has no voice until the whole chain is admitted.
                    if let Some(copy) = answer {
                        mixer.keep_copy(copy);
                    }
                    self.answered.push((own.handler, answer));
                    answer
                }
            };
            copies.push(answer?);
        }
        Some(copies)
    }

    /// Every voice of the play has started: its copies last as long as their voices.
    pub(super) fn settle(&self, mixer: &mut Mixer) {
        for copy in self.answered.iter().filter_map(|(_, answer)| *answer) {
            mixer.settle_copy(copy);
        }
    }

    /// Whether a limit turned any of the play away.
    pub(super) fn refused(&self) -> bool {
        self.answered.iter().any(|(_, answer)| answer.is_none())
    }
}

/// A one-handler limit for a test: `copies` at once, the quietest or the oldest cut.
#[cfg(test)]
pub(super) fn one(cue: u64, copies: i8, cut_quietest: bool, cut_oldest: bool) -> Limits {
    Arc::new([HandlerLimit {
        handler: 0,
        scale: 1.0,
        limit: CopyLimit {
            cue,
            copies,
            cut_quietest,
            cut_oldest,
            quietest_needs_louder: false,
            counts_stopping: false,
        },
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfx::layers::{Where, start};
    use oag_audio::{Bus, Sound};

    /// `ROCKEXPLWALL`'s shape: the first voice a play starts is a child's, and the cue itself
    /// allows one copy.
    #[test]
    fn a_play_whose_first_voice_is_a_childs_still_counts_as_a_copy_of_its_own_cue() {
        let own = |handler, copies| HandlerLimit {
            handler,
            scale: 1.0,
            limit: CopyLimit {
                cue: handler as u64,
                copies,
                cut_quietest: false,
                cut_oldest: true,
                quietest_needs_louder: false,
                counts_stopping: false,
            },
        };
        let sound = Arc::new(Sound::new(vec![1_000; 48_000], 1, 48_000).expect("sound"));
        let voice = |limits: &[HandlerLimit]| {
            CueVoice::plain(Arc::clone(&sound), false).limited(&limits.into())
        };
        let play = [voice(&[own(0, 1), own(1, 8)]), voice(&[own(0, 1)])];
        let mut mixer = Mixer::new(48_000);
        let first = start(&mut mixer, &play, Bus::Sfx, Where::DRY);
        let second = start(&mut mixer, &play, Bus::Sfx, Where::DRY);
        mixer.render(&mut vec![0.0; 2 * 4_800]);
        assert!(first.iter().all(|&id| !mixer.is_playing(id)));
        assert!(second.iter().all(|&id| mixer.is_playing(id)));
        assert_eq!((mixer.copies_of(0), mixer.copies_of(1)), (1, 1));
        // A copy with nothing left to sound is not kept.
        mixer.render(&mut vec![0.0; 2 * 48_000]);
        assert_eq!((mixer.copies_of(0), mixer.copies_of(1)), (0, 0));
    }
}
