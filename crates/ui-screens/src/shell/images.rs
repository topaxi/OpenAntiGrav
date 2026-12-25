//! Resolving a front-end `Image`'s `src` when it is a `hash:`-prefixed spec
//! rather than a name.
//!
//! [`EntryRef`]'s own `hash:` spelling: a `src`-less widget backed by a
//! content-scan find is the same shape of gap a boot movie with no recovered
//! name has.

use oag_assets::EntryRef;

/// The hash `src` addresses, if it uses the `hash:` spelling.
///
/// `None` for an ordinary name, which the front end's FE-then-Data search
/// handles unchanged: this is consulted first and only short-circuits that
/// search when it matches.
#[must_use]
pub fn hash_spec(src: &str) -> Option<u32> {
    match EntryRef::parse(src) {
        EntryRef::Hash(hash) => Some(hash),
        EntryRef::Name(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_prefixed_spec_parses_to_its_hash() {
        assert_eq!(hash_spec("hash:3af18d90"), Some(0x3af1_8d90));
    }

    #[test]
    fn an_ordinary_name_is_not_a_hash_spec() {
        assert_eq!(hash_spec(r"Data\FE\Images\Real.mip"), None);
    }
}
