//! Suggests, for a track file on another disc of its host title, which of that disc's pictures
//! to name for the ones it does not have (`docs/tools/blender.md`, "Another platform's disc").
//!
//! Which one fits is the author's call: this ranks by likeness, of the picture and of its name,
//! and draws the candidates beside the original.
//!
//! **Local use only**: the sheet is content from the user's own discs.

use std::fmt::Write as _;
use std::path::Path;

use oag_assets::Archives;
use oag_mesh::mesh::ModelTexture;
use oag_trackfile::art::{Art, TextureSource};

use super::host_export::write_png;
use super::host_lookup::{Hosts, bare_path};
use super::host_table;

/// A picture on the sheet, pixels a side.
const CELL: usize = 96;
/// A picture as it is compared, pixels a side.
const THUMB: usize = 24;
/// Candidates per picture.
const NEAREST: usize = 8;
/// The gap between two pictures of the sheet.
const GAP: usize = 4;
/// What full correlation is worth against a colour distance of 0 to 255: two pictures of one
/// pattern in two tints are nearer than two patterns of one tint.
const PATTERN_WEIGHT: f32 = 30.0;
/// What a part two file names share is worth on the same scale when no other picture has it:
/// `WES_HarimauBanner` and `NewHarimau1` are one team's. A part many pictures have says less.
const NAME_WEIGHT: f32 = 120.0;
/// The fewest characters that count as a shared part, and how many make a whole one.
const NAME_PART: std::ops::RangeInclusive<usize> = 3..=5;

/// A picture small enough to keep hundreds of.
struct Small {
    entry: String,
    name: String,
    /// `CELL` x `CELL` straight RGBA.
    cell: Vec<u8>,
    /// `THUMB` x `THUMB` RGB over black.
    thumb: Vec<[f32; 3]>,
}

impl Small {
    fn new(entry: &str, name: &str, texture: &ModelTexture) -> Option<Self> {
        let rgba = texture.to_rgba()?;
        let cell = shrink(&rgba, texture.width as usize, texture.height as usize, CELL)?;
        let thumb = shrink(&cell, CELL, CELL, THUMB)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[r, g, b, a]| [r, g, b].map(|c| f32::from(c) * f32::from(a) / 255.0))
            .collect();
        Some(Self {
            entry: entry.to_string(),
            // Without the root the PS2 disc's builder left in its names.
            name: oag_formats::wad::ps2_strip_build_prefix(name).to_string(),
            cell,
            thumb,
        })
    }
}

/// `rgba` as `side` x `side`, each pixel the mean of what it covers.
fn shrink(rgba: &[u8], width: usize, height: usize, side: usize) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return None;
    }
    let span = |i: usize, of: usize| {
        let from = i * of / side;
        from..((i + 1) * of).div_ceil(side).clamp(from + 1, of)
    };
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0u32; 4];
            let mut count = 0;
            for sy in span(y, height) {
                for sx in span(x, width) {
                    let at = (sy * width + sx) * 4;
                    for (s, &c) in sum.iter_mut().zip(&rgba[at..at + 4]) {
                        *s += u32::from(c);
                    }
                    count += 1;
                }
            }
            out.extend(sum.map(|s| (s / count) as u8));
        }
    }
    Some(out)
}

/// How unlike two thumbs are: the root mean square colour distance, less what their patterns
/// share. Lower is nearer.
fn unlikeness(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
    let (a, b) = (a.as_flattened(), b.as_flattened());
    let n = a.len().max(1) as f32;
    let mean = |v: &[f32]| v.iter().sum::<f32>() / n;
    let (ma, mb) = (mean(a), mean(b));
    let (mut square, mut ab, mut aa, mut bb) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        square += (x - y).powi(2);
        ab += (x - ma) * (y - mb);
        aa += (x - ma).powi(2);
        bb += (y - mb).powi(2);
    }
    let correlation = if aa > 0.0 && bb > 0.0 {
        ab / (aa * bb).sqrt()
    } else {
        0.0
    };
    (square / n).sqrt() - PATTERN_WEIGHT * correlation
}

/// A path's file name without its extension.
fn stem(path: &str) -> String {
    let path = bare_path(path);
    let file = path.rsplit('/').next().unwrap_or(&path);
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_string()
}

/// What the parts of `stem` that `other` has are worth: the best one, by its length and by how
/// few of `all` have it.
fn shared_name(stem: &str, other: &str, all: &[String]) -> f32 {
    let mut best = 0.0f32;
    for from in stem.char_indices().map(|(at, _)| at) {
        // A longer part from here is in no more names, so the longest is the best from here.
        let longest = (from + NAME_PART.start()..=stem.len())
            .filter_map(|to| stem.get(from..to))
            .take_while(|part| other.contains(part))
            .last();
        let Some(part) = longest else { continue };
        let having = all.iter().filter(|name| name.contains(part)).count().max(1) as f32;
        let whole = (part.len() as f32 / *NAME_PART.end() as f32).min(1.0);
        best = best.max(NAME_WEIGHT * whole / having.sqrt());
    }
    best
}

/// The `NEAREST` of `from` to `to`, nearest first, one per asset path.
fn nearest<'a>(to: &Small, from: &'a [Small]) -> Vec<&'a Small> {
    let stems: Vec<String> = from.iter().map(|c| stem(&c.name)).collect();
    let mut each = stems.clone();
    each.sort_unstable();
    each.dedup();
    let name = stem(&to.name);
    let mut ranked: Vec<(f32, &Small)> = from
        .iter()
        .zip(&stems)
        .map(|(c, other)| {
            let score = unlikeness(&to.thumb, &c.thumb) - shared_name(&name, other, &each);
            (score, c)
        })
        .collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut seen = std::collections::BTreeSet::new();
    ranked
        .into_iter()
        .filter(|(_, c)| seen.insert(bare_path(&c.name)))
        .map(|(_, c)| c)
        .take(NEAREST)
        .collect()
}

/// What [`suggest`] wrote.
#[derive(Debug, Default)]
pub struct Suggested {
    /// The asset path of each picture the other disc does not have, in row order.
    pub missing: Vec<String>,
    /// For each of those, its candidates' asset paths, nearest first.
    pub candidates: Vec<Vec<String>>,
    /// What could not be read, in words.
    pub notes: Vec<String>,
}

/// Looks up every host reference of `art` on the disc of `other`, and for each it does not
/// find writes the nearest pictures of `circuits`, the disc's, to
/// `out`: `suggestions.toml`, the `also` lists to choose from, and `suggestions.png`, one row
/// each with the original of `home`'s disc first.
///
/// # Errors
///
/// A file that will not write.
pub fn suggest(
    art: &Art,
    home: &mut Archives,
    other: &mut Archives,
    circuits: &[String],
    out: &Path,
) -> anyhow::Result<Suggested> {
    let mut done = Suggested::default();
    let mut originals = Vec::new();
    let mut there = Hosts::new(art);
    let mut here = Hosts::new(art);
    for (i, source) in art.textures.iter().enumerate() {
        let TextureSource::Host { entry, name, also } = source else {
            continue;
        };
        let label = format!("art texture {i}");
        let place = (entry.as_str(), name.as_str());
        if there
            .picture(other, &label, place, also, &mut Vec::new())
            .is_some()
        {
            continue;
        }
        let original = here
            .picture(home, &label, place, also, &mut done.notes)
            .and_then(|t| Small::new(entry, name, &t));
        if let Some(original) = original {
            originals.push((i, original));
        }
    }
    drop((there, here));
    let mut pictures = Vec::new();
    if !originals.is_empty() {
        for entry in circuits {
            if let Err(e) = read_pictures(other, entry, &mut pictures) {
                done.notes.push(format!("{entry} does not read ({e})"));
            }
        }
    }
    let mut text = String::from(
        "# Pictures the other disc does not have, with the nearest ones it has. Row n of\n\
         # suggestions.png shows the original and then the candidates in this order. Keep the\n\
         # one that fits in each `also` list and put the line in the track file.\n",
    );
    let mut rows = Vec::new();
    for (row, (i, original)) in originals.iter().enumerate() {
        let near = nearest(original, &pictures);
        write!(
            text,
            "\n# row {}: art texture {i}\nhost = {{ entry = {}, name = {}, also = [\n",
            row + 1,
            quoted(&original.entry),
            quoted(&original.name)
        )?;
        for c in &near {
            writeln!(
                text,
                "    {{ entry = {}, name = {} }},",
                quoted(&c.entry),
                quoted(&c.name)
            )?;
        }
        text.push_str("] }\n");
        done.missing.push(original.name.clone());
        done.candidates
            .push(near.iter().map(|c| c.name.clone()).collect());
        rows.push(
            std::iter::once(original)
                .chain(near)
                .map(|p| p.cell.as_slice())
                .collect::<Vec<_>>(),
        );
    }
    if !rows.is_empty() {
        std::fs::create_dir_all(out)?;
        std::fs::write(out.join("suggestions.toml"), text)?;
        let (width, height, rgba) = sheet(&rows);
        write_png(
            &out.join("suggestions.png"),
            width as u32,
            height as u32,
            &rgba,
        )?;
    }
    Ok(done)
}

/// Every decodable picture of the circuit `entry`, small.
fn read_pictures(
    archives: &mut Archives,
    entry: &str,
    pictures: &mut Vec<Small>,
) -> anyhow::Result<()> {
    let mut table = host_table(archives, entry)?;
    let names = table.listed(archives)?.to_vec();
    for (at, name) in names.iter().enumerate() {
        let Some(name) = name else { continue };
        let small = table
            .texture(archives, at)
            .and_then(|t| Small::new(entry, name, &t));
        pictures.extend(small);
    }
    Ok(())
}

/// A path as a TOML string. An asset path holds no control character ([`Small`]'s come off a
/// circuit's name table), so the backslash and the quote are all there is to escape.
fn quoted(path: &str) -> String {
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The rows of cells as one picture on grey.
fn sheet(rows: &[Vec<&[u8]>]) -> (usize, usize, Vec<u8>) {
    let pitch = CELL + GAP;
    let (width, height) = (pitch * (1 + NEAREST), pitch * rows.len());
    let mut rgba = [96, 96, 96, 255].repeat(width * height);
    for (y, row) in rows.iter().enumerate() {
        for (x, cell) in row.iter().enumerate() {
            for (line, pixels) in cell.as_chunks::<{ CELL * 4 }>().0.iter().enumerate() {
                let at = ((y * pitch + line) * width + x * pitch) * 4;
                rgba[at..at + pixels.len()].copy_from_slice(pixels);
            }
        }
    }
    (width, height, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(name: &str, width: u32, texel: impl Fn(u32, u32) -> [u8; 4]) -> Small {
        let rgba = (0..width)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| texel(x, y))
            .collect();
        let texture = ModelTexture::rgba8(name.to_string(), width, width, rgba, None);
        Small::new("a.vex", name, &texture).expect("a picture")
    }

    #[test]
    fn the_same_pattern_at_another_size_and_tint_is_nearer_than_a_flat_fill() {
        let stripes = |by: u32, on: u8| {
            move |x: u32, _: u32| {
                let c = if (x / by).is_multiple_of(2) { on } else { 20 };
                [c, c, c, 255]
            }
        };
        let original = picture("d\\a.tga", 128, stripes(32, 200));
        let from = [
            picture("d\\flat.tga", 64, |_, _| [110, 110, 110, 255]),
            picture("d\\stripes.tga", 256, stripes(64, 160)),
            picture("e d\\stripes.tga", 256, stripes(64, 160)),
            picture("ed\\stripes.tga", 256, stripes(64, 160)),
        ];
        let near: Vec<&str> = nearest(&original, &from)
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(near, ["d\\stripes.tga", "e d\\stripes.tga", "d\\flat.tga"]);
    }

    #[test]
    fn a_shared_name_outranks_a_nearer_colour() {
        let flat = |c: u8| move |_, _| [c, c, c, 255];
        let original = picture("d\\WES_HarimauBanner.tga", 32, flat(100));
        let from = [
            picture("d\\Concrete.tga", 32, flat(98)),
            picture("e\\NewHarimau1.tga", 32, flat(120)),
        ];
        assert_eq!(nearest(&original, &from)[0].name, "e\\NewHarimau1.tga");
    }

    #[test]
    fn a_path_is_written_as_the_track_file_reads_it() {
        assert_eq!(quoted("Data\\a.tga"), "\"Data\\\\a.tga\"");
    }
}
