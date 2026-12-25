//! Pictures named as the disc names them: what our own texture file writes and what a decoder
//! asks by (ADR-0135).
//!
//! A written name is the disc's path without its ending; `#` and eight digits is the hash an
//! archive stores in place of a name; `@model` narrows to one model file and `:1` to `:4` to
//! one block of a skin file. A decoder that holds the path asks by it; one that holds only an
//! entry's hash asks by that, so each written name is also held under its hash with every
//! picture ending.

use std::collections::HashMap;

use oag_formats::wad;

/// The endings a picture's entry can carry, tried when a written name meets an entry hash.
const ENDINGS: [&str; 6] = ["mip", "pct", "tga", "png", "fnt", "dat"];

/// What a decoder holds of the picture it is about to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source<'a> {
    /// The path it read, or the one the model names, in any spelling.
    Path(&'a str),
    /// The hash of an entry whose name it does not have.
    Entry(u32),
    /// Neither: only an emulator's key can find it.
    Unnamed,
}

/// One picture a decoder asks the packs for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture<'a> {
    /// The picture.
    pub source: Source<'a>,
    /// The model file that draws it.
    pub model: Option<&'a str>,
    /// The block of a skin file, 1 to 4.
    pub block: Option<u8>,
}

impl<'a> Picture<'a> {
    /// The picture at `path`.
    #[must_use]
    pub const fn path(path: &'a str) -> Self {
        Self {
            source: Source::Path(path),
            model: None,
            block: None,
        }
    }

    /// The picture whose entry hashes to `hash`.
    #[must_use]
    pub const fn entry(hash: u32) -> Self {
        Self {
            source: Source::Entry(hash),
            model: None,
            block: None,
        }
    }

    /// A picture the decoder has no name for.
    #[must_use]
    pub const fn unnamed() -> Self {
        Self {
            source: Source::Unnamed,
            model: None,
            block: None,
        }
    }

    /// The picture as `model` draws it.
    #[must_use]
    pub const fn in_model(mut self, model: Option<&'a str>) -> Self {
        self.model = model;
        self
    }

    /// Block `block` (1 to 4) of a skin file.
    #[must_use]
    pub const fn block(mut self, block: u8) -> Self {
        self.block = Some(block);
        self
    }
}

/// The file endings a name is compared without. Any other dot is part of the name
/// (`caustics/save.03`).
const FILE_ENDINGS: [&str; 15] = [
    "mip", "pct", "tga", "png", "fnt", "dat", "gtf", "gxt", "gnf", "dds", "jpg", "bmp", "tif",
    "vex", "rcsmodel",
];

/// A disc path as a written name is compared: lower case, `/`, from `data/` on, no drive, no
/// file ending, Omega's `texturesps4` as `textures`.
#[must_use]
pub fn stem(path: &str) -> String {
    let mut out = path.replace('\\', "/").to_ascii_lowercase();
    // A model's texture can be named by the artists' own path; the disc's begins at `data/`.
    let start = if out.starts_with("data/") {
        0
    } else {
        out.find("/data/").map_or(0, |at| at + 1)
    };
    out.drain(..start);
    // An artists' path outside `data/` keeps its folders and loses its drive.
    if out.as_bytes().get(1) == Some(&b':') {
        out.drain(..2);
    }
    let lead = out.len() - out.trim_start_matches('/').len();
    out.drain(..lead);
    out = out.replace("/texturesps4/", "/textures/");
    if let Some(dot) = out.rfind('.')
        && FILE_ENDINGS.contains(&&out[dot + 1..])
    {
        out.truncate(dot);
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Id {
    Stem(String),
    Hash(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    picture: Id,
    model: Option<Id>,
    block: Option<u8>,
}

/// Why a written name is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadName {
    /// Nothing before `@` or `:`, or after `@`.
    Empty,
    /// `#` not followed by exactly eight hexadecimal digits.
    Number,
    /// `:` not followed by 1, 2, 3 or 4.
    Block,
}

impl std::fmt::Display for BadName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "the picture's name is empty on one side",
            Self::Number => "`#` takes exactly eight hexadecimal digits, as in #F47C198E",
            Self::Block => "`:` takes a skin block, :1 to :4",
        })
    }
}

/// A written name, parsed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Written(Key);

impl Written {
    /// Parses `name`, `name@model`, `#XXXXXXXX` or `name:1`.
    ///
    /// # Errors
    ///
    /// [`BadName`].
    pub fn parse(text: &str) -> Result<Self, BadName> {
        let (text, block) = match text.rsplit_once(':') {
            Some((head, tail)) => match tail {
                "1" | "2" | "3" | "4" => (head, tail.parse().ok()),
                _ => return Err(BadName::Block),
            },
            None => (text, None),
        };
        let (picture, model) = match text.split_once('@') {
            Some((picture, model)) => (picture, Some(Self::id(model)?)),
            None => (text, None),
        };
        Ok(Self(Key {
            picture: Self::id(picture)?,
            model,
            block,
        }))
    }

    /// Whether the name carries `@model`.
    #[must_use]
    pub fn has_model(&self) -> bool {
        self.0.model.is_some()
    }

    fn id(text: &str) -> Result<Id, BadName> {
        if let Some(number) = text.strip_prefix('#') {
            let eight = number.len() == 8 && number.bytes().all(|b| b.is_ascii_hexdigit());
            return u32::from_str_radix(number, 16)
                .ok()
                .filter(|_| eight)
                .map(Id::Hash)
                .ok_or(BadName::Number);
        }
        let stem = stem(text);
        if stem.is_empty() {
            return Err(BadName::Empty);
        }
        Ok(Id::Stem(stem))
    }
}

/// Written names and the file that replaces each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    written: HashMap<Key, String>,
    /// Each written name under its hash with every ending, for a decoder that holds only an
    /// entry's hash.
    hashed: HashMap<Key, String>,
}

impl Names {
    /// Holds `file` for `name`; the first file given for a name keeps it.
    pub fn add(&mut self, name: Written, file: &str) {
        let key = name.0;
        if let Id::Stem(stem) = &key.picture {
            for ending in ENDINGS {
                let picture = Id::Hash(wad::hash_name(&format!("{stem}.{ending}")));
                self.hashed
                    .entry(Key {
                        picture,
                        ..key.clone()
                    })
                    .or_insert_with(|| file.to_string());
            }
        }
        self.written.entry(key).or_insert_with(|| file.to_string());
    }

    /// Whether nothing is named.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.written.is_empty()
    }

    /// How many names are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.written.len()
    }

    /// The file named for `picture`: a name with `@model` before the same name without.
    #[must_use]
    pub fn file(&self, picture: &Picture<'_>) -> Option<&str> {
        if self.is_empty() {
            return None;
        }
        let pictures: [Option<Id>; 2] = match picture.source {
            Source::Path(path) => [
                Some(Id::Stem(stem(path))),
                Some(Id::Hash(wad::hash_name(path))),
            ],
            Source::Entry(hash) => [Some(Id::Hash(hash)), None],
            Source::Unnamed => return None,
        };
        let models: [Option<Option<Id>>; 3] = match picture.model {
            Some(model) => [
                Some(Some(Id::Stem(stem(model)))),
                Some(Some(Id::Hash(wad::hash_name(model)))),
                Some(None),
            ],
            None => [Some(None), None, None],
        };
        models.into_iter().flatten().find_map(|model| {
            pictures.iter().flatten().find_map(|id| {
                let key = Key {
                    picture: id.clone(),
                    model: model.clone(),
                    block: picture.block,
                };
                self.written
                    .get(&key)
                    .or_else(|| self.hashed.get(&key))
                    .map(String::as_str)
            })
        })
    }
}

#[cfg(test)]
mod tests;
