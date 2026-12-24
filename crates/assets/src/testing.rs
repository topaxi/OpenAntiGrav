//! Hand-authored archives for this crate's own tests.
//!
//! Every byte here is written by these functions, per
//! [ADR-0006](../../../docs/architecture/adr/0006-no-copyrighted-content.md): a
//! test that needs an archive builds one rather than reading a player's disc.
//! The layout is the one in
//! [`docs/formats/wad.md`](../../../docs/formats/wad.md), which is also why
//! these are useful - if the writer here and the reader in `oag-formats` ever
//! disagree about the header, the tests stop passing.

use std::path::Path;

use oag_formats::wad::{BLOB_ALIGNMENT, ENTRY_LEN, HEADER_LEN, KNOWN_VERSION, hash_name};

/// A WAD holding one uncompressed blob per `(name, contents)` pair.
#[must_use]
pub fn wad(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let alignment = BLOB_ALIGNMENT as usize;
    let directory = HEADER_LEN + entries.len() * ENTRY_LEN;
    let mut offset = directory.div_ceil(alignment) * alignment;

    let count = u32::try_from(entries.len()).expect("a test archive of sane size");
    let mut out = Vec::new();
    out.extend_from_slice(&KNOWN_VERSION.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    for (name, blob) in entries {
        let len = u32::try_from(blob.len()).expect("a test blob of sane size");
        out.extend_from_slice(&hash_name(name).to_le_bytes());
        out.extend_from_slice(
            &u32::try_from(offset)
                .expect("a test archive of sane size")
                .to_le_bytes(),
        );
        // Stored, not compressed: the two size fields are equal, which is what
        // `Compression` reads as "stored" whatever bit 31 says.
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        // No `.max(1)`: an empty blob occupies nothing, so the next entry
        // starts where this one did. The writer below advances by the same
        // rule, and the two must agree or every offset after a zero-length
        // entry points 64 bytes past its own bytes - which reads as a bug in
        // the WAD reader rather than in this writer. An empty entry is exactly
        // what a pack's UI archives carry, so it is a real case to model.
        offset += blob.len().div_ceil(alignment) * alignment;
    }

    for (_, blob) in entries {
        let start = out.len().div_ceil(alignment) * alignment;
        out.resize(start, 0);
        out.extend_from_slice(blob);
    }
    out
}

/// Writes [`wad`] to `dir/name` and returns the path as a spec string.
///
/// # Panics
///
/// If the file cannot be written, which in a test means the temporary
/// directory is not usable and every assertion after it would be noise.
#[must_use]
pub fn write_wad(dir: &Path, name: &str, entries: &[(&str, &[u8])]) -> String {
    let path = dir.join(name);
    std::fs::write(&path, wad(entries)).expect("writing a test archive");
    path.to_string_lossy().into_owned()
}

/// A PSARC of one stored entry, `len` zero bytes long, under a manifest naming it.
#[must_use]
pub fn psarc(len: u16) -> Vec<u8> {
    let manifest = b"a.bin";
    let toc_len = 32_u32 + 2 * 30 + 2 * 2;
    let mut out = b"PSAR".to_vec();
    out.extend_from_slice(&1_u16.to_be_bytes());
    out.extend_from_slice(&3_u16.to_be_bytes());
    out.extend_from_slice(b"zlib");
    for field in [toc_len, 30, 2, 65536, 3] {
        out.extend_from_slice(&field.to_be_bytes());
    }
    let mut offset = u64::from(toc_len);
    for (block, size) in [(0_u32, manifest.len() as u64), (1, u64::from(len))] {
        out.extend_from_slice(&[0; 16]);
        out.extend_from_slice(&block.to_be_bytes());
        out.extend_from_slice(&size.to_be_bytes()[3..]);
        out.extend_from_slice(&offset.to_be_bytes()[3..]);
        offset += size;
    }
    out.extend_from_slice(&u16::try_from(manifest.len()).expect("short").to_be_bytes());
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(manifest);
    out.resize(out.len() + usize::from(len), 0);
    out
}

/// A directory of this test's own, cleared first so a rerun starts clean.
///
/// # Panics
///
/// If the directory cannot be created.
pub fn temp_dir(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("assets-{name}"))
}

#[cfg(test)]
mod tests {
    use super::{temp_dir, wad, write_wad};
    use crate::Archive;

    /// The writer and the directory it writes have to agree about a
    /// zero-length blob, which is the shape a DLC pack's UI archives carry.
    #[test]
    fn an_empty_entry_does_not_shift_the_entries_after_it() {
        let dir = temp_dir("empty-entry");
        let spec = write_wad(
            &dir,
            "Empty.wad",
            &[("first", b""), ("second", b"the bytes that matter")],
        );

        let mut archive = Archive::open(&spec).expect("the test archive");

        assert_eq!(archive.read_name("first").unwrap(), b"");
        assert_eq!(
            archive.read_name("second").unwrap(),
            b"the bytes that matter",
            "an empty entry before it must not move it"
        );
    }

    /// The invariant `docs/formats/wad.md` settles the layout with, checked
    /// against what this helper writes so a fixture cannot disagree with a
    /// real archive.
    #[test]
    fn the_offset_chain_closes() {
        let bytes = wad(&[("a", &[1; 100]), ("b", &[2; 3]), ("c", &[3; 64])]);
        let directory =
            oag_formats::wad::Directory::parse(&bytes, Some(bytes.len() as u64)).expect("parsing");

        for pair in directory.entries.windows(2) {
            assert_eq!(
                u64::from(pair[1].offset),
                u64::from(pair[0].offset + pair[0].size).div_ceil(64) * 64,
                "each blob starts where the last one ended, rounded up"
            );
        }
    }
}
