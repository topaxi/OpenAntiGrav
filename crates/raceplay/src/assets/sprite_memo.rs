//! A particle sprite decoded once for every effect of one load that names it.
//!
//! Several effects name one picture (HD Fury's `plasmarings_1024x1024.gtf` is four effects'
//! and `explosion_fijets_8x8.gtf` three), and each is over the read memo's per-entry cap, so
//! without this every effect inflates and decodes it again (`docs/architecture/load-time.md`,
//! "Eleventh round"). The key is the archive entry the sprite is read from; one scope is one
//! load's one archive set. A sprite that did not decode is remembered too, so an absent
//! entry is looked up once.
//!
//! A sprite's pixels are an `Arc`, so each effect's clone shares the one decode.

use std::cell::RefCell;
use std::collections::HashMap;

use oag_fx::psys::sprite::Sprite;

type Memo = HashMap<String, Option<Sprite>>;

thread_local! {
    static CURRENT: RefCell<Option<Memo>> = const { RefCell::new(None) };
}

/// Runs `f` with an empty memo open on this thread, and puts back whatever was open before.
pub(crate) fn scoped<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Memo>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let outer = self.0.take();
            CURRENT.with_borrow_mut(|current| *current = outer);
        }
    }
    let outer = CURRENT.with_borrow_mut(|current| current.replace(Memo::new()));
    let _restore = Restore(outer);
    f()
}

/// The sprite of `entry` from the open memo, `decode`d by the first asker; with none open,
/// `decode`d here.
pub(super) fn sprite(entry: &str, decode: impl FnOnce() -> Option<Sprite>) -> Option<Sprite> {
    let open = CURRENT.with_borrow(Option::is_some);
    if !open {
        return decode();
    }
    if let Some(hit) = CURRENT.with_borrow(|memo| memo.as_ref().and_then(|m| m.get(entry).cloned()))
    {
        return hit;
    }
    // `decode` runs outside the borrow: it reads an archive and may itself ask for a sprite.
    let made = decode();
    CURRENT.with_borrow_mut(|memo| {
        if let Some(memo) = memo {
            memo.insert(entry.to_string(), made.clone());
        }
    });
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one() -> Sprite {
        Sprite {
            width: 1,
            height: 1,
            rgba: vec![1, 2, 3, 4].into(),
            chain: None,
        }
    }

    #[test]
    fn an_entry_decodes_once_per_scope_and_shares_its_pixels() {
        let mut decodes = 0;
        let (a, b, gone) = scoped(|| {
            let a = sprite("a.gtf", || {
                decodes += 1;
                Some(one())
            });
            let b = sprite("a.gtf", || {
                decodes += 1;
                Some(one())
            });
            let gone = (
                sprite("b.gtf", || {
                    decodes += 1;
                    None
                }),
                sprite("b.gtf", || {
                    decodes += 1;
                    None
                }),
            );
            (a.unwrap(), b.unwrap(), gone)
        });
        assert_eq!(decodes, 2);
        assert!(std::sync::Arc::ptr_eq(&a.rgba, &b.rgba));
        assert_eq!(gone, (None, None));
    }

    #[test]
    fn with_no_scope_open_every_ask_decodes_and_a_scope_starts_empty() {
        let mut decodes = 0;
        for _ in 0..2 {
            sprite("a.gtf", || {
                decodes += 1;
                Some(one())
            });
        }
        assert_eq!(decodes, 2);
        scoped(|| sprite("a.gtf", || Some(one())));
        scoped(|| {
            sprite("a.gtf", || {
                decodes += 1;
                Some(one())
            })
        });
        assert_eq!(decodes, 3);
    }
}
