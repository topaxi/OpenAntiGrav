//! How a source string becomes an opened title, supplied by the host.
//!
//! Turning `"data/images/foo.chd"` into "this is Wipeout HD, and these are its
//! archives" needs every title package and the directories a player keeps disc
//! images in, neither of which belongs in the sound crate. The host implements
//! [`Library`] and this crate asks it, as `oag_music` asks its caller to open
//! archives. The three functions below are all the music path does with an
//! opened source: read its soundtrack listing, decode one entry, decode the
//! front end's loop.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use oag_assets::Archives;
use oag_audio::Sound;
use oag_disc::Platform;
use oag_title::Title;

use crate::listings::Listings;

/// A source opened as a title this build knows.
#[derive(Debug)]
pub struct Opened {
    /// Which title the source is.
    pub title: &'static Title,
    /// Its archives, laid out as that title's platform ships them.
    pub archives: Archives,
}

/// What the sound crate needs of the host to find and open a title's music.
pub trait Library: std::fmt::Debug + Send + Sync {
    /// Opens `source` as whichever title it is, or [`None`] for a source that
    /// is not any title this build knows.
    fn open(&self, source: &str) -> Option<Opened>;

    /// Every disc image the host would search for a counterpart release, in
    /// search order (alphabetical within a directory, so two runs agree).
    fn containers(&self) -> Vec<PathBuf>;

    /// Every source the host can open as a title, one path each, in search order: the
    /// disc images [`Self::containers`] names and the extracted packages and directories
    /// that stand in for a disc on some titles. What the music pool lists.
    fn sources(&self) -> Vec<PathBuf> {
        self.containers()
    }

    /// Another title's source that holds the front-end track `name` for `title`, whose own
    /// has no such entry. Reads discs: called from the music's worker only.
    fn lender(&self, _title: &'static Title, _name: &str) -> Option<Opened> {
        None
    }
}

/// A [`Library`] that knows no source: a [`crate::MusicDiscs`] built without a
/// survey, which has no discs to open anyway.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NoLibrary;

impl Library for NoLibrary {
    fn open(&self, _source: &str) -> Option<Opened> {
        None
    }

    fn containers(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

fn open_archived(library: &dyn Library, source: &str) -> Option<(&'static Title, Archives)> {
    let opened = library.open(source)?;
    matches!(
        opened.archives.layout.platform,
        Platform::Psp | Platform::Ps3 | Platform::Vita | Platform::Ps4
    )
    .then_some((opened.title, opened.archives))
}

/// The soundtrack a source's archives list, or [`None`] for a source that is
/// not an archived title.
///
/// # Errors
///
/// An archive that opens and then will not parse.
pub fn listing(library: &dyn Library, source: &str) -> Result<Option<Vec<oag_music::Entry>>> {
    let Some((title, mut archives)) = open_archived(library, source) else {
        return Ok(None);
    };
    oag_music::listing(title, &mut archives).map(Some)
}

/// A soundtrack's entries and, parallel to them, what the disc calls each.
pub type NamedListing = (
    Vec<oag_music::Entry>,
    Vec<Option<oag_music::song_names::SongName>>,
);

/// The soundtrack a source lists with what the disc calls each entry, parallel to it.
///
/// # Errors
///
/// An archive that opens and then will not parse.
pub fn named_listing(library: &dyn Library, source: &str) -> Result<Option<NamedListing>> {
    let Some((title, mut archives)) = open_archived(library, source) else {
        return Ok(None);
    };
    let entries = oag_music::listing(title, &mut archives)?;
    let names = oag_music::song_names::names(title, &mut archives, &entries)?;
    Ok(Some((entries, names)))
}

/// Decodes one soundtrack entry of `source` to PCM.
///
/// # Errors
///
/// A source that is not a known archived title, or an entry that will not
/// decode.
pub fn load_entry(library: &dyn Library, source: &str, at: u32, cache_dir: &Path) -> Result<Sound> {
    load_entry_kept(library, source, at, cache_dir, &Listings::default())
}

/// [`load_entry`], taking a bank-driven title's playlist and bank from `kept`
/// (reading them there the first time) instead of reading them per track.
pub(crate) fn load_entry_kept(
    library: &dyn Library,
    source: &str,
    at: u32,
    cache_dir: &Path,
    kept: &Listings,
) -> Result<Sound> {
    let (title, mut archives) = open_archived(library, source)
        .with_context(|| format!("opening {source} as a known title"))?;
    let prepared = kept.prepared(source, || oag_music::prepare(title, &mut archives))?;
    oag_music::load_entry(title, &mut archives, at, cache_dir, prepared.as_deref())
}

/// Decodes the front end's music loop, named alongside the sound: `styled`, the track of the
/// style the menus are in, off this source or a lender's ([`Library::lender`]), else the
/// title's own loop.
///
/// # Errors
///
/// A loop that is authored and will not decode.
pub fn load_front_end(
    library: &dyn Library,
    source: &str,
    styled: Option<&str>,
    cache_dir: &Path,
) -> Result<Option<(String, Sound)>> {
    let Some((title, mut archives)) = open_archived(library, source) else {
        return Ok(None);
    };
    if let Some(name) = styled {
        let sound = if archives.locate(name).is_some() {
            Some(oag_music::load_named(&mut archives, name, cache_dir)?)
        } else {
            (library.lender(title, name))
                .map(|mut lent| oag_music::load_named(&mut lent.archives, name, cache_dir))
                .transpose()?
        };
        if let Some(sound) = sound {
            return Ok(Some((name.to_string(), sound)));
        }
    }
    oag_music::load_front_end(title, &mut archives, cache_dir)
}

/// The spectrum sidecar of the front end's music, for a title that ships one.
///
/// # Errors
///
/// A declared sidecar that is absent or will not parse.
pub fn load_front_end_spectrum(
    library: &dyn Library,
    source: &str,
) -> Result<Option<oag_music::spectrum::Spectrum>> {
    let Some((title, mut archives)) = open_archived(library, source) else {
        return Ok(None);
    };
    oag_music::load_front_end_spectrum(title, &mut archives)
}

/// Decodes the archive entry `name` of `source`, a clip outside the soundtrack.
///
/// # Errors
///
/// A source that is not a known archived title, or an entry that will not read or decode.
pub fn load_named(
    library: &dyn Library,
    source: &str,
    name: &str,
    cache_dir: &Path,
) -> Result<Sound> {
    let (_, mut archives) = open_archived(library, source)
        .with_context(|| format!("opening {source} as a known title"))?;
    oag_music::load_named(&mut archives, name, cache_dir)
}
