//! The WAD titles (Pulse PSP and PS2, Pure): entries by the hash of their names, and textures
//! embedded in `.vex` models.
//!
//! An archive stores no names. They are read from the disc's own files, and each folder those
//! spell is tried with each file name they spell; what stays unnamed is written `#` and the hash.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::Result;
use oag_assets::{Archives, Container, Platform};
use oag_formats::{lzss, wad};
use oag_texture::replacer::named::stem;
use oag_vex::vex;

use super::{Asked, Found, Listing, Section, Thumbnails, containers, push, written};

/// Endings a picture's name can carry, tried with each file name the disc spells.
const PICTURES: [&str; 6] = ["mip", "pct", "tga", "png", "fnt", "dat"];

/// Every entry of the archives and of the archives inside them, the first of a hash winning.
fn walk(archives: &mut Archives, each: &mut dyn FnMut(u32, &[u8]) -> Result<()>) -> Result<()> {
    let mut seen = HashSet::new();
    for container in containers(archives) {
        let Container::Wad(archive) = container else {
            continue;
        };
        for index in 0..archive.directory().entries.len() {
            let hash = archive.directory().entries[index].name_hash;
            if !seen.insert(hash) {
                continue;
            }
            let Ok(blob) = archive.read(index) else {
                continue;
            };
            visit(hash, &blob, 0, &mut seen, each)?;
        }
    }
    Ok(())
}

fn visit(
    hash: u32,
    blob: &[u8],
    depth: u8,
    seen: &mut HashSet<u32>,
    each: &mut dyn FnMut(u32, &[u8]) -> Result<()>,
) -> Result<()> {
    let inner = (depth < 2)
        .then(|| wad::Directory::peek_entry_count(blob).ok())
        .flatten()
        .filter(|&count| count > 0 && count < 4000)
        .and_then(|_| wad::Directory::parse(blob, Some(blob.len() as u64)).ok())
        .filter(|directory| {
            directory
                .entries
                .iter()
                .all(|e| e.offset >= 8 && (e.offset as usize) + (e.size as usize) <= blob.len())
        });
    let Some(directory) = inner else {
        return each(hash, blob);
    };
    for entry in &directory.entries {
        if !seen.insert(entry.name_hash) {
            continue;
        }
        let raw = &blob[entry.offset as usize..][..entry.size as usize];
        let data = match entry.compression {
            wad::Compression::None => raw.to_vec(),
            wad::Compression::Lzss => {
                match lzss::decompress(raw, entry.size_uncompressed as usize) {
                    Ok(data) => data,
                    Err(_) => continue,
                }
            }
            wad::Compression::Zlib => continue,
        };
        visit(entry.name_hash, &data, depth + 1, seen, each)?;
    }
    Ok(())
}

/// What a picture entry of this kind is, when `blob` is one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Sheet,
    Font,
    Skin,
}

fn kind(blob: &[u8], platform: Platform) -> Option<Kind> {
    if oag_texture::ps2_texture::looks_like_ps2_texture(blob)
        || oag_texture::texture::Texture::looks_like_texture(blob)
    {
        Some(Kind::Sheet)
    } else if oag_texture::fnt::looks_like_font(blob) {
        // Only Pulse on PSP asks a pack for a font's atlas.
        (platform == Platform::Psp).then_some(Kind::Font)
    } else {
        // The PS2 build never reads the skin files.
        (platform == Platform::Psp && blob.len() == oag_texture::ship_skin::FILE_LEN)
            .then_some(Kind::Skin)
    }
}

/// The runs of printable text in `blob` that spell a path or a file name.
pub(super) fn spelled(blob: &[u8], paths: &mut BTreeSet<String>) {
    for run in blob.split(|&c| !(0x20..0x7f).contains(&c) || b"\"'<>=,;".contains(&c)) {
        if run.len() < 5 || run.len() > 200 || !run.contains(&b'.') {
            continue;
        }
        if let Ok(text) = std::str::from_utf8(run) {
            paths.insert(text.trim().to_string());
        }
    }
}

/// The name of each hash in `wanted` that the disc's own spellings give.
fn names(spellings: &BTreeSet<String>, wanted: &HashSet<u32>) -> HashMap<u32, String> {
    let mut named = HashMap::new();
    let mut folders = BTreeSet::new();
    let mut files = BTreeSet::new();
    let mut hold = |path: &str| {
        let hash = wad::hash_name(path);
        if wanted.contains(&hash) {
            named.entry(hash).or_insert_with(|| path.to_string());
        }
    };
    for spelling in spellings {
        let lower = spelling.to_ascii_lowercase().replace('/', "\\");
        let path = lower
            .find("data\\")
            .map_or(lower.as_str(), |at| &lower[at..]);
        hold(path);
        let base = match path.rsplit_once('\\') {
            Some((folder, base)) => {
                if folder.starts_with("data") && folder.len() < 80 {
                    folders.insert(folder.to_string());
                }
                base
            }
            None => path,
        };
        if let Some((head, _)) = base.rsplit_once('.')
            && !head.is_empty()
            && head.len() < 60
        {
            files.insert(head.to_string());
            for ending in PICTURES {
                hold(&format!(
                    "{}.{ending}",
                    path.rsplit_once('.').map_or(path, |p| p.0)
                ));
            }
        }
    }
    for folder in &folders {
        for file in &files {
            for ending in PICTURES {
                hold(&format!("{folder}\\{file}.{ending}"));
            }
        }
    }
    named
}

/// One embedded texture as a model holds it.
struct Embedded {
    path: String,
    model: u32,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

pub(super) fn list(
    archives: &mut Archives,
    platform: Platform,
    listing: &mut Listing,
    thumbnails: &mut Thumbnails<'_>,
    mut spellings: BTreeSet<String>,
) -> Result<()> {
    let mut wanted = HashSet::new();
    walk(archives, &mut |hash, blob| {
        if vex::has_magic(blob) {
            wanted.insert(hash);
            spelled(blob, &mut spellings);
        } else if kind(blob, platform).is_some() {
            wanted.insert(hash);
        } else {
            spelled(blob, &mut spellings);
        }
        Ok(())
    })?;
    // A model's texture paths are spellings too.
    walk(archives, &mut |_, blob| {
        if vex::has_magic(blob) {
            for texture in vex::textures(blob)
                .unwrap_or_default()
                .into_iter()
                .flatten()
            {
                spellings.extend(texture.asset_path);
            }
        }
        Ok(())
    })?;
    let named = names(&spellings, &wanted);

    // By the texture's name, then by what it shows: one line for one picture, `@model` for a
    // name that means two.
    let mut embedded: BTreeMap<String, BTreeMap<u64, Embedded>> = BTreeMap::new();
    let mut left_out = 0;
    let mut listing_unhooked = Vec::new();
    walk(archives, &mut |hash, blob| {
        if vex::has_magic(blob) {
            // A PS2 model's pictures are in the texture sets beside it, listed as entries.
            if platform == Platform::Ps2 {
                return Ok(());
            }
            for texture in vex::textures(blob)
                .unwrap_or_default()
                .into_iter()
                .flatten()
            {
                let Some(path) = texture.asset_path.clone() else {
                    left_out += 1;
                    continue;
                };
                let rgba = texture.to_rgba();
                let digest = digest(&rgba);
                embedded
                    .entry(stem(&path))
                    .or_default()
                    .entry(digest)
                    .or_insert(Embedded {
                        path: path.clone(),
                        model: hash,
                        width: texture.width.into(),
                        height: texture.height.into(),
                        rgba,
                    });
            }
            return Ok(());
        }
        let Some(kind) = kind(blob, platform) else {
            return Ok(());
        };
        let name = named.get(&hash).map(|path| written(path));
        if let Some(name) = name.as_ref().filter(|name| super::effect_picture(name)) {
            listing_unhooked.push(name.clone());
            return Ok(());
        }
        let line = name.clone().unwrap_or_else(|| format!("#{hash:08X}"));
        let asked = Asked {
            path: None,
            hash: Some(hash),
            model: None,
            block: None,
        };
        match kind {
            Kind::Sheet => {
                let picture = oag_texture::decode::decode_sniffed(blob)
                    .ok()
                    .map(|picture| {
                        let (width, height) = (picture.width, picture.height);
                        (width, height, picture.into_top_down_rgba())
                    });
                let Some((width, height, rgba)) = picture else {
                    left_out += 1;
                    return Ok(());
                };
                push(
                    listing,
                    thumbnails,
                    Found {
                        line,
                        asked,
                        section: Section::Other,
                        width,
                        height,
                    },
                    &rgba,
                )?;
            }
            Kind::Font => {
                let face = oag_texture::fnt::Font::parse(blob).ok();
                let (Some(face), Some(path)) = (face, named.get(&hash)) else {
                    left_out += 1;
                    return Ok(());
                };
                let asked = Asked {
                    path: Some(path.clone()),
                    hash: None,
                    ..asked
                };
                let (width, height) = (u32::from(face.width), u32::from(face.height));
                let rgba = face.to_rgba();
                push(
                    listing,
                    thumbnails,
                    Found {
                        line,
                        asked,
                        section: Section::Font,
                        width,
                        height,
                    },
                    &rgba,
                )?;
            }
            Kind::Skin => {
                let skin = oag_texture::ship_skin::parse(blob).ok();
                let (Some(skin), Some(path)) = (skin, named.get(&hash)) else {
                    return Ok(());
                };
                for (index, block) in skin.blocks.iter().enumerate() {
                    let number = index as u8 + 1;
                    let asked = Asked {
                        path: Some(path.clone()),
                        hash: None,
                        model: None,
                        block: Some(number),
                    };
                    let (width, height) = (block.width as u32, block.height as u32);
                    let line = format!("{}:{number}", written(path));
                    let rgba = block.to_rgba();
                    push(
                        listing,
                        thumbnails,
                        Found {
                            line,
                            asked,
                            section: Section::Skin,
                            width,
                            height,
                        },
                        &rgba,
                    )?;
                }
            }
        }
        Ok(())
    })?;
    listing.left_out += left_out;
    listing.unhooked.append(&mut listing_unhooked);

    for (_, pictures) in embedded {
        let ambiguous = pictures.len() > 1;
        for picture in pictures.into_values() {
            let name = written(&picture.path);
            let model = named.get(&picture.model).map(|path| written(path));
            let line = if ambiguous {
                match &model {
                    Some(model) => format!("{name}@{model}"),
                    None => format!("{name}@#{:08X}", picture.model),
                }
            } else {
                name.clone()
            };
            let asked = Asked {
                path: Some(picture.path.clone()),
                hash: None,
                model: model.filter(|_| ambiguous),
                block: None,
            };
            let found = Found {
                line,
                asked,
                section: Section::Model,
                width: picture.width,
                height: picture.height,
            };
            push(listing, thumbnails, found, &picture.rgba)?;
        }
    }
    Ok(())
}

fn digest(bytes: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}
