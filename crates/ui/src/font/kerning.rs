//! A face's kerning pairs: where they are read into an [`Atlas`] and the extent a string measures with them.

use std::collections::BTreeMap;

use oag_texture::fnt;

use super::Atlas;

/// A face's kerning pairs keyed by `(previous, glyph)`, as characters.
pub(super) fn pairs(font: &fnt::Font) -> BTreeMap<(char, char), f32> {
    font.kerning
        .iter()
        .filter_map(|kern| {
            Some((
                (
                    char::from_u32(u32::from(kern.previous))?,
                    char::from_u32(u32::from(kern.codepoint))?,
                ),
                f32::from(kern.amount),
            ))
        })
        .collect()
}

/// [`super::ink_width`] with the face's kerning pairs and no snapping: the extent the 2048 HUD's text
/// builder lays a string out by (`docs/ghidra/functions/vita-2048-eu-v104/hud-text-quads.md`).
#[must_use]
pub fn kerned_ink_width(atlas: &Atlas, text: &str, scale: f32) -> f32 {
    let unit = scale * atlas.texel_scale;
    let mut previous: Option<char> = None;
    let mut pen = 0.0;
    let mut end = 0.0;
    for ch in text.chars() {
        let Some(cell) = atlas.cell(ch) else {
            continue;
        };
        pen = match previous {
            None => -cell.bearing * unit,
            Some(before) => pen + atlas.kern(before, ch) * unit,
        };
        end = (cell.bearing + cell.ink) * unit + pen;
        pen += cell.advance * unit;
        previous = Some(ch);
    }
    end
}
