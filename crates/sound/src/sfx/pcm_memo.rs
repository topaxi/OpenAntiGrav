//! A waveform decoded once per bank load, whatever number of cues bind it.
//!
//! HD's banks bind one waveform from many cues: the four `~ABRes` loops are reached 42 times
//! each through the cue records, layer timelines and crossfade tables a race walks, and a decode
//! per cue turns 14 MB of distinct waveforms into 90 MB of decoding on Vineta K
//! (`docs/architecture/load-time.md`, "Ninth round"). [`scoped`] opens one memo for a load and
//! [`super::banks::decode_waveform`] answers from it; every cue that binds a waveform then shares
//! one `Arc` of its samples.
//!
//! The key is the waveform's own bytes and its codec, so an answer is the decode of exactly those
//! bytes: a bank read twice, or two banks that ship one waveform, share it too. The hash reads a
//! few bytes of the waveform ([`Sampled`]); the map still compares every byte before it answers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use oag_audio::Adpcm;
use oag_bytes::ByteOrder;

/// Hashes a byte string by its length and three 16-byte windows (start, middle, end), so a lookup
/// costs the same for a 4 KiB waveform and a 4 MiB one. Hashing every byte with the standard
/// hasher costs a bank load whose waveforms are all distinct (Pure's) 0.1 %.
#[derive(Default)]
struct Sampled(u64);

impl Hasher for Sampled {
    fn write(&mut self, bytes: &[u8]) {
        const WINDOW: usize = 16;
        let mut mix = |byte: u8| self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        for byte in bytes.len().to_le_bytes() {
            mix(byte);
        }
        let middle = bytes.len().saturating_sub(WINDOW) / 2;
        for start in [0, middle, bytes.len().saturating_sub(WINDOW)] {
            for &byte in bytes.iter().skip(start).take(WINDOW) {
                mix(byte);
            }
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type Waveforms = HashMap<Box<[u8]>, Arc<Vec<i16>>, BuildHasherDefault<Sampled>>;

/// How a waveform's bytes decode: part of the memo key.
#[derive(Debug, Clone, Copy)]
pub(super) enum Codec {
    Adpcm,
    Pcm16(ByteOrder),
}

/// What a load makes of a PS-ADPCM waveform.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Form {
    /// PCM samples, for this engine's mixer.
    #[default]
    Decoded,
    /// The bytes as the bank holds them ([`oag_audio::Sound::adpcm`]), for a host whose
    /// hardware decodes them. A cue that lays waveforms out into one sound is left to its flat
    /// pick.
    Adpcm,
}

#[derive(Default)]
struct Memo {
    form: Form,
    adpcm: Waveforms,
    kept: HashMap<Box<[u8]>, Arc<Adpcm>, BuildHasherDefault<Sampled>>,
    pcm16_big: Waveforms,
    pcm16_little: Waveforms,
}

impl Memo {
    fn map(&self, codec: Codec) -> &Waveforms {
        match codec {
            Codec::Adpcm => &self.adpcm,
            Codec::Pcm16(ByteOrder::Big) => &self.pcm16_big,
            Codec::Pcm16(ByteOrder::Little) => &self.pcm16_little,
        }
    }

    fn map_mut(&mut self, codec: Codec) -> &mut Waveforms {
        match codec {
            Codec::Adpcm => &mut self.adpcm,
            Codec::Pcm16(ByteOrder::Big) => &mut self.pcm16_big,
            Codec::Pcm16(ByteOrder::Little) => &mut self.pcm16_little,
        }
    }
}

thread_local! {
    static MEMO: RefCell<Option<Memo>> = const { RefCell::new(None) };
}

/// The form the open scope asks for; [`Form::Decoded`] where none is open.
pub(super) fn form() -> Form {
    MEMO.with_borrow(|memo| memo.as_ref().map_or(Form::Decoded, |memo| memo.form))
}

/// Whether the open scope keeps waveforms compressed, for a host that pays for every byte it
/// holds.
#[must_use]
pub fn compressed() -> bool {
    form() == Form::Adpcm
}

/// `data` compressed, held once per open memo.
pub(super) fn kept(data: &[u8]) -> Arc<Adpcm> {
    MEMO.with_borrow_mut(|memo| match memo {
        Some(memo) => Arc::clone(
            memo.kept
                .entry(data.into())
                .or_insert_with(|| Arc::new(Adpcm::new(data))),
        ),
        None => Arc::new(Adpcm::new(data)),
    })
}

/// Runs `f` with waveform decodes memoised on this thread; a nested call keeps the outer memo
/// and its form.
pub fn scoped<R>(f: impl FnOnce() -> R) -> R {
    if MEMO.with_borrow(Option::is_some) {
        return f();
    }
    scoped_as(Form::Decoded, f)
}

/// [`scoped`] with a memo of its own that makes `form` of every PS-ADPCM waveform.
///
/// The scope is this thread's: a waveform loaded on another thread while `f` runs is **not**
/// covered and decodes to PCM.
pub fn scoped_as<R>(form: Form, f: impl FnOnce() -> R) -> R {
    struct Close(Option<Memo>);
    impl Drop for Close {
        fn drop(&mut self) {
            MEMO.with_borrow_mut(|memo| *memo = self.0.take());
        }
    }
    let _close = Close(MEMO.with_borrow_mut(|memo| {
        memo.replace(Memo {
            form,
            ..Memo::default()
        })
    }));
    f()
}

/// `data`'s samples under `codec`, `decode`d once per open memo.
pub(super) fn decoded(
    codec: Codec,
    data: &[u8],
    decode: impl FnOnce(&[u8]) -> Vec<i16>,
) -> Arc<Vec<i16>> {
    let known = MEMO.with_borrow(|memo| {
        let memo = memo.as_ref()?;
        Some(memo.map(codec).get(data).cloned())
    });
    match known {
        Some(Some(samples)) => samples,
        Some(None) => {
            let samples = Arc::new(decode(data));
            MEMO.with_borrow_mut(|memo| {
                if let Some(memo) = memo.as_mut() {
                    memo.map_mut(codec)
                        .insert(data.into(), Arc::clone(&samples));
                }
            });
            samples
        }
        None => Arc::new(decode(data)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_waveform_decodes_once_per_scope_and_a_codec_is_part_of_the_key() {
        let decodes = std::cell::Cell::new(0);
        let decode = |data: &[u8]| {
            decodes.set(decodes.get() + 1);
            data.iter().map(|&b| i16::from(b)).collect()
        };
        let (a, b, c) = scoped(|| {
            (
                decoded(Codec::Adpcm, &[1, 2], decode),
                decoded(Codec::Adpcm, &[1, 2], decode),
                decoded(Codec::Pcm16(ByteOrder::Big), &[1, 2], decode),
            )
        });
        assert!(Arc::ptr_eq(&a, &b));
        assert!(!Arc::ptr_eq(&a, &c));
        assert_eq!(decodes.get(), 2);
        // Closed: every ask decodes.
        decoded(Codec::Adpcm, &[1, 2], decode);
        assert_eq!(decodes.get(), 3);
    }

    #[test]
    fn a_compressed_scope_ends_with_it_and_reaches_no_other_thread() {
        assert_eq!(form(), Form::Decoded);
        scoped_as(Form::Adpcm, || {
            assert_eq!(form(), Form::Adpcm);
            scoped(|| assert_eq!(form(), Form::Adpcm, "a nested load keeps it"));
            std::thread::scope(|threads| {
                threads.spawn(|| scoped(|| assert_eq!(form(), Form::Decoded)));
            });
        });
        assert_eq!(form(), Form::Decoded);
        scoped(|| assert_eq!(form(), Form::Decoded));
    }

    #[test]
    fn waveforms_that_differ_only_outside_the_hashed_windows_are_two_waveforms() {
        let a = vec![0_u8; 256];
        let mut b = a.clone();
        b[40] = 1;
        let (first, second) = scoped(|| {
            (
                decoded(Codec::Adpcm, &a, |d| {
                    d.iter().map(|&x| i16::from(x)).collect()
                }),
                decoded(Codec::Adpcm, &b, |d| {
                    d.iter().map(|&x| i16::from(x)).collect()
                }),
            )
        });
        assert_eq!((first[40], second[40]), (0, 1));
    }
}
