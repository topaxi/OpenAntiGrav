//! `oag-textures.toml`: a mod's pictures for the disc's, named as the disc does
//! (ADR-0135, `docs/tools/mods.md`, "A texture file").
//!
//! One table per title, a platform table under it that beats it, and in each a picture's name
//! against a PNG inside the mod. A line this cannot use costs that line and is said with its
//! line number; only a file that is not TOML, or is not this kind of file, is refused whole.

use std::collections::HashSet;

use oag_texture::replacer::named::{Names, Written};
use toml::de::DeTable;

use crate::Mod;

/// The file, at the mod's root.
pub const FILE: &str = "oag-textures.toml";
/// Its schema kind.
pub const SCHEMA_KIND: &str = "textures";
/// The one major of the schema this build reads.
pub const SCHEMA_MAJOR: u32 = 1;

/// The title tables, by the title's slug.
pub const TITLES: [&str; 5] = [
    "wipeout-pulse",
    "wipeout-pure",
    "wipeout-hd",
    "wipeout-2048",
    "wipeout-omega-collection",
];

/// The platform tables a title table may hold.
pub const PLATFORMS: [&str; 5] = ["psp", "ps2", "ps3", "vita", "ps4"];

/// The disc a file is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct For<'a> {
    /// The title's slug.
    pub title: &'a str,
    /// The platform's table name, when the source's platform has one.
    pub platform: Option<&'a str>,
}

/// What a file names for one disc.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    /// The names.
    pub names: Names,
    /// Each line used: its number, the name it writes and the PNG.
    pub lines: Vec<(usize, Written, String)>,
    /// What a line could not be used for, each naming the file and line.
    pub problems: Vec<String>,
}

/// Reads `module`'s texture file for `disc`; `None` when it has none.
///
/// # Errors
///
/// The file will not read, is not TOML, or its `[toml-schema]` is not this format's.
pub fn read(module: &Mod, disc: For<'_>) -> Result<Option<Read>, String> {
    let label = module.label();
    let text = module
        .read_text(FILE)
        .map_err(|e| format!("{label}: {e}"))?;
    let Some(text) = text else {
        return Ok(None);
    };
    let held: HashSet<String> = module.names().into_iter().collect();
    parse(&text, disc, &|path| held.contains(path))
        .map(Some)
        .map_err(|why| format!("{label}: {why}"))
}

/// Parses the file's `text` for `disc`; `holds` answers whether the mod has a file.
///
/// # Errors
///
/// As [`read`].
pub fn parse(text: &str, disc: For<'_>, holds: &dyn Fn(&str) -> bool) -> Result<Read, String> {
    let document = DeTable::parse(text).map_err(|e| format!("{FILE}: {e}"))?;
    let document = document.into_inner();
    header(&document)?;
    let mut reading = Reading {
        text,
        holds,
        names: Names::default(),
        said: Vec::new(),
        lines: Vec::new(),
    };
    for (key, value) in &document {
        let title = key.get_ref().as_ref();
        if title == oag_schema::TABLE {
            continue;
        }
        let at = key.span().start;
        if !TITLES.contains(&title) {
            reading.say(
                at,
                format!("[{title}] is no title; use one of {}", TITLES.join(", ")),
            );
            continue;
        }
        let Some(table) = value.get_ref().as_table() else {
            reading.say(at, format!("{title} has to be a table: write [{title}]"));
            continue;
        };
        if title != disc.title {
            continue;
        }
        // The platform table first: the first file given for a name keeps it.
        for (key, value) in table {
            let name = key.get_ref().as_ref();
            let Some(below) = value.get_ref().as_table() else {
                continue;
            };
            if !PLATFORMS.contains(&name) {
                reading.say(
                    key.span().start,
                    format!(
                        "[{title}.{name}] is no platform; use one of {}",
                        PLATFORMS.join(", ")
                    ),
                );
            } else if Some(name) == disc.platform {
                reading.table(below, disc);
            }
        }
        reading.table(table, disc);
    }
    // In the file's own order, not the tables' as parsed.
    reading.said.sort_by_key(|(line, _)| *line);
    Ok(Read {
        names: reading.names,
        lines: reading.lines,
        problems: reading.said.into_iter().map(|(_, why)| why).collect(),
    })
}

fn header(document: &DeTable<'_>) -> Result<(), String> {
    let field = |table: &DeTable<'_>, name: &str| {
        table
            .iter()
            .find(|(key, _)| key.get_ref().as_ref() == name)
            .and_then(|(_, value)| value.get_ref().as_str().map(str::to_string))
    };
    let header = document
        .iter()
        .find(|(key, _)| key.get_ref().as_ref() == oag_schema::TABLE)
        .and_then(|(_, value)| value.get_ref().as_table())
        .map(|table| oag_schema::Header {
            location: field(table, "location").unwrap_or_default(),
            version: field(table, "version").unwrap_or_default(),
        });
    oag_schema::check(header.as_ref(), SCHEMA_KIND, SCHEMA_MAJOR)
        .map_err(|why| format!("{FILE}: {why}"))
}

struct Reading<'a> {
    text: &'a str,
    holds: &'a dyn Fn(&str) -> bool,
    names: Names,
    /// What could not be used, with the line it is on.
    said: Vec<(usize, String)>,
    /// Each line used.
    lines: Vec<(usize, Written, String)>,
}

impl Reading<'_> {
    fn line(&self, at: usize) -> usize {
        1 + self.text[..at].bytes().filter(|&b| b == b'\n').count()
    }

    fn say(&mut self, at: usize, why: String) {
        let line = self.line(at);
        self.said.push((line, format!("{FILE} line {line}: {why}")));
    }

    /// The name lines of one table, in the order written; subtables are the caller's.
    fn table(&mut self, table: &DeTable<'_>, disc: For<'_>) {
        let mut lines: Vec<_> = table
            .iter()
            .filter(|(_, value)| value.get_ref().as_table().is_none())
            .collect();
        lines.sort_by_key(|(key, _)| key.span().start);
        let mut here: Vec<(Written, usize)> = Vec::new();
        for (key, value) in lines {
            let (name, at) = (key.get_ref().as_ref(), key.span().start);
            let written = match Written::parse(name) {
                Ok(written) => written,
                Err(why) => {
                    self.say(at, format!("{name:?}: {why}"));
                    continue;
                }
            };
            if written.has_model() && !matches!(disc.platform, Some("psp") | None) {
                self.say(
                    at,
                    format!(
                        "{name:?}: @model works on PSP discs only; write the name alone, or put \
                         the line in the .psp table"
                    ),
                );
                continue;
            }
            let Some(file) = value.get_ref().as_str() else {
                self.say(
                    at,
                    format!("{name:?}: write the PNG's path in quotes, as \"art/picture.png\""),
                );
                continue;
            };
            if !file.to_ascii_lowercase().ends_with(".png") {
                self.say(at, format!("{name:?}: {file:?} is not a .png"));
                continue;
            }
            if !(self.holds)(file) {
                self.say(
                    at,
                    format!("{name:?}: {file:?} is not in the mod; paths start at its root"),
                );
                continue;
            }
            if let Some((_, first)) = here.iter().find(|(other, _)| *other == written) {
                let first = *first;
                self.say(
                    at,
                    format!("{name:?}: line {first} names the same picture and is the one used"),
                );
                continue;
            }
            let line = self.line(at);
            here.push((written.clone(), line));
            self.lines.push((line, written.clone(), file.to_string()));
            self.names.add(written, file);
        }
    }
}

#[cfg(test)]
mod tests;
