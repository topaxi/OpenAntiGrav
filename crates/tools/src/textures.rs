//! The pictures of a disc with the line a texture file writes for each, and the check of a mod's
//! lines against them (ADR-0135, `docs/tools/mods.md`, "A texture file").
//!
//! Everything goes through the game's own opening of the source and its own name matching, so a
//! line listed here is one the matcher takes.

mod check;
mod models;
mod page;
mod wad;

pub use check::{Finding, check};
pub use page::write_page;

use anyhow::{Context, Result};
use oag_assets::{Archives, Container, Platform};
use oag_texture::replacer::named::{Picture, Source, stem};

/// Where in the page a picture is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    /// A 3D model draws it.
    Model,
    /// A skin file's paint.
    Skin,
    /// A font's letters.
    Font,
    /// Menu, HUD and everything else.
    Other,
}

/// What a decoder asks the packs for when it draws a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The disc path, when the disc or a model gives one.
    pub path: Option<String>,
    /// The entry's hash, when there is no path.
    pub hash: Option<u32>,
    /// The model that draws it.
    pub model: Option<String>,
    /// The block of a skin file, 1 to 4.
    pub block: Option<u8>,
}

impl Asked {
    /// The question as the matcher takes it.
    #[must_use]
    pub fn picture(&self) -> Picture<'_> {
        let source = match (&self.path, self.hash) {
            (Some(path), _) => Source::Path(path),
            (None, Some(hash)) => Source::Entry(hash),
            (None, None) => Source::Unnamed,
        };
        Picture {
            source,
            model: self.model.as_deref(),
            block: self.block,
        }
    }
}

/// One picture of a disc.
#[derive(Debug, Clone)]
pub struct Listed {
    /// The name to write in the file.
    pub line: String,
    /// What the game asks by when it draws it.
    pub asked: Asked,
    /// Where it is listed.
    pub section: Section,
    /// The disc's width.
    pub width: u32,
    /// The disc's height.
    pub height: u32,
    /// The thumbnail's file name below the output folder, when one was made.
    pub thumbnail: Option<String>,
}

/// What a disc holds.
#[derive(Debug)]
pub struct Listing {
    /// The title's slug, the file's table name.
    pub title: String,
    /// The platform's table name.
    pub platform: Option<&'static str>,
    /// The pictures.
    pub pictures: Vec<Listed>,
    /// Names the game reads as data (normal and light maps and the like): not listed.
    pub data: Vec<String>,
    /// Names the game is not known to take a file for (effect, particle and canvas pictures,
    /// and what no model or menu here names): not listed.
    pub unhooked: Vec<String>,
    /// Pictures no name can be written for, or that would not read: not listed.
    pub left_out: usize,
}

/// Where a thumbnail is handed as it is made: its pixels, and the name to keep it under.
pub type Thumbnails<'a> = Option<&'a mut dyn FnMut(&str, u32, u32, &[u8]) -> Result<()>>;

/// Lists every picture of the disc at `source`, DLC found on the search path included.
///
/// # Errors
///
/// The source not opening as a title, or a thumbnail that will not write.
pub fn list(source: &str, cache: &std::path::Path, thumbnails: Thumbnails<'_>) -> Result<Listing> {
    let roots = oag_source::source::dlc_search_path();
    let scan = oag_source::dlc::packs_from_defaults(&roots, cache);
    let opened = oag_source::title::open_source_in(
        source,
        scan.pulse,
        scan.pure,
        &oag_source::layers::Layering::none(),
    )
    .with_context(|| format!("opening {source}"))?;
    let platform = opened.archives.layout.platform;
    let mut listing = Listing {
        title: opened.title.slug(),
        platform: table_of(platform),
        pictures: Vec::new(),
        data: Vec::new(),
        unhooked: Vec::new(),
        left_out: 0,
    };
    let mut archives = opened.archives;
    let mut thumbnails = thumbnails;
    if matches!(archives.data, Container::Psarc(_)) {
        // The canvas atlases, which the front end cuts up, and the `.gnf` it turns over itself.
        let mut past: Vec<String> = opened
            .title
            .archives
            .add_ons
            .iter()
            .map(|add_on| stem(add_on.label_atlas))
            .collect();
        if let Some(front_end) = opened.title.front_end {
            past.extend(front_end.touch.map(|touch| stem(touch.canvas_texture)));
            past.extend(front_end.bottom_up_gnf.iter().map(|name| stem(name)));
        }
        models::list(&mut archives, &past, &mut listing, &mut thumbnails)?;
    } else {
        let spellings = executables(source);
        wad::list(
            &mut archives,
            platform,
            &mut listing,
            &mut thumbnails,
            spellings,
        )?;
    }
    listing
        .pictures
        .sort_by(|a, b| (a.section, &a.line).cmp(&(b.section, &b.line)));
    Ok(listing)
}

/// Whether a name lies where only effects and particles read it, past the packs. The engine
/// flares are the one such folder a pack reaches.
fn effect_picture(name: &str) -> bool {
    name.starts_with("data/psys/")
        || name.starts_with("data/tex/") && !name.starts_with("data/tex/engineflare/")
}

/// The paths the disc's programs spell, which name entries no archive file does. Empty for a
/// source that is not a disc image.
fn executables(source: &str) -> std::collections::BTreeSet<String> {
    /// The most of one program that is read.
    const MOST: u64 = 20_000_000;
    let mut spellings = std::collections::BTreeSet::new();
    let Ok(mut disc) = oag_disc::DiscImage::open(source) else {
        return spellings;
    };
    let Ok(entries) = disc.entries().map(<[_]>::to_vec) else {
        return spellings;
    };
    for entry in entries {
        let path = entry.path.to_ascii_lowercase();
        if (path.ends_with(".bin") || path.contains("sces_"))
            && let Ok(blob) = disc.read_entry_range(&entry, 0, entry.size.min(MOST))
        {
            wad::spelled(&blob, &mut spellings);
        }
    }
    spellings
}

/// The table of a texture file that is `platform`'s alone, as the game reads it.
fn table_of(platform: Platform) -> Option<&'static str> {
    match platform {
        Platform::Psp => Some("psp"),
        Platform::Ps2 => Some("ps2"),
        Platform::Ps3 => Some("ps3"),
        Platform::Vita => Some("vita"),
        Platform::Ps4 => Some("ps4"),
        Platform::Unknown => None,
    }
}

/// The archives in the order a name is looked for.
fn containers(archives: &mut Archives) -> Vec<&mut Container> {
    let Archives {
        patch,
        data,
        fe,
        extra,
        packs,
        ..
    } = archives;
    patch
        .iter_mut()
        .chain(std::iter::once(data))
        .chain(fe.iter_mut())
        .chain(extra.iter_mut())
        .chain(packs.iter_mut())
        .collect()
}

/// A picture found, before its thumbnail.
struct Found {
    line: String,
    asked: Asked,
    section: Section,
    width: u32,
    height: u32,
}

/// Lists `found`, its thumbnail made of `rgba`.
fn push(
    listing: &mut Listing,
    thumbnails: &mut Thumbnails<'_>,
    found: Found,
    rgba: &[u8],
) -> Result<()> {
    let thumbnail = thumbnail(
        thumbnails,
        listing.pictures.len(),
        found.width,
        found.height,
        rgba,
    )?;
    listing.pictures.push(Listed {
        line: found.line,
        asked: found.asked,
        section: found.section,
        width: found.width,
        height: found.height,
        thumbnail,
    });
    Ok(())
}

/// The name to write for `path`: without its ending, unless what is left would itself be read as
/// ending in one (`and_thinsteps.tga.gtf`).
fn written(path: &str) -> String {
    let name = stem(path);
    if stem(&name) == name {
        return name;
    }
    let ending = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    format!("{name}.{ending}")
}

/// The longest side of a thumbnail.
const THUMBNAIL: u32 = 128;

/// Hands a thumbnail of `rgba` to `thumbnails` and returns its name.
fn thumbnail(
    thumbnails: &mut Thumbnails<'_>,
    number: usize,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<Option<String>> {
    let Some(write) = thumbnails.as_mut() else {
        return Ok(None);
    };
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return Ok(None);
    }
    let longest = width.max(height);
    let (w, h) = if longest <= THUMBNAIL {
        (width, height)
    } else {
        (
            (width * THUMBNAIL / longest).max(1),
            (height * THUMBNAIL / longest).max(1),
        )
    };
    let small = oag_texture::box_average::box_average(rgba, width, height, w, h);
    let name = format!("thumbnails/{number}.png");
    write(&name, w, h, &small)?;
    Ok(Some(name))
}
