//! The soundtrack a console converts from the disc and streams off its card: which file plays,
//! where it stands, and the blocks handed to the mixer's stream. It runs on a thread of the
//! port's own, so that a slow card stalls neither the race nor the mix.
//!
//! The converted folder holds [`MENU`] and [`track`]'s files: PS-ADPCM, stereo at the mixer's
//! rate (`oag_audio::MusicStream`).

use oag_audio::MusicStream;
use oag_formats::psadpcm::{BLOCK_LEN, ENTRY_BLOCKS};
use oag_sound::playlist::Playlist;
use oag_sound::{MusicOrder, SongName};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

/// The front end's song, under the converted folder.
pub const MENU: &str = "music/menu.adp";

/// The soundtrack's song `index`, under the converted folder.
#[must_use]
pub fn track(index: usize) -> String {
    format!("music/{:02}.adp", index + 1)
}

/// The voice-over of the flight over the grid whose disc entry is `entry`, under the
/// converted folder.
#[must_use]
pub fn voice(entry: &str) -> String {
    let name = entry.rsplit(['\\', '/']).next().unwrap_or(entry);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    format!("voice/{stem}.adp")
}

/// The soundtrack's song names, under the converted folder, a line a song in [`track`]'s
/// order: the artist, a tab, the title; an empty line where the disc names none.
pub const NAMES: &str = "music/names.txt";

/// [`NAMES`]'s text.
#[must_use]
pub fn names_text(names: &[Option<SongName>]) -> String {
    names
        .iter()
        .map(|name| match name {
            Some(name) => format!(
                "{}\t{}\n",
                name.artist.as_deref().unwrap_or_default(),
                name.title
            ),
            None => "\n".to_owned(),
        })
        .collect()
}

/// The names [`names_text`] wrote.
#[must_use]
pub fn parse_names(text: &str) -> Vec<Option<SongName>> {
    text.lines()
        .map(|line| {
            let (artist, title) = line.split_once('\t')?;
            Some(SongName {
                artist: (!artist.is_empty()).then(|| artist.to_owned()),
                title: title.to_owned(),
            })
        })
        .collect()
}

/// The names of the converted folder `folder`, or why there are none.
///
/// # Errors
///
/// The folder holds no [`NAMES`]: converted before the song line was.
pub fn read_names(folder: &std::path::Path) -> Result<Vec<Option<SongName>>, String> {
    std::fs::read_to_string(folder.join(NAMES))
        .map(|text| parse_names(&text))
        .map_err(|why| format!("song line: no {NAMES} ({why}); convert the disc again for it"))
}

/// Bytes of a place a file may be entered at.
const ENTRY: u64 = (ENTRY_BLOCKS * BLOCK_LEN * 2) as u64;
/// Bytes of one read.
const CHUNK: usize = 16 * 1024;
/// Bytes kept waiting in the mixer's stream: about 1.7 s.
const AHEAD: usize = 4 * CHUNK;
/// Failed tries before a song is given up until another is wanted: five seconds of pumps.
pub const TRIES: u32 = 250;

/// What should be sounding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Off,
    /// The front end's song, looping.
    Menu,
    /// The soundtrack, from where a race last left it.
    Race,
}

/// Whether a race's stream is held. The voice-over is held by a pause alone, and only once it
/// is to be heard (`heard`: asked for and in the stream). Everything else of a race's waits
/// for a pause to end, for GO where the title's original does (`early`), and for the flight's
/// voice-over to be over (`flying`).
#[must_use]
pub fn held(paused: bool, early: bool, flying: bool, heard: bool) -> bool {
    paused || (!heard && (early || flying))
}

/// The songs of one converted folder, one at a time, into a [`MusicStream`].
#[derive(Debug)]
pub struct Jukebox {
    folder: PathBuf,
    stream: MusicStream,
    tracks: usize,
    want: Want,
    /// The flight's voice-over, ahead of a race's song: its file, read once and never the
    /// soundtrack's place.
    voice: Option<String>,
    /// The soundtrack's song a race is on.
    track: usize,
    playlist: Playlist,
    /// Whether a race has chosen its first song.
    started: bool,
    /// Where the next read starts, of the song or of the voice-over.
    at: u64,
    /// Where the race's song stood when the front end took over.
    place: u64,
    file: Option<File>,
    failed: u32,
    /// Reads that failed, for the log.
    pub errors: u64,
}

impl Jukebox {
    #[must_use]
    pub fn new(folder: PathBuf, stream: MusicStream) -> Self {
        let tracks = (0..)
            .take_while(|&index| folder.join(track(index)).is_file())
            .count();
        Self {
            folder,
            stream,
            tracks,
            want: Want::Off,
            voice: None,
            track: 0,
            playlist: Playlist::new(MusicOrder::default(), 0),
            started: false,
            at: 0,
            place: 0,
            file: None,
            failed: 0,
            errors: 0,
        }
    }

    /// Soundtrack songs the folder holds.
    #[must_use]
    pub fn tracks(&self) -> usize {
        self.tracks
    }

    /// Whether the folder has a front end song.
    #[must_use]
    pub fn has_menu(&self) -> bool {
        self.folder.join(MENU).is_file()
    }

    /// The MUSIC ORDER row, heard from the next song on.
    pub fn set_order(&mut self, order: MusicOrder) {
        self.playlist.set_order(order);
    }

    /// Seeds the shuffle from the console's clock.
    pub fn reseed(&mut self, seed: u64) {
        self.playlist.reseed(seed);
    }

    /// The soundtrack's song a race is on.
    #[must_use]
    pub fn track(&self) -> usize {
        self.track
    }

    /// The soundtrack's song in the stream: a race's, with no voice-over ahead of it.
    #[must_use]
    pub fn race_song(&self) -> Option<usize> {
        (self.want == Want::Race && self.voice.is_none() && self.tracks > 0).then_some(self.track)
    }

    /// Has the voice-over `name` (see [`voice`]) come ahead of a race's song, from its
    /// beginning, or none. The stream then holds the voice until it ends and nothing after
    /// it. A clip the folder lacks is no voice.
    pub fn speak(&mut self, name: Option<&str>) {
        let name = name.filter(|name| self.folder.join(name).is_file());
        if self.voice.as_deref() == name {
            return;
        }
        // Behind a menu nothing of the stream is the race's: the name alone is kept.
        if self.want != Want::Race {
            self.voice = name.map(str::to_owned);
            return;
        }
        self.keep_place();
        self.voice = name.map(str::to_owned);
        self.at = if self.voice.is_some() { 0 } else { self.place };
        self.file = None;
        self.failed = 0;
        self.stream.clear();
    }

    /// Whether the stream is the voice-over's.
    #[must_use]
    pub fn speaking(&self) -> bool {
        self.want == Want::Race && self.voice.is_some()
    }

    /// Keeps the race song's place, where the stream is its.
    fn keep_place(&mut self) {
        if self.want == Want::Race && self.voice.is_none() {
            // What waits was read and not heard.
            let heard = self.at.saturating_sub(self.stream.queued() as u64);
            self.place = heard - heard % ENTRY;
        }
    }

    /// Turns to what `want` says, dropping what was waiting. A race's song keeps its place.
    pub fn want(&mut self, want: Want) {
        if want == self.want {
            return;
        }
        self.keep_place();
        self.want = want;
        if want == Want::Race && !self.started && self.tracks > 0 {
            self.started = true;
            self.track = self.playlist.first().resolve(self.tracks, false);
            self.playlist.landed(self.track);
        }
        let song = want == Want::Race && self.voice.is_none();
        self.at = if song { self.place } else { 0 };
        self.file = None;
        self.failed = 0;
        self.stream.clear();
    }

    /// Reads one chunk ahead, where there is room for it.
    pub fn pump(&mut self) {
        let voice = self.voice.clone().filter(|_| self.want == Want::Race);
        let speaking = voice.is_some();
        let name = match voice {
            Some(name) => name,
            None => match self.want {
                Want::Menu if self.has_menu() => MENU.to_string(),
                Want::Race if self.tracks > 0 => track(self.track),
                _ => return,
            },
        };
        if self.failed >= TRIES || self.stream.queued() >= AHEAD {
            return;
        }
        let mut chunk = [0; CHUNK];
        match self.read(&name, &mut chunk) {
            // A voice-over that has ended says nothing until the flight drops it.
            Ok(0) if speaking => {}
            Ok(0) => self.end(),
            Ok(read) => {
                self.failed = 0;
                self.at += read as u64;
                self.stream.push(&chunk[..read]);
            }
            Err(_) => {
                // A card that slept fails its old handle for good: open the file afresh.
                self.file = None;
                self.failed += 1;
                self.errors += 1;
            }
        }
    }

    /// The menu's song starts over; the soundtrack goes to its next.
    fn end(&mut self) {
        self.at = 0;
        self.file = None;
        if self.want == Want::Race {
            self.track = self
                .playlist
                .take_next(self.track, self.tracks)
                .resolve(self.tracks, false);
            self.playlist.landed(self.track);
            self.place = 0;
        }
    }

    fn read(&mut self, name: &str, into: &mut [u8]) -> std::io::Result<usize> {
        if self.file.is_none() {
            let mut file = File::open(self.folder.join(name))?;
            file.seek(SeekFrom::Start(self.at))?;
            self.file = Some(file);
        }
        let Some(file) = self.file.as_mut() else {
            return Ok(0);
        };
        let mut read = 0;
        while read < into.len() {
            match file.read(&mut into[read..])? {
                0 => break,
                more => read += more,
            }
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder whose menu song and two soundtrack songs are `menu`, `one` and `two` entry
    /// places long.
    fn folder(dir: &std::path::Path, menu: u64, one: u64, two: u64) {
        std::fs::create_dir_all(dir.join("music")).unwrap();
        for (name, places) in [(MENU.to_string(), menu), (track(0), one), (track(1), two)] {
            std::fs::write(dir.join(name), vec![0; (places * ENTRY) as usize]).unwrap();
        }
    }

    /// Pumps once and takes what arrived, as a mixer would.
    fn taken(jukebox: &mut Jukebox) -> usize {
        jukebox.pump();
        let queued = jukebox.stream.queued();
        jukebox.stream.clear();
        queued
    }

    #[test]
    fn the_names_file_reads_back_what_it_was_written_from() {
        let names = vec![
            Some(SongName {
                artist: Some("Aphex Twin".to_owned()),
                title: "Track".to_owned(),
            }),
            None,
            Some(SongName {
                artist: None,
                title: "Alone".to_owned(),
            }),
        ];
        assert_eq!(parse_names(&names_text(&names)), names);
    }

    #[test]
    fn the_menu_song_loops_and_a_race_goes_on_to_the_next_song() {
        let scratch = oag_testdata::scratch::dir("jukebox-loop");
        folder(scratch.path(), 1, 1, 1);
        let mut jukebox = Jukebox::new(scratch.path().to_path_buf(), MusicStream::default());
        assert_eq!((jukebox.tracks(), jukebox.has_menu()), (2, true));
        jukebox.want(Want::Menu);
        for _ in 0..3 {
            assert_eq!(taken(&mut jukebox), ENTRY as usize);
            assert_eq!(taken(&mut jukebox), 0, "the end of the file");
        }
        jukebox.want(Want::Race);
        for song in [0, 1, 0] {
            assert_eq!(jukebox.track, song);
            assert_eq!(taken(&mut jukebox), ENTRY as usize);
            assert_eq!(taken(&mut jukebox), 0);
        }
    }

    #[test]
    fn a_shuffle_plays_every_song_before_any_twice() {
        let scratch = oag_testdata::scratch::dir("jukebox-shuffle");
        folder(scratch.path(), 1, 1, 1);
        for song in 2..5 {
            std::fs::write(scratch.path().join(track(song)), vec![0; ENTRY as usize]).unwrap();
        }
        let mut jukebox = Jukebox::new(scratch.path().to_path_buf(), MusicStream::default());
        jukebox.set_order(MusicOrder::Random);
        jukebox.reseed(7);
        jukebox.want(Want::Race);
        let mut heard = vec![jukebox.track()];
        while heard.len() < 3 * jukebox.tracks() {
            jukebox.end();
            heard.push(jukebox.track());
        }
        for round in heard.chunks(jukebox.tracks()) {
            let mut round = round.to_vec();
            round.sort_unstable();
            assert_eq!(
                round,
                (0..jukebox.tracks()).collect::<Vec<_>>(),
                "{heard:?}"
            );
        }
        let in_order: Vec<usize> = (0..heard.len()).map(|n| n % jukebox.tracks()).collect();
        assert_ne!(heard, in_order);
    }

    #[test]
    fn a_race_song_is_taken_up_where_it_was_heard_to() {
        let scratch = oag_testdata::scratch::dir("jukebox-place");
        folder(scratch.path(), 1, 100, 100);
        let mut jukebox = Jukebox::new(scratch.path().to_path_buf(), MusicStream::default());
        jukebox.want(Want::Race);
        for _ in 0..3 {
            jukebox.pump();
        }
        // Three chunks read, half a chunk of them still waiting.
        let waiting = jukebox.stream.queued() - CHUNK / 2;
        jukebox.stream.clear();
        jukebox.stream.push(&vec![0; CHUNK / 2]);
        assert_eq!(waiting, 2 * CHUNK + CHUNK / 2);
        jukebox.want(Want::Menu);
        jukebox.want(Want::Race);
        let heard = (3 * CHUNK - CHUNK / 2) as u64;
        assert_eq!(jukebox.at, heard - heard % ENTRY);
    }

    #[test]
    fn a_voice_over_is_read_once_and_leaves_the_song_where_it_was() {
        let scratch = oag_testdata::scratch::dir("jukebox-voice");
        folder(scratch.path(), 1, 100, 100);
        std::fs::create_dir_all(scratch.path().join("voice")).unwrap();
        let clip = voice(r"Data\Sound\PreRaceDialogue\16_Track.at3");
        assert_eq!(clip, "voice/16_Track.adp");
        std::fs::write(scratch.path().join(&clip), vec![0; ENTRY as usize]).unwrap();
        let mut jukebox = Jukebox::new(scratch.path().to_path_buf(), MusicStream::default());
        jukebox.want(Want::Race);
        for _ in 0..3 {
            jukebox.pump();
        }
        jukebox.stream.clear();
        jukebox.stream.push(&vec![0; CHUNK]);
        jukebox.speak(Some(&clip));
        assert!(jukebox.speaking());
        assert_eq!(jukebox.stream.queued(), 0, "the song read ahead is dropped");
        assert_eq!(taken(&mut jukebox), ENTRY as usize);
        for _ in 0..3 {
            assert_eq!(taken(&mut jukebox), 0, "the voice is over");
        }
        assert_eq!(jukebox.track(), 0, "no next song");
        jukebox.speak(None);
        assert!(!jukebox.speaking());
        let heard = (3 * CHUNK - CHUNK) as u64;
        assert_eq!(jukebox.at, heard - heard % ENTRY);
        jukebox.speak(Some("voice/1_Track.adp"));
        assert!(!jukebox.speaking(), "the folder lacks it");
    }

    #[test]
    fn a_song_that_will_not_be_read_is_given_up() {
        let scratch = oag_testdata::scratch::dir("jukebox-bad");
        folder(scratch.path(), 1, 1, 1);
        let mut jukebox = Jukebox::new(scratch.path().to_path_buf(), MusicStream::default());
        jukebox.want(Want::Race);
        std::fs::remove_file(scratch.path().join(track(0))).unwrap();
        for _ in 0..TRIES + 10 {
            jukebox.pump();
        }
        assert_eq!(jukebox.errors, u64::from(TRIES));
    }
}
