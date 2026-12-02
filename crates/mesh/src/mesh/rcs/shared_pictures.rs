//! A `.gtf` picture decoded once for every build of one load that reads it through the same
//! source, on any thread.
//!
//! [`super::skin`] keeps a memo per model build, and on HD a circuit's textures are asked for by
//! several builds: the track model, then each pad class of the speed and weapon pads on their own
//! thread, which name the same floor, pit and pad textures. Each build read and decoded them again:
//! on Vineta K 165 MB of the 378 MB a launch inflates is a second inflate of an entry already
//! inflated (`docs/architecture/load-time.md`, "Ninth round"). The textures are just over the
//! read memo's per-entry cap, so it keeps none of them.
//!
//! **Open it only around builds whose `textures` read the same source.** The key is the path
//! alone, so a reader that rewrites paths (a livery folder) must not share one.
//!
//! **Uploaded and CPU textures are kept apart**: the key also carries whether a texture sink was
//! open when the picture decoded, because a picture decoded under a sink holds a view and no
//! texels, and a build run with the sink set aside reads texels
//! ([`crate::mesh_render::without_texture_sink`]).
//!
//! Two threads that ask for one path at once decode it once: the second waits for the first.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::mesh::ModelTexture;

type Slot = Arc<OnceLock<Option<Arc<ModelTexture>>>>;

/// Which decode of a path a picture is: two decodes of one file are two pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Decode {
    /// [`super::skin::decode_texture`]: the file's own texels, offered to the sink.
    Texture,
    /// A packed normal map unpacked to a plain one (`hull_normal`).
    UnpackedNormal,
}

type Key = (Decode, String, bool);

/// The pictures one load has decoded, by (decode, path, whether a sink was open). Cloning shares
/// it.
#[derive(Debug, Clone, Default)]
pub struct SharedPictures(Arc<Mutex<HashMap<Key, Slot>>>);

thread_local! {
    static CURRENT: RefCell<Option<SharedPictures>> = const { RefCell::new(None) };
}

impl SharedPictures {
    /// Runs `f` with this memo answering [`super::skin`]'s pictures on this thread, and puts back
    /// whatever was open before.
    pub fn scoped<R>(&self, f: impl FnOnce() -> R) -> R {
        struct Restore(Option<SharedPictures>);
        impl Drop for Restore {
            fn drop(&mut self) {
                let outer = self.0.take();
                CURRENT.with_borrow_mut(|current| *current = outer);
            }
        }
        let outer = CURRENT.with_borrow_mut(|current| current.replace(self.clone()));
        let _restore = Restore(outer);
        f()
    }

    /// How many distinct pictures were asked for.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.lock().map_or(0, |map| map.len())
    }

    /// Whether nothing was asked for.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// `path`'s picture from the open [`SharedPictures`], `decode`d by the first asker; with none
/// open, `decode`d here. `path` is the label the decode gives the texture, which is also what
/// makes two asks the same picture.
pub(super) fn picture(
    kind: Decode,
    path: &str,
    decode: impl FnOnce() -> Option<ModelTexture>,
) -> Option<Arc<ModelTexture>> {
    let Some(shared) = CURRENT.with_borrow(Clone::clone) else {
        return decode().map(Arc::new);
    };
    let key = (
        kind,
        path.to_string(),
        crate::mesh_render::texture_sink_is_open(),
    );
    let slot = {
        let Ok(mut map) = shared.0.lock() else {
            return decode().map(Arc::new);
        };
        map.entry(key).or_default().clone()
    };
    slot.get_or_init(|| decode().map(Arc::new)).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texture(label: &str) -> ModelTexture {
        ModelTexture::rgba8(label.to_string(), 1, 1, vec![1, 2, 3, 4], None)
    }

    #[test]
    fn a_path_decodes_once_per_scope_and_every_asker_gets_the_same_texture() {
        let shared = SharedPictures::default();
        let mut decodes = 0;
        let (first, second) = shared.scoped(|| {
            let first = picture(Decode::Texture, "a.gtf", || {
                decodes += 1;
                Some(texture("a"))
            });
            let second = picture(Decode::Texture, "a.gtf", || {
                decodes += 1;
                Some(texture("a"))
            });
            (first.unwrap(), second.unwrap())
        });
        assert_eq!(decodes, 1);
        assert!(Arc::ptr_eq(&first, &second));
        // Another thread under a clone of the memo takes the same texture.
        let other = shared.clone();
        let third = std::thread::spawn(move || {
            other.scoped(|| picture(Decode::Texture, "a.gtf", || Some(texture("b"))))
        })
        .join()
        .unwrap()
        .unwrap();
        assert!(Arc::ptr_eq(&first, &third));
    }

    #[test]
    fn with_no_scope_open_every_ask_decodes() {
        let mut decodes = 0;
        for _ in 0..2 {
            picture(Decode::Texture, "a.gtf", || {
                decodes += 1;
                Some(texture("a"))
            });
        }
        assert_eq!(decodes, 2);
    }
}
