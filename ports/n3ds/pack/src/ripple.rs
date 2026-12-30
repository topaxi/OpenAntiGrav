//! Where each road vertex the Quake's wave can lift stands in a packed circuit's vertices. A
//! file of its own beside the pack, because packing renumbers and merges vertices and the
//! wave names them as the circuit's own file does.
//!
//! Little-endian: `OAGR`, a count, then entries of class, source vertex and packed vertex,
//! sorted by class and source vertex.

use alloc::vec::Vec;

const MAGIC: [u8; 4] = *b"OAGR";
const ENTRY: usize = 9;

/// One packed vertex the wave can lift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    /// 0 the road, 1 the speed pads, 2 the weapon pads.
    pub class: u8,
    /// The vertex's index among its class's, as the file's batches walk to it.
    pub source: u32,
    /// The vertex's index among the whole pack's, in draw order.
    pub packed: u32,
}

/// The file holding `entries`.
#[must_use]
pub fn write(entries: &[Entry]) -> Vec<u8> {
    let mut sorted = entries.to_vec();
    sorted.sort_unstable();
    let mut out = Vec::with_capacity(8 + sorted.len() * ENTRY);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&(sorted.len() as u32).to_le_bytes());
    for entry in sorted {
        out.push(entry.class);
        out.extend_from_slice(&entry.source.to_le_bytes());
        out.extend_from_slice(&entry.packed.to_le_bytes());
    }
    out
}

/// The entries of a file [`write`] made, `None` for anything else.
#[must_use]
pub fn read(data: &[u8]) -> Option<Vec<Entry>> {
    let rest = data.strip_prefix(&MAGIC)?;
    let (count, rest) = rest.split_first_chunk::<4>()?;
    if rest.len() != u32::from_le_bytes(*count) as usize * ENTRY {
        return None;
    }
    let word = |at: &[u8]| u32::from_le_bytes([at[0], at[1], at[2], at[3]]);
    Some(
        rest.chunks_exact(ENTRY)
            .map(|e| Entry {
                class: e[0],
                source: word(&e[1..]),
                packed: word(&e[5..]),
            })
            .collect(),
    )
}

/// The packed vertices of `source` in `class`, in `entries` as [`read`] gives them.
///
/// `near` is kept between calls: a wave names its vertices mostly in the file's order, and
/// the entry after the last one found is tried before the map is searched.
pub fn of<'a>(
    entries: &'a [Entry],
    class: u8,
    source: u32,
    near: &mut usize,
) -> impl Iterator<Item = u32> + 'a {
    let key = (class, source);
    let first = |at: usize| {
        entries.get(at).is_some_and(|e| (e.class, e.source) == key)
            && (at == 0 || (entries[at - 1].class, entries[at - 1].source) < key)
    };
    let start = if first(*near) {
        *near
    } else {
        entries.partition_point(|e| (e.class, e.source) < key)
    };
    let found = entries[start..]
        .iter()
        .take_while(|e| (e.class, e.source) == key)
        .count();
    *near = start + found;
    entries[start..start + found].iter().map(|e| e.packed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_vertex_finds_every_packed_one_after_the_round_trip() {
        let entry = |class, source, packed| Entry {
            class,
            source,
            packed,
        };
        let entries = [
            entry(1, 4, 90),
            entry(0, 4, 12),
            entry(0, 4, 7),
            entry(0, 5, 8),
        ];
        let back = read(&write(&entries)).expect("a file we wrote");
        let mut near = 0;
        let mut find = |class, source| of(&back, class, source, &mut near).collect::<Vec<_>>();
        // In the file's order, against it, and a vertex the map does not hold.
        assert_eq!(find(0, 4), [7, 12]);
        assert_eq!(find(0, 5), [8]);
        assert_eq!(find(1, 4), [90]);
        assert_eq!(find(0, 4), [7, 12]);
        assert!(find(2, 4).is_empty());
        assert_eq!(read(&write(&entries)[..9]), None);
    }
}
