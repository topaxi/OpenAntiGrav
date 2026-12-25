//! A mod's replacement pictures, indexed and lazily read: what a texture's name ([`named`]) or
//! its emulator key finds.
//!
//! [`Replacements`] holds one mod's tables and a [`Files`] reader over its pictures (PNG, or a
//! `.zim`: [`crate::zim`]): the names of our own texture file, a `textures.ini`'s keys, a PCSX2
//! pack's file names. The names are asked first. A PPSSPP key is [`Stored::replacement`]'s, in
//! PPSSPP's own order (`(K, H)`, then `(K, 0)`, then `(0, H)`); a hit is decoded the
//! first time it is asked for and kept under a byte cap. Nothing here reads a pack at
//! boot and nothing reaches simulation state: it is what a decoder asks while it builds
//! a picture (`docs/formats/ppsspp-texture-pack.md`, "Ready to wire").
//!
//! The packs that are on are **active** together as one [`Stack`] ([`install`]), a process-wide
//! switch set for the title opened, which every decoder reads through [`find`] for as long as
//! it is set; a decoder with no pack active pays one lock read. The packs are asked in order and
//! the first that has a picture for a texture wins.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::replacement::{Replacement, Stored};
use crate::replacement_pack::Pack;

pub mod named;

pub use named::{Names, Picture};

/// The longest side of a picture our own texture file names (ADR-0135).
pub const MAX_NAMED_SIDE: u32 = 4096;

/// The largest PNG our own texture file names, bytes (ADR-0135).
pub const MAX_NAMED_BYTES: usize = 16 << 20;

/// A pack's files by path, as the ini spells them (forward slashes, relative to the pack).
pub trait Files: Send + Sync {
    /// The file's bytes, `None` when the pack does not ship it.
    fn read(&self, name: &str) -> Option<Vec<u8>>;
}

/// A decoded replacement picture, RGBA8888, top row first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// Why a pack is not used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// `[options] hash` is not `xxh64`.
    Hash(String),
    /// `ignoreAddress` is not true: the keys carry guest addresses nothing here can know.
    Address,
    /// A section that changes what is hashed (`[hashranges]`, `[reducehashranges]`).
    Section(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Hash(kind) => write!(f, "[options] hash = {kind}, not xxh64"),
            Self::Address => f.write_str("[options] ignoreAddress is not true"),
            Self::Section(name) => write!(f, "a [{name}] section, which changes what is hashed"),
        }
    }
}

impl std::error::Error for Refused {}

/// The most decoded pixels kept at once, bytes. **Chosen**: a Pulse race touches a few
/// hundred replacements, and the 2026 pack's images total 553 MB, which a handheld
/// cannot hold.
pub const CACHE_CAP: usize = 192 << 20;

/// The longest side of a replacement picture an atlas takes (the HUD sheet, a font): wgpu's
/// default `max_texture_dimension_2d`, which every backend we draw on has. A pack's larger
/// picture leaves the disc's own atlas in place, and a report line says so.
pub const MAX_ATLAS_SIDE: u32 = 8192;

/// A pack: its key table over [`Files`].
pub struct Replacements {
    name: String,
    files: Box<dyn Files>,
    serials: Vec<String>,
    /// `(dim ^ clut, data)` to the PNG's path; an empty path is a blank line, which
    /// leaves the texture alone. A key with no data hash is stored with `data` 0.
    table: HashMap<(u32, u32), String>,
    /// A PCSX2 pack's files by key ([`crate::replacement_pcsx2`]); empty for a PPSSPP pack.
    pcsx2: HashMap<crate::replacement_pcsx2::Key, String>,
    /// Our own texture file's names for the title opened.
    names: Names,
    /// What our own texture file asked for and did not get, for the load report.
    notes: Vec<String>,
    cache: Mutex<Cache>,
    replaced: AtomicUsize,
}

#[derive(Default)]
struct Cache {
    images: HashMap<String, Option<Arc<Image>>>,
    bytes: usize,
}

impl std::fmt::Debug for Replacements {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Replacements")
            .field("name", &self.name)
            .field("keys", &self.table.len())
            .finish_non_exhaustive()
    }
}

impl Replacements {
    /// Indexes `ini`, the text of a pack's `textures.ini`, over `files`.
    ///
    /// # Errors
    ///
    /// The pack hashes differently from what [`Stored::replacement`] computes.
    pub fn new(name: &str, ini: &str, files: Box<dyn Files>) -> Result<Self, Refused> {
        let pack = Pack::parse(ini);
        // PPSSPP's default when `hash` is absent is its quick hash, not xxh64.
        let kind = pack.hash_kind().unwrap_or_else(|| "quick".to_string());
        if kind != "xxh64" {
            return Err(Refused::Hash(kind));
        }
        if !pack.flag("ignoreaddress") {
            return Err(Refused::Address);
        }
        if let Some(section) = pack.other_sections.keys().next() {
            return Err(Refused::Section(section.clone()));
        }
        let mut table = HashMap::new();
        for line in pack.hashes.iter().filter(|line| line.level == 0) {
            // The first of two lines naming one key wins, as PPSSPP's map keeps it.
            table
                .entry((line.cache_key as u32, line.data_hash.unwrap_or(0)))
                .or_insert_with(|| line.target.replace('\\', "/"));
        }
        Ok(Self {
            name: name.to_string(),
            files,
            serials: pack.games.into_iter().map(|(serial, _)| serial).collect(),
            table,
            pcsx2: HashMap::new(),
            names: Names::default(),
            notes: Vec::new(),
            cache: Mutex::new(Cache::default()),
            replaced: AtomicUsize::new(0),
        })
    }

    /// A PCSX2 pack for the disc `serial`: `paths` are the pack's picture files as `files`
    /// spells them, each named by the key in its file name. A file whose name is not a
    /// key ([`crate::replacement_pcsx2::parse_stem`]) or not a PNG replaces nothing; the
    /// first of two naming one key wins, as PCSX2's map keeps it.
    #[must_use]
    pub fn pcsx2(
        name: &str,
        serial: &str,
        paths: impl IntoIterator<Item = String>,
        files: Box<dyn Files>,
    ) -> Self {
        let mut keyed = HashMap::new();
        for path in paths {
            let leaf = path.rsplit('/').next().unwrap_or(&path);
            let Some(stem) = leaf
                .strip_suffix(".png")
                .or_else(|| leaf.strip_suffix(".PNG"))
            else {
                continue;
            };
            if let Some(key) = crate::replacement_pcsx2::parse_stem(stem) {
                keyed.entry(key).or_insert(path);
            }
        }
        Self {
            name: name.to_string(),
            files,
            serials: vec![serial.to_string()],
            table: HashMap::new(),
            pcsx2: keyed,
            names: Names::default(),
            notes: Vec::new(),
            cache: Mutex::new(Cache::default()),
            replaced: AtomicUsize::new(0),
        }
    }

    /// A mod with our own texture file and no emulator pack.
    #[must_use]
    pub fn by_name(name: &str, names: Names, files: Box<dyn Files>) -> Self {
        Self {
            name: name.to_string(),
            files,
            serials: Vec::new(),
            table: HashMap::new(),
            pcsx2: HashMap::new(),
            names,
            notes: Vec::new(),
            cache: Mutex::new(Cache::default()),
            replaced: AtomicUsize::new(0),
        }
    }

    /// Adds the names of the mod's own texture file, which are asked before the pack's keys.
    pub fn add_names(&mut self, names: Names) {
        self.names = names;
    }

    /// Adds what the load report says about this mod's texture file.
    pub fn add_notes(&mut self, notes: Vec<String>) {
        self.notes.extend(notes);
    }

    /// What the load report says about this mod's texture file.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Whether the mod's own texture file names anything.
    #[must_use]
    pub fn has_names(&self) -> bool {
        !self.names.is_empty()
    }

    /// Forgets the emulator pack's keys, for a disc they were not made for; the names stay.
    pub fn drop_keys(&mut self) {
        self.table.clear();
        self.pcsx2.clear();
        self.serials.clear();
    }

    /// The pack's name, for the load report.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether `other` is this pack opened again: the same name over the same keys for the
    /// same discs.
    #[must_use]
    pub fn same_pack(&self, other: &Self) -> bool {
        self.name == other.name
            && self.keys() == other.keys()
            && self.names == other.names
            && self.serials == other.serials
    }

    /// Bytes of decoded pictures held.
    #[must_use]
    pub fn cached_bytes(&self) -> usize {
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .bytes
    }

    /// Drops the decoded pictures; they are read again when next asked for.
    pub fn release_cache(&self) {
        *self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Cache::default();
    }

    /// Names our own texture file gives.
    #[must_use]
    pub fn names(&self) -> usize {
        self.names.len()
    }

    /// Keys the ini names.
    #[must_use]
    pub fn keys(&self) -> usize {
        self.table.len() + self.pcsx2.len()
    }

    /// How many textures [`Self::find`] has handed out since this pack was made.
    #[must_use]
    pub fn replaced(&self) -> usize {
        self.replaced.load(Ordering::Relaxed)
    }

    /// Whether the pack's `[games]` names the disc `serial`, in either spelling
    /// (`UCES00465`, `UCES-00465`). A pack naming none serves every game.
    #[must_use]
    pub fn serves(&self, serial: &str) -> bool {
        let bare = |s: &str| s.replace('-', "").to_ascii_uppercase();
        self.serials.is_empty() || self.serials.iter().any(|s| bare(s) == bare(serial))
    }

    /// The picture our own texture file names for `picture`, `None` when it names none, the
    /// PNG is not there or does not decode, or it is past [`MAX_NAMED_SIDE`] or
    /// [`MAX_NAMED_BYTES`].
    #[must_use]
    pub fn find_named(&self, picture: &Picture<'_>) -> Option<Arc<Image>> {
        let path = self.names.file(picture)?;
        let image = self.named_image(path)?;
        self.replaced.fetch_add(1, Ordering::Relaxed);
        Some(image)
    }

    fn named_image(&self, path: &str) -> Option<Arc<Image>> {
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(hit) = cache.images.get(path) {
            return hit.clone();
        }
        let image = match self.files.read(path) {
            None => {
                log::warn!("{}: {path}: the mod does not hold this file", self.name);
                None
            }
            Some(bytes) if bytes.len() > MAX_NAMED_BYTES => {
                log::warn!(
                    "{}: {path}: {} MiB, past the {} MiB a picture may be; the disc's own picture is \
                     drawn",
                    self.name,
                    bytes.len() >> 20,
                    MAX_NAMED_BYTES >> 20
                );
                None
            }
            Some(bytes) => match decode_png(&bytes) {
                None => {
                    log::warn!(
                        "{}: {path}: not a PNG this game reads; save it as 8-bit RGBA",
                        self.name
                    );
                    None
                }
                Some(image) if image.width.max(image.height) > MAX_NAMED_SIDE => {
                    log::warn!(
                        "{}: {path}: {}x{}, past {MAX_NAMED_SIDE} a side, so the disc's own picture is \
                         drawn; save it at {MAX_NAMED_SIDE} or less",
                        self.name,
                        image.width,
                        image.height
                    );
                    None
                }
                Some(image) => Some(Arc::new(image)),
            },
        };
        cache.hold(path, image.clone());
        image
    }

    /// The picture that replaces `texture`, `None` when the pack has none for it, names
    /// none (a blank line), or ships a PNG that does not decode.
    ///
    /// A texture whose full key cannot be known from its file (the palette hash reads
    /// the heap, [`Replacement::key`] `None`) is found by data hash alone: only a line
    /// with no cache key can name it.
    #[must_use]
    pub fn find(&self, texture: &Stored) -> Option<Arc<Image>> {
        let image = self.lookup(&texture.replacement()?)?;
        self.replaced.fetch_add(1, Ordering::Relaxed);
        Some(image)
    }

    /// The picture a PCSX2 pack has for a Pulse PS2 texture blob, `None` when the pack is
    /// not a PCSX2 pack, has none for it, or ships a PNG that does not decode.
    #[must_use]
    pub fn find_ps2(&self, blob: &[u8]) -> Option<Arc<Image>> {
        if self.pcsx2.is_empty() {
            return None;
        }
        let name = crate::replacement_pcsx2::name(blob).ok()?;
        let image = self.image(self.pcsx2.get(&name.key())?)?;
        self.replaced.fetch_add(1, Ordering::Relaxed);
        // PCSX2 dumps the GS's own alpha, 128 fully opaque; the engine reads 0-255
        // (`Ps2Texture::to_rgba` doubles and saturates it the same way).
        let mut rgba = image.rgba.clone();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[3] = pixel[3].saturating_mul(2);
        }
        Some(Arc::new(Image {
            width: image.width,
            height: image.height,
            rgba,
        }))
    }

    fn lookup(&self, wanted: &Replacement) -> Option<Arc<Image>> {
        let mut tries = Vec::with_capacity(3);
        if let Some(key) = wanted.key {
            tries.push((key.dim_clut, wanted.data));
            tries.push((key.dim_clut, 0));
        }
        tries.push((0, wanted.data));
        // PPSSPP stops at the first line that matches; a blank one is "leave it alone".
        let path = tries.iter().find_map(|key| self.table.get(key))?;
        if path.is_empty() {
            return None;
        }
        self.image(path)
    }

    fn image(&self, path: &str) -> Option<Arc<Image>> {
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(hit) = cache.images.get(path) {
            return hit.clone();
        }
        let image = self
            .files
            .read(path)
            .and_then(|bytes| decode_picture(&bytes))
            .map(Arc::new);
        cache.hold(path, image.clone());
        image
    }
}

impl Cache {
    /// Keeps `image` (or that `path` has none) under [`CACHE_CAP`]: a picture past the
    /// whole cap is not kept, so the cap holds with a pack on for the whole session.
    fn hold(&mut self, path: &str, image: Option<Arc<Image>>) {
        if let Some(image) = &image {
            if image.rgba.len() > CACHE_CAP {
                return;
            }
            if self.bytes + image.rgba.len() > CACHE_CAP {
                self.images.clear();
                self.bytes = 0;
            }
            self.bytes += image.rgba.len();
        }
        self.images.insert(path.to_string(), image);
    }
}

/// A pack's picture as RGBA8888, by what the file starts with: a PPSSPP `.zim` or a PNG. `None`
/// for anything the decoders refuse. (PPSSPP also takes `.dds` and `.ktx2`; no pack found ships
/// them.)
fn decode_picture(bytes: &[u8]) -> Option<Image> {
    if crate::zim::is_zim(bytes) {
        crate::zim::decode(bytes).ok()
    } else {
        decode_png(bytes)
    }
}

/// A PNG as RGBA8888. `None` for anything the decoder refuses.
pub fn decode_png(bytes: &[u8]) -> Option<Image> {
    /// Each whole `N`-byte pixel of `data` as one RGBA pixel, written straight into a sized buffer.
    fn expand<const N: usize>(data: &[u8], rgba: impl Fn(&[u8; N]) -> [u8; 4]) -> Vec<u8> {
        let pixels = data.as_chunks::<N>().0;
        let mut out = vec![0; pixels.len() * 4];
        for (dst, src) in out.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
            *dst = rgba(src);
        }
        out
    }

    let mut decoder = ::png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(::png::Transformations::EXPAND | ::png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    let data = &buffer[..frame.buffer_size()];
    let rgba = match frame.color_type {
        ::png::ColorType::Rgba => data.to_vec(),
        ::png::ColorType::Rgb => expand::<3>(data, |p| [p[0], p[1], p[2], 255]),
        ::png::ColorType::GrayscaleAlpha => expand::<2>(data, |p| [p[0], p[0], p[0], p[1]]),
        ::png::ColorType::Grayscale => expand::<1>(data, |p| [p[0], p[0], p[0], 255]),
        ::png::ColorType::Indexed => return None,
    };
    (frame.width > 0 && frame.height > 0).then_some(Image {
        width: frame.width,
        height: frame.height,
        rgba,
    })
}

/// The packs that are on, in the order they are asked.
///
/// A pack that has no picture for a texture leaves it to the next: a key it does not name, one
/// it names with a blank line, and one whose PNG it does not ship or cannot be decoded. Inside one
/// pack the lookup is PPSSPP's own ([`Replacements::find`]).
#[derive(Debug, Default)]
pub struct Stack {
    packs: Vec<Arc<Replacements>>,
}

impl Stack {
    /// The packs, first asked first.
    #[must_use]
    pub fn packs(&self) -> &[Arc<Replacements>] {
        &self.packs
    }

    /// Each pack in turn: its names for `picture`, then its keys through `keyed`.
    fn pick(
        &self,
        picture: &Picture<'_>,
        keyed: impl Fn(&Replacements) -> Option<Arc<Image>>,
    ) -> Option<Arc<Image>> {
        self.packs
            .iter()
            .find_map(|pack| pack.find_named(picture).or_else(|| keyed(pack)))
    }

    /// The first pack's picture for `picture`, by name or by `texture`'s PPSSPP key.
    #[must_use]
    pub fn find(&self, picture: &Picture<'_>, texture: &Stored) -> Option<Arc<Image>> {
        self.pick(picture, |pack| pack.find(texture))
    }

    /// The first pack's picture for `picture`, by name or by the PS2 `blob`'s PCSX2 name.
    #[must_use]
    pub fn find_ps2(&self, picture: &Picture<'_>, blob: &[u8]) -> Option<Arc<Image>> {
        self.pick(picture, |pack| pack.find_ps2(blob))
    }

    /// The first pack that names `picture`.
    #[must_use]
    pub fn find_named(&self, picture: &Picture<'_>) -> Option<Arc<Image>> {
        self.packs.iter().find_map(|pack| pack.find_named(picture))
    }
}

static ACTIVE: RwLock<Option<Arc<Stack>>> = RwLock::new(None);

/// Makes `packs`, first asked first, the ones every decoder on the load path asks; none for an
/// empty list.
pub fn install(packs: Vec<Arc<Replacements>>) {
    *ACTIVE
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        (!packs.is_empty()).then(|| Arc::new(Stack { packs }));
}

/// The active packs, if any are on.
#[must_use]
pub fn active() -> Option<Arc<Stack>> {
    ACTIVE
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// The active packs' picture written under `picture`'s name, for a decoder with no key of an
/// emulator's to offer.
#[must_use]
pub fn named(picture: &Picture<'_>) -> Option<Arc<Image>> {
    active()?.find_named(picture)
}

/// The active packs' picture for a standalone picture blob read as `name`, `None` when no pack
/// is on or none has one for it: by name for any blob, by PPSSPP key for a `.mip`. A picture drawn whole (UVs are fractions of it), never an
/// atlas cut by pixel offsets: those stay the disc's own.
#[must_use]
pub fn mip(name: &str, blob: &[u8]) -> Option<Arc<Image>> {
    let stack = active()?;
    let picture = Picture::path(name);
    match Stored::from_mip(blob) {
        Ok(stored) => stack.find(&picture, &stored),
        Err(_) => stack.find_named(&picture),
    }
}

/// The active packs' picture for the glyph atlas of the `.fnt` read as `name`, `None` when no
/// pack is on, the blob has no embedded atlas (a PS2 face keeps it in the next archive entry),
/// or no pack has one for it. The picture is the whole atlas: the caller scales every glyph box
/// by its factor.
#[must_use]
pub fn font(name: &str, blob: &[u8]) -> Option<Arc<Image>> {
    let stack = active()?;
    stack.find(&Picture::path(name), &Stored::from_font_atlas(blob).ok()?)
}

/// The active packs' picture for one block of a PSP ship skin file
/// ([`crate::ship_skin::Block::with_stored`]), `None` when no pack is on or none has one.
#[must_use]
pub fn skin(picture: &Picture<'_>, block: &crate::ship_skin::Block) -> Option<Arc<Image>> {
    let stack = active()?;
    block.with_stored(|stored| stack.find(picture, stored))?
}

/// The active packs' picture for a Pulse PS2 texture blob, `None` when no pack is on or none
/// has one for it.
#[must_use]
pub fn ps2(picture: &Picture<'_>, blob: &[u8]) -> Option<Arc<Image>> {
    active()?.find_ps2(picture, blob)
}

/// [`Stack::find`] on the active packs, for a texture the caller has no name for.
#[must_use]
pub fn find(texture: &Stored) -> Option<Arc<Image>> {
    active()?.find(&Picture::unnamed(), texture)
}

#[cfg(test)]
mod tests;
