//! Which entries of a disc hold music, and how one of them is read.
//!
//! The half of `oag_sound` that has to know **which title booted**.
//! Everything else in that module is policy over a listing - what to play, when
//! to seek, which release to prefer - and none of it changes between three
//! Wipeout discs. Finding the listing does, so it lives here.
//!
//! # Two mechanisms, and the second one is not a fallback
//!
//! A title that declares its soundtrack ([`oag_title::DeclaredTracks`]) is read
//! from its own plugin definition: one `PI_Music` node per track, each naming
//! the directory the audio sits in. That is Wipeout Pure and Wipeout HD, whose
//! executables each spell out both halves of the path, and whose nineteen and
//! fifteen declarations all resolve.
//!
//! A title that does not is found by what its entries **are**: stereo ATRAC3+
//! at 44,100 Hz over [`MIN_SOUNDTRACK_BYTES`]. That is Wipeout Pulse today, and
//! it is a measurement rather than a guess - the disc also holds 32 *mono*
//! ATRAC3+ streams at the same bitrate and a dozen shorter stereo ones, so the
//! channel count is what carries it, the same population argument
//! `docs/formats/ps2-voice.md` makes for the pre-race clips. Pulse declares its
//! sixteen too; moving it over is a separate change, for the reason
//! [`oag_title::Music::tracks`] records.
//!
//! The declared route is the better one wherever it is available, because the
//! order it yields is the release's own rather than the archive directory's.
//!
//! # Three containers, told apart by content
//!
//! The PSP titles store music as RIFF-wrapped ATRAC3+, Wipeout HD stores it as
//! MP3, and 2048 stores it as RIFF-wrapped ATRAC9 - the Vita's own codec, and
//! otherwise the same wrapper shape as the PSP's. Nothing here branches on the
//! *title* to decide which: a blob is offered to [`crate::at9`], then
//! [`crate::at3`], then [`crate::mp3`], and whichever reads it is what it was.
//! That is the same rule `crate::at3`'s own header already states - the
//! content of the bytes decides, not a name or an archive - and it is what
//! keeps a title package to naming files rather than describing them. This
//! axis ([`load_entry`], the declared/sniffed soundtrack) and
//! [`load_front_end`] below both go through [`decode`], so 2048's music -
//! its front end and its eleven declared race tracks - reads the same way the
//! other three titles' does.

use std::path::Path;

pub mod aac;
pub mod at3;
pub mod at9;
pub mod file;
pub mod inprocess;
pub mod mp3;
pub mod omega;
pub mod playlist;
pub mod song_names;
pub mod spectrum;
pub mod wem;

use anyhow::{Context, Result, bail};
use oag_assets::Archives;
use oag_audio::Sound;
use oag_title::Title;

use crate::at3::Pcm;

/// The smallest a `Data.wad` entry can be and still hold a soundtrack track.
///
/// **Arithmetic, not a round number picked by eye.** The shortest of the
/// sixteen PS2 tracks is 177.2 seconds; at 44,100 Hz and ATRAC3+'s 560 bytes
/// per 2,048 samples that is `177.2 * 44100 / 2048 * 560` = 2,137,000 bytes of
/// stored stream, so nothing shorter than about 2 MiB can be one of them. It is
/// a prefilter and not the test - [`found`] still checks the codec, the channel
/// count and the rate - and it exists because applying those checks to all
/// 1,142 entries would mean 1,142 reads off a disc image where 61 will do.
const MIN_SOUNDTRACK_BYTES: u32 = 2_000_000;

/// Bytes of each candidate entry read to find its `fmt ` and `fact` chunks.
///
/// Both sit in front of `data` on every entry the disc carries, within the
/// first 100 bytes; a kibibyte is slack for an entry that orders its chunks
/// differently, and it is what stops this reading 2 MiB per candidate.
const RIFF_HEADER_PEEK: u64 = 1024;

/// One soundtrack entry: how to get back to it, and how long it is.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    /// **An opaque token this module issues and consumes.** It addresses the
    /// entry the way the route that found it addresses one: a `Data.wad` name
    /// hash on the [`found`] route, and an index into the declaration on the
    /// [`declared`] one.
    ///
    /// Opaque rather than a hash for every title because there is nothing one
    /// number could be for all three: a PSARC has no name hash at all. That
    /// makes this the *third* meaning the token already carries -
    /// `oag_sound::load_track` reads it as a `PS2MUSIC.WAD` directory index
    /// on the PS2 path - rather than a new kind of thing.
    ///
    /// `oag_sound` never interprets it. It comes back here through
    /// [`load_entry`].
    pub at: u32,
    /// How long it is, as the stream itself declares.
    pub seconds: f64,
}

/// The soundtrack `archives` carry, in the order `title` decides.
///
/// An empty list means this disc has no music this could find. Whether a
/// source is a disc of a title this knows at all is the caller's question: it
/// is the one that opens the source.
///
/// # Errors
///
/// An archive that opens and then will not read its own directory.
pub fn listing(title: &Title, archives: &mut Archives) -> Result<Vec<Entry>> {
    if let Some(state_tracks) = title.music.and_then(|music| music.state_tracks) {
        let plan = omega::plan(archives, &state_tracks, true)?;
        return Ok(plan
            .songs
            .iter()
            .map(|song| Entry {
                at: song.location,
                seconds: song.seconds,
            })
            .collect());
    }
    match title.music.and_then(|music| music.tracks) {
        Some(tracks) => Ok(self::declared(archives, tracks, seconds_of)),
        None => found(archives),
    }
}

/// [`listing`] for a player that decodes ATRAC3+ alone, which a console does: the same
/// entries for Pulse and Pure.
///
/// It names no other container's reader, so a program that calls this and not [`listing`]
/// links none of them: about 1 MB of a PSP's memory
/// (`docs/formats/psp-audio.md`, "Music on the PSP").
///
/// # Errors
///
/// As [`listing`].
pub fn riff_listing(title: &Title, archives: &mut Archives) -> Result<Vec<Entry>> {
    match title.music.and_then(|music| music.tracks) {
        Some(tracks) => Ok(self::declared(archives, tracks, riff_seconds)),
        None => found(archives),
    }
}

/// Where the track [`listing`] put at `at` lies in a raw disc image, for a player that
/// streams it: the byte offset and length. `None` where it has no such range
/// ([`Archives::stored_in_image`]).
pub fn stored_in_image(title: &Title, archives: &mut Archives, at: u32) -> Option<(u64, u64)> {
    match title.music.and_then(|music| music.tracks) {
        Some(tracks) => {
            let name = declared_names(archives, tracks)
                .into_iter()
                .nth(at as usize)?;
            archives.stored_in_image(&name)
        }
        None => archives.stored_in_image_hashed(at),
    }
}

/// The tracks a title's own plugin definition declares, in file order.
///
/// An entry that is declared and then absent is **skipped rather than
/// reported**: a `PI_Music` node is a declaration, and the same caveat
/// `oag_raceplay::catalogue::all_tracks` records for a partial pack set applies
/// here. The length always comes from the payload's own header, never from the
/// declaration, which carries none.
///
/// [`Entry::at`] is the index into *this* list rather than into the
/// declaration, so a declared-and-absent track does not leave a hole a later
/// [`load_entry`] would fall into.
fn declared(
    archives: &mut Archives,
    tracks: oag_title::DeclaredTracks,
    seconds_of: fn(&[u8]) -> Option<f64>,
) -> Vec<Entry> {
    let mut out = Vec::new();
    for name in declared_names(archives, tracks) {
        let Some(seconds) = measure(archives, &name, seconds_of) else {
            continue;
        };
        out.push(Entry {
            at: u32::try_from(out.len()).unwrap_or(u32::MAX),
            seconds,
        });
    }
    out
}

/// Every entry name the declaration resolves to, in file order.
///
/// Shared by [`declared`] and [`load_entry`] so that an index means the same
/// thing to both. Reading the definition twice is one small archive entry and
/// costs less than holding a parsed catalogue across the two calls, which are
/// minutes apart in a real session.
fn declared_names(archives: &mut Archives, tracks: oag_title::DeclaredTracks) -> Vec<String> {
    declared_nodes(archives, tracks)
        .iter()
        .map(|track| track.entry_name(tracks.file))
        .collect()
}

/// The `PI_Music` nodes whose audio resolves, in file order: [`declared_names`] with the
/// nodes kept, so a name and an index mean the same track to both.
pub(crate) fn declared_nodes(
    archives: &mut Archives,
    tracks: oag_title::DeclaredTracks,
) -> Vec<playlist::Music> {
    let Ok(definition) = archives.read_name(tracks.declared_in) else {
        return Vec::new();
    };
    // `text` expands the shortened dialect Pulse's definition is written in; a plain one
    // (Pure's, HD's) passes through.
    let Ok(definition) = oag_tables::fexml::text(&definition) else {
        return Vec::new();
    };
    playlist::music(&definition)
        .into_iter()
        .filter(|track| archives.locate(&track.entry_name(tracks.file)).is_some())
        .collect()
}

/// The tracks a title that declares none is found to carry, in `Data.wad`
/// order.
///
/// The population argument the module docs set out. The length comes from the
/// `fact` chunk, never from the stored size: ATRAC3+ pads its last block, so
/// block count times samples per block overstates a track by a few hundred
/// samples and the pairing tolerance would be spent on an avoidable error.
///
/// # Errors
///
/// An archive whose entry directory will not read.
fn found(archives: &mut Archives) -> Result<Vec<Entry>> {
    let data = archives.data.as_wad_mut("the entry directory")?; // WAD-shaped
    let candidates: Vec<(usize, u32)> = data
        .directory()
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.size >= MIN_SOUNDTRACK_BYTES)
        .map(|(index, entry)| (index, entry.name_hash))
        .collect();

    let mut out = Vec::new();
    for (index, name_hash) in candidates {
        let Ok(header) = data.peek(index, RIFF_HEADER_PEEK) else {
            continue;
        };
        let Some(seconds) = riff_seconds(&header) else {
            continue;
        };
        out.push(Entry {
            at: name_hash,
            seconds,
        });
    }
    Ok(out)
}

/// How long the entry called `name` is, or `None` when it is not a stream this
/// can measure.
///
/// **Read from the entry's head, not the entry.** A RIFF header (ATRAC3+,
/// ATRAC9) sits in its first hundred bytes and an MP3's `Info` frame, which
/// states the frame count, in its first frame. So this reads
/// [`MEDIA_HEADER_PEEK`] bytes, which on a PSARC is its first block, where it
/// used to inflate every track whole: about 75 MiB for HD's fifteen, 305 ms
/// on the Steam Deck. A head that does not say (an MP3 behind a long ID3 tag)
/// falls back to the whole entry, so the answer is the one a whole read gives.
fn measure(
    archives: &mut Archives,
    name: &str,
    seconds_of: fn(&[u8]) -> Option<f64>,
) -> Option<f64> {
    if let Ok(head) = archives.peek_name(name, MEDIA_HEADER_PEEK)
        && let Some(seconds) = seconds_of(&head)
    {
        return Some(seconds);
    }
    seconds_of(&archives.read_name(name).ok()?)
}

/// How much of a music entry [`measure`] reads to find its length: one PSARC
/// block (64 KiB on every archive these titles ship), far past any RIFF
/// header and an MP3's first frame.
pub const MEDIA_HEADER_PEEK: u64 = 64 * 1024;

/// How long a stream is, whichever of the two containers it is in.
///
/// The dispatch the module header describes: RIFF first because that is what a
/// peeked header is, MPEG second. Public so a test can hold a listing's
/// head-read length against the whole entry's.
#[must_use]
pub fn seconds_of(blob: &[u8]) -> Option<f64> {
    riff_seconds(blob).or_else(|| crate::mp3::describe(blob)?.seconds)
}

/// A RIFF header's declared length, for a stereo ATRAC3+ stream at 44,100 Hz
/// and nothing else.
///
/// The channel count and the rate are checked on **both** routes, not just the
/// population one: a declared entry that turned out to be mono would be a
/// finding rather than something to play at the wrong speed. MPEG carries no
/// such rule, because there the declaration is the whole population - there is
/// nothing to sort a track out from.
///
/// **ATRAC9 is stereo and 48,000 Hz** (2048's tracks), so it is told apart by
/// its subformat GUID rather than by widening the PSP rate test, which would
/// let a 48 kHz stream into the population search over `Data.wad`.
fn riff_seconds(header: &[u8]) -> Option<f64> {
    let stream = crate::at3::describe(header).ok()?;
    let rate_ok = stream.format.sample_rate == 44_100
        || (stream.format.sample_rate == 48_000 && crate::at9::describe(header).is_ok());
    if stream.format.channels != 2 || !rate_ok {
        return None;
    }
    stream.seconds()
}

/// Decodes a music blob, whichever of the three containers it is in.
///
/// ATRAC9 ([`crate::at9`]) and MP3 ([`crate::mp3`]) decode in process and are
/// cached nowhere; ATRAC3+ goes through the cache in [`crate::at3`].
///
/// **ATRAC9 is checked first.** [`crate::at9::describe`] verifies the real
/// `WAVE_FORMAT_EXTENSIBLE` subformat GUID, where [`crate::at3::describe`]
/// accepts any RIFF/WAVE with a readable `fmt ` chunk at all - deliberately
/// loosely, since nothing reached this function with a non-ATRAC3+ RIFF
/// stream before 2048's `frontend_stereo.at9` did. Checking the stricter one
/// first is what stops the looser one from claiming it by accident.
///
/// # Errors
///
/// A blob that is none of the three, or a decode that failed.
fn decode(blob: &[u8], cache_dir: &Path) -> Result<Pcm> {
    if crate::at9::describe(blob).is_ok() {
        return crate::at9::decode(blob);
    }
    if crate::at3::describe(blob).is_ok() {
        return crate::at3::decode(blob, cache_dir);
    }
    if crate::mp3::describe(blob).is_some() {
        return crate::mp3::decode(blob);
    }
    bail!(
        "this is neither a RIFF-wrapped ATRAC9 stream, a RIFF-wrapped ATRAC3+ \
         stream, nor an MPEG one"
    )
}

/// Reads one soundtrack entry and decodes it.
///
/// `at` is an [`Entry::at`] this module issued, and is interpreted the way the
/// route that issued it does - which is why the same `title` that listed it
/// must be passed back.
///
/// # Errors
///
/// An entry that will not read, and a decode that failed.
///
/// `prepared` is a title's [`omega::Prepared`] a caller kept from an earlier
/// entry ([`prepare`]); `None` builds one for this entry alone.
pub fn load_entry(
    title: &Title,
    archives: &mut Archives,
    at: u32,
    cache_dir: &Path,
    prepared: Option<&omega::Prepared>,
) -> Result<Sound> {
    if let Some(state_tracks) = title.music.and_then(|music| music.state_tracks) {
        let fresh;
        let prepared = match prepared {
            Some(kept) => kept,
            None => {
                fresh = omega::prepare(archives, &state_tracks)?;
                &fresh
            }
        };
        let song = prepared
            .plan
            .songs
            .iter()
            .find(|song| song.location == at)
            .with_context(|| format!("no playable song at location {at}"))?;
        let pcm = omega::mix_with(archives, &state_tracks, song, Some(&prepared.bank))
            .with_context(|| format!("mixing {}", song.title))?;
        return Sound::new(pcm.samples, pcm.channels, pcm.sample_rate)
            .with_context(|| format!("location {at}"));
    }

    let blob = match title.music.and_then(|music| music.tracks) {
        Some(tracks) => {
            let names = declared_names(archives, tracks);
            let name = names
                .get(at as usize)
                .with_context(|| format!("track {at} is past the {} declared", names.len()))?
                .clone();
            archives
                .read_name(&name)
                .with_context(|| format!("reading {name}"))?
        }
        None => {
            let data = archives.data.as_wad_mut("a name hash")?;
            data.read_hash(at)
                .with_context(|| format!("reading Data.wad entry {at:08x}"))?
        }
    };

    let pcm = decode(&blob, cache_dir).with_context(|| format!("decoding track {at}"))?;
    Sound::new(pcm.samples, pcm.channels, pcm.sample_rate).with_context(|| format!("track {at}"))
}

/// The front end's own music, decoded, and the name it came off.
///
/// **Not one of the soundtrack tracks, and that is the point.** It is short, it
/// loops, and no PS2 entry has ever been matched to one - which is why
/// `oag_sound::MusicSource` cannot reach it. Each title names its own; see
/// [`oag_title::Music::front_end`].
///
/// `Ok(None)` when the title names no such entry, or the archives hold none -
/// an ordinary outcome, not an error.
///
/// # Errors
///
/// An entry that is not a readable stream, or a decode that failed, which the
/// caller reports rather than treating as fatal.
pub fn load_front_end(
    title: &Title,
    archives: &mut Archives,
    cache_dir: &Path,
) -> Result<Option<(String, Sound)>> {
    if let Some(state_tracks) = title.music.and_then(|music| music.state_tracks)
        && title.music.is_some_and(|music| music.front_end.is_none())
    {
        let Some(song) = omega::front_end(archives, &state_tracks)? else {
            return Ok(None);
        };
        let name = song.title.clone();
        let pcm = omega::mix(archives, &state_tracks, &song)
            .with_context(|| format!("mixing the front end's {name}"))?;
        let sound = Sound::new(pcm.samples, pcm.channels, pcm.sample_rate).context(name.clone())?;
        return Ok(Some((name, sound)));
    }
    let Some(name) = title.music.and_then(|music| music.front_end) else {
        return Ok(None);
    };
    if archives.locate(name).is_none() {
        return Ok(None);
    }

    let blob = archives
        .read_name(name)
        .with_context(|| format!("reading {name}"))?;
    let pcm = decode(&blob, cache_dir).with_context(|| format!("decoding {name}"))?;
    let sound = Sound::new(pcm.samples, pcm.channels, pcm.sample_rate).context(name)?;
    Ok(Some((name.to_string(), sound)))
}

/// The spectrum sidecar of the front end's music, for a title that ships one
/// ([`oag_title::Music::spectrum_extension`]): the front-end entry name with its
/// extension replaced.
///
/// `Ok(None)` for a title that declares none. A title that declares one and has
/// no such entry is `Err`, so the caller can say so.
///
/// # Errors
///
/// A declared sidecar that is absent, will not read, or will not parse.
pub fn load_front_end_spectrum(
    title: &Title,
    archives: &mut Archives,
) -> Result<Option<spectrum::Spectrum>> {
    let Some(music) = title.music else {
        return Ok(None);
    };
    let (Some(front_end), Some(extension)) = (music.front_end, music.spectrum_extension) else {
        return Ok(None);
    };
    let stem = front_end
        .rsplit_once('.')
        .map_or(front_end, |(stem, _)| stem);
    let name = format!("{stem}.{extension}");
    if archives.locate(&name).is_none() {
        bail!("{name} is not in the archives");
    }
    let blob = archives
        .read_name(&name)
        .with_context(|| format!("reading {name}"))?;
    spectrum::Spectrum::parse(&blob)
        .map(Some)
        .with_context(|| format!("parsing {name}"))
}

/// Decodes the ATRAC3+ archive entry `name` to PCM: a clip the game plays through its music
/// player that is not part of the soundtrack (Pulse's pre-race voice-over).
///
/// # Errors
///
/// An entry that is not in the archives, will not read, or will not decode.
pub fn load_named(archives: &mut Archives, name: &str, cache_dir: &Path) -> Result<Sound> {
    let blob = archives
        .read_name(name)
        .with_context(|| format!("reading {name}"))?;
    let pcm = decode(&blob, cache_dir).with_context(|| format!("decoding {name}"))?;
    Sound::new(pcm.samples, pcm.channels, pcm.sample_rate).context(name.to_string())
}

#[cfg(test)]
mod tests;

/// The bank-driven title's playlist and bank, read once for a caller to keep
/// across [`load_entry`] calls; `Ok(None)` for a title that has no bank.
///
/// # Errors
///
/// A definition or bank that will not read or parse.
pub fn prepare(title: &Title, archives: &mut Archives) -> Result<Option<omega::Prepared>> {
    title
        .music
        .and_then(|music| music.state_tracks)
        .map(|state_tracks| omega::prepare(archives, &state_tracks))
        .transpose()
}
