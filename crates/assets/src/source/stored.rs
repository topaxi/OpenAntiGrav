//! Where an entry's bytes lie in a raw disc image, for a reader of its own that streams it: the
//! PSP port's music, read from the card while it plays.

use super::*;

impl Archives {
    /// The byte offset in the disc image, and the length, of the entry [`Self::read_name`]
    /// would give for `name`.
    ///
    /// `None` unless that is a stored entry of a WAD on a raw 2048-byte-sector image: a
    /// compressed image, a loose layer, a compressed entry and a PSARC have no such range.
    #[must_use]
    pub fn stored_in_image(&self, name: &str) -> Option<(u64, u64)> {
        let container = match self.holder_of(name)? {
            Held::Override | Held::Mod(_) | Held::Fallback => return None,
            Held::Patch(index) => &self.patch[index],
            Held::Data => &self.data,
            Held::Fe => self.fe.as_ref()?,
            Held::Extra(index) => &self.extra[index],
            Held::Pack(index) => &self.packs[index],
        };
        match container {
            Container::Wad(wad) => wad.stored_in_image(oag_formats::wad::hash_name(name)),
            Container::Psarc(_) => None,
        }
    }

    /// [`Self::stored_in_image`] for an entry of the data archive known by its hash alone.
    #[must_use]
    pub fn stored_in_image_hashed(&self, hash: u32) -> Option<(u64, u64)> {
        match &self.data {
            Container::Wad(wad) => wad.stored_in_image(hash),
            Container::Psarc(_) => None,
        }
    }
}
