//! A waveform decoded once per bank load, whatever number of cues bind it.
//!
//! HD's banks bind one waveform from many cues: the four `~ABRes` loops are reached 42 times
//! each through the cue records, layer timelines and crossfade tables a race walks, and on Vineta
//! K 90 MB of waveform data decoded to PCM for 14 MB of distinct waveforms
//! (`docs/architecture/load-time.md`, "Ninth round"). [`scoped`] opens one memo for a load and
//! [`super::banks::decode_waveform`] answers from it; every cue that binds a waveform then shares
//! one `Arc` of its samples.
//!
//! The key is the waveform's own bytes and its codec, so an answer is the decode of exactly those
//! bytes: a bank read twice, or two banks that ship one waveform, share it too.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
struct Memo {
    adpcm: HashMap<Box<[u8]>, Arc<[i16]>>,
    pcm16: HashMap<Box<[u8]>, Arc<[i16]>>,
}

thread_local! {
    static MEMO: RefCell<Option<Memo>> = const { RefCell::new(None) };
}

/// Runs `f` with waveform decodes memoised on this thread; a nested call keeps the outer memo.
pub fn scoped<R>(f: impl FnOnce() -> R) -> R {
    struct Close(bool);
    impl Drop for Close {
        fn drop(&mut self) {
            if self.0 {
                MEMO.with_borrow_mut(|memo| *memo = None);
            }
        }
    }
    let opened = MEMO.with_borrow_mut(|memo| {
        let open = memo.is_none();
        if open {
            *memo = Some(Memo::default());
        }
        open
    });
    let _close = Close(opened);
    f()
}

/// `data`'s samples under the codec `adpcm` names, `decode`d once per open memo.
pub(super) fn decoded(
    adpcm: bool,
    data: &[u8],
    decode: impl FnOnce(&[u8]) -> Vec<i16>,
) -> Arc<[i16]> {
    let known = MEMO.with_borrow(|memo| {
        let memo = memo.as_ref()?;
        let map = if adpcm { &memo.adpcm } else { &memo.pcm16 };
        Some(map.get(data).cloned())
    });
    match known {
        Some(Some(samples)) => samples,
        Some(None) => {
            let samples: Arc<[i16]> = decode(data).into();
            MEMO.with_borrow_mut(|memo| {
                if let Some(memo) = memo.as_mut() {
                    let map = if adpcm {
                        &mut memo.adpcm
                    } else {
                        &mut memo.pcm16
                    };
                    map.insert(data.into(), Arc::clone(&samples));
                }
            });
            samples
        }
        None => decode(data).into(),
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
                decoded(true, &[1, 2], decode),
                decoded(true, &[1, 2], decode),
                decoded(false, &[1, 2], decode),
            )
        });
        assert!(Arc::ptr_eq(&a, &b));
        assert!(!Arc::ptr_eq(&a, &c));
        assert_eq!(decodes.get(), 2);
        // Closed: every ask decodes.
        decoded(true, &[1, 2], decode);
        assert_eq!(decodes.get(), 3);
    }
}
