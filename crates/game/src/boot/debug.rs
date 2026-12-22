//! What a boot's parts print in a log or a failed test: names and counts, not the disc's bytes.

use super::{Boot, Media, Shell};

impl std::fmt::Debug for Boot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Boot")
            .field("movie", &self.movie)
            .finish_non_exhaustive()
    }
}

// Written out rather than derived, for the reason [`Boot`]'s is: the sprite
// sheet and the string table are megabytes between them, and a `{:?}` of this
// should say which source it came off rather than print the disc.
impl std::fmt::Debug for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shell")
            .field("movie_name", &self.movie_name)
            .field("leg", &self.leg)
            .finish_non_exhaustive()
    }
}

// Same reasoning as [`Shell`]'s and [`Boot`]'s: the movies carry megabytes of
// packets and decoded sound.
impl std::fmt::Debug for Media {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Media")
            .field("movie", &self.movie)
            .finish_non_exhaustive()
    }
}
