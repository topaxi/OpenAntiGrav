//! The test words of both console ports: what `quick.txt` beside the PSP's program, or a file in
//! the 3DS's RomFS, asks a test run to do. Taken only with the `test-words` feature. Without it
//! every question here answers no at compile time, so a player's build neither reads the files
//! nor keeps the code behind them (`ports/psp/README.md`, "Test words").

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

/// Whether this program takes test words at all.
pub const ON: bool = cfg!(feature = "test-words");

/// What a test build says in its result file. `ports/psp/usb.py` looks for it in the program.
pub const MARK: &str = "test words: taken";

/// The PSP's file of words, in the program's own folder.
pub const QUICK: &str = "quick.txt";

/// The 3DS's files of words.
pub const ROMFS: Marks<'static> = Marks::at("romfs:/");

/// The words of one `quick.txt`.
#[derive(Debug, Default)]
pub struct Words(String);

impl Words {
    #[must_use]
    pub fn of(path: &str) -> Self {
        Self(if ON {
            std::fs::read_to_string(path).unwrap_or_default()
        } else {
            String::new()
        })
    }

    /// None at all without the feature, said so that whatever reads the words of this falls
    /// out of the program.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0
            .split_whitespace()
            .take(if ON { usize::MAX } else { 0 })
    }

    #[must_use]
    #[inline]
    pub fn has(&self, word: &str) -> bool {
        self.iter().any(|w| w == word)
    }

    /// What follows `prefix` in the first word that starts with it.
    #[must_use]
    #[inline]
    pub fn value(&self, prefix: &str) -> Option<&str> {
        self.iter().find_map(|w| w.strip_prefix(prefix))
    }
}

static NONE: Words = Words(String::new());
/// What [`quick`] read, until [`forget`].
static READ: Mutex<Option<&'static Words>> = Mutex::new(None);

/// The words of the PSP's [`QUICK`], read once: a word asked for on every picture may not cost it
/// a read from the memory stick.
#[must_use]
pub fn quick() -> &'static Words {
    if !ON {
        return &NONE;
    }
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    read.get_or_insert_with(|| Box::leak(Box::new(Words::of(QUICK))))
}

/// The file was put aside: from here on [`quick`] has no words.
pub fn forget() {
    if ON {
        *READ.lock().unwrap_or_else(PoisonError::into_inner) = Some(&NONE);
    }
}

/// Whether the file at `path` is there to be taken as a word.
#[must_use]
pub fn there(path: &str) -> bool {
    ON && std::fs::metadata(path).is_ok()
}

/// A folder where a file's name is a word and its text the word's value.
#[derive(Clone, Copy, Debug)]
pub struct Marks<'a> {
    /// With its slash.
    root: &'a str,
}

impl<'a> Marks<'a> {
    #[must_use]
    pub const fn at(root: &'a str) -> Self {
        Self { root }
    }

    fn path(self, name: &str) -> PathBuf {
        PathBuf::from(format!("{}{name}", self.root))
    }

    #[must_use]
    pub fn given(self, name: &str) -> bool {
        ON && std::fs::metadata(self.path(name)).is_ok()
    }

    #[must_use]
    pub fn read(self, name: &str) -> Option<String> {
        if ON {
            std::fs::read_to_string(self.path(name)).ok()
        } else {
            None
        }
    }

    /// Whether a race played from `played`, a folder of data, is a test build's: one that
    /// carries its data under this root, unless a `play` word says it is for playing.
    #[must_use]
    pub fn testing(self, played: &str) -> bool {
        ON && played.starts_with(self.root) && !self.given("play")
    }
}
