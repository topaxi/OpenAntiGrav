//! Finding a four-byte tag in a whole file. A race load scans every material file for both
//! program tags, so the scan passes over a block without the first byte in one vector compare.

/// Bytes compared at a time.
const BLOCK: usize = 32;

/// Where `tag` first starts in `data`.
pub(crate) fn find(data: &[u8], tag: &[u8; 4]) -> Option<usize> {
    let starts = data.len().checked_sub(3)?;
    let mut at = 0;
    while at < starts {
        let end = starts.min(at + BLOCK);
        let block = &data[at..end];
        // No early exit, which is what lets the compiler compare the block as a vector.
        let any = block.iter().fold(false, |any, &b| any | (b == tag[0]));
        if any && let Some(i) = (at..end).find(|&i| data[i..].starts_with(tag)) {
            return Some(i);
        }
        at = end;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::find;

    /// The same answer as a walk over every window, with the tag at every place in a buffer of
    /// every length around the block size, among bytes that start a tag and do not finish one.
    #[test]
    fn it_finds_what_a_window_walk_finds() {
        let tag = b"GXP\0";
        for len in 0..80 {
            for filler in [0u8, b'G', b'X'] {
                let plain = vec![filler; len];
                assert_eq!(find(&plain, tag), None, "{len}");
                for at in 0..len {
                    let mut data = plain.clone();
                    let end = len.min(at + 4);
                    data[at..end].copy_from_slice(&tag[..end - at]);
                    let want = data.windows(4).position(|w| w == tag);
                    assert_eq!(find(&data, tag), want, "{len} {filler} {at}");
                }
            }
        }
    }
}
