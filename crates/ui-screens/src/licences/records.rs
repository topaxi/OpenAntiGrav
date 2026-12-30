//! The plain records a console's licence list is baked into by `build.rs`, which includes this
//! file, and read back from by the program: every string is its length and its bytes, every
//! list its count and its items, and the whole is compressed with zlib
//! (`docs/tools/licences.md`, "On the consoles").

/// Writes records in the order [`Read`] takes them.
#[derive(Default)]
pub struct Write(pub Vec<u8>);

impl Write {
    pub fn count(&mut self, count: usize) {
        let count = u32::try_from(count).expect("a list or string of four GiB");
        self.0.extend_from_slice(&count.to_le_bytes());
    }

    pub fn string(&mut self, value: &str) {
        self.count(value.len());
        self.0.extend_from_slice(value.as_bytes());
    }

    pub fn strings<'a>(&mut self, values: impl ExactSizeIterator<Item = &'a str>) {
        self.count(values.len());
        for value in values {
            self.string(value);
        }
    }
}

/// Reads what [`Write`] wrote.
pub struct Read<'a>(pub &'a [u8]);

impl Read<'_> {
    /// `None` where the data ends early.
    pub fn count(&mut self) -> Option<usize> {
        let (head, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        usize::try_from(u32::from_le_bytes(*head)).ok()
    }

    pub fn string(&mut self) -> Option<String> {
        let length = self.count()?;
        let (bytes, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        String::from_utf8(bytes.to_vec()).ok()
    }

    pub fn strings(&mut self) -> Option<Vec<String>> {
        let count = self.count()?;
        (0..count).map(|_| self.string()).collect()
    }
}
