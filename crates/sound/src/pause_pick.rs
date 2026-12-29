//! The race playlist as a list to pick from, for a pause screen's music list, and the pick it
//! hands back when the race resumes (`docs/ghidra/functions/psp-pulse-usa/music-list.md`).
//!
//! Reads only what is already listed: the frame thread never reads a listing here.

use crate::*;

/// The race playlist's song titles in playlist order, and the one playing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RacePlaylist {
    /// One title per song, in the order [`Audio::pick_race_song`] counts them.
    pub titles: Vec<String>,
    /// The index of the song the race was playing.
    pub playing: usize,
}

impl Audio {
    /// The playlist the race music plays from, worded with each song's title alone (no artist),
    /// in the order [`Self::pick_race_song`] counts them. `None` with no race song.
    #[must_use]
    pub fn race_playlist(&self, discs: &MusicDiscs) -> Option<RacePlaylist> {
        let (songs, playing) = self.race_songs(discs)?;
        let titles = songs.into_iter().map(|song| song.name.title).collect();
        Some(RacePlaylist { titles, playing })
    }

    /// The song the race playlist stands on, artist and all, whether or not it is sounding: a
    /// parked race's music is stopped, and a pause page still names it.
    #[must_use]
    pub fn listed_race_song(&self, discs: &MusicDiscs) -> Option<crate::NowPlaying> {
        let (mut songs, playing) = self.race_songs(discs)?;
        let song = songs.swap_remove(playing);
        Some(crate::NowPlaying {
            serial: 0,
            started: 0,
            name: Some(song.name),
            author: song.author,
            track: song.track,
        })
    }

    /// Every song of the race playlist as its source names it, and the one it stands on.
    fn race_songs(&self, discs: &MusicDiscs) -> Option<(Vec<song::Song>, usize)> {
        let playing = self.race_index?;
        let mut songs = Vec::new();
        if discs.pool.booted_enabled()
            && let Some((source, platform)) = discs.pick(MusicSource::Auto)
            && let Some(listing) = discs.listings.known(source, platform)
        {
            let author = discs.pool.booted_title();
            let counterpart = discs.counterpart(platform);
            for position in 0..listing.tracks.len() {
                let song = song::name_song(
                    &discs.listings,
                    source,
                    platform,
                    position,
                    author,
                    counterpart,
                );
                songs.push(song.unwrap_or_else(|| unnamed(format!("Track {}", position + 1))));
            }
        }
        for extra in discs.pool.extras() {
            songs.push(match extra {
                pool::Extra::Disc {
                    source,
                    platform,
                    position,
                    title,
                    ..
                } => song::name_song(
                    &discs.listings,
                    &source,
                    platform,
                    position,
                    Some(title),
                    None,
                )
                .unwrap_or_else(|| unnamed(format!("Track {}", position + 1))),
                pool::Extra::File(path) => unnamed(
                    path.file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or_default()
                        .to_string(),
                ),
            });
        }
        (playing < songs.len()).then_some((songs, playing))
    }

    /// Moves a parked race's playlist to the song a skip would take: the next one, or under
    /// Random the one the shuffle draws. It starts when the race music starts again.
    /// Returns whether the playlist moved.
    pub fn skip_parked_race_song(&mut self, discs: &MusicDiscs) -> bool {
        let Some(list) = self.race_playlist(discs) else {
            return false;
        };
        let len = list.titles.len();
        if len < 2 {
            return false;
        }
        let next = match self.race_order.take_next(list.playing, len) {
            crate::playlist::Pick::Exact(index) => index,
            _ => (list.playing + 1) % len,
        };
        self.pick_race_song(next)
    }

    /// Moves the race playlist to song `index`, to start from its beginning when the race music
    /// starts again ([`Self::start_race_music`]), as a new song for the now-playing display.
    /// Picking the song that was playing changes nothing, so it resumes where it was. Returns
    /// whether the playlist moved.
    pub fn pick_race_song(&mut self, index: usize) -> bool {
        if self.race_index == Some(index) {
            return false;
        }
        self.set_race_index(index);
        self.race_position = 0.0;
        // Fetched for the song that was playing or the one after it: landing, either would
        // move the playlist off the pick.
        self.race_prefetch = None;
        self.race_job = None;
        true
    }
}

/// A song nothing names but by `title`.
fn unnamed(title: String) -> song::Song {
    song::Song {
        name: oag_music::song_names::SongName {
            artist: None,
            title,
        },
        author: None,
        track: None,
    }
}

#[cfg(test)]
mod tests;
