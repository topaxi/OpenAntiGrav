//! The orange callout plate with a pointer (`0x8105d52a`): the count on `Home`'s Team tile and
//! the campaign map's "unlocked a new ship" line.
//!
//! Evidence page: `docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`, "The
//! campaign map's ship button".
//!
//! The pointer is a right triangle 18 across and 18 tall whose apex is the anchor; the plate is
//! twice (half the measured text, clamped to `23 ..= 150`, plus 10) wide and the text's height
//! plus 14 tall, with the text wrapped at 300 in 20-unit lines.
//!
//! **Chosen, not measured:** this front end has no glyph advances, so the text is sized by
//! character count at [`ADVANCE`] units a character.

use super::*;

/// The pointer's two sides.
const POINTER: f32 = 18.0;
/// The line height `0x8105d52a` asks for, and the wrap width (`300 + 0` extra).
const LINE: f32 = 20.0;
const WRAP: f32 = 300.0;
/// Units a `NEOSANS_BOLD` character takes at scale 1, off the original's wrapped line.
const ADVANCE: f32 = 11.0;
/// The half-width clamp.
const HALF: (f32, f32) = (23.0, 150.0);

/// Which side of the anchor the plate stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Plate {
    /// Shape 0: below, from the anchor rightwards, text left-aligned.
    Below,
    /// Shape 4: above, centred on the anchor, text centred.
    Above,
}

/// Lines `text` takes when words are wrapped at [`WRAP`].
fn lines(text: &str) -> usize {
    let (mut count, mut used) = (1, 0.0);
    for word in text.split_whitespace() {
        let width = word.chars().count() as f32 * ADVANCE;
        if used > 0.0 && used + ADVANCE + width > WRAP {
            count += 1;
            used = width;
        } else {
            used += if used > 0.0 { ADVANCE } else { 0.0 } + width;
        }
    }
    count
}

impl Frontend {
    /// Draws a callout anchored at `tip` in the 960 by 544 frame, scaled by `scale`.
    pub(super) fn draw_callout(
        &self,
        tip: [f32; 2],
        plate: Plate,
        text: String,
        scale: (f32, f32),
        out: &mut Vec<Draw>,
    ) {
        let orange = self.global_colour("Orange2048");
        let half = (text.chars().count() as f32 * ADVANCE * 0.5).clamp(HALF.0, HALF.1) + 10.0;
        let tall = lines(&text) as f32 * LINE + 14.0;
        let [x, y] = tip;
        let (left, top) = match plate {
            Plate::Below => (x, y + POINTER),
            Plate::Above => (x - half, y - POINTER - tall),
        };
        let fill = |rect: [f32; 4]| Draw::Fill {
            rect: [
                rect[0] * scale.0,
                rect[1] * scale.1,
                rect[2] * scale.0,
                rect[3] * scale.1,
            ],
            color: orange,
        };
        out.push(fill([left, top, half * 2.0, tall]));
        // The pointer's rows: widening towards the plate from the apex.
        for row in 0..POINTER as usize {
            let row = row as f32;
            let (at, width) = match plate {
                Plate::Below => (y + row, row),
                Plate::Above => (y - POINTER + row, POINTER - row),
            };
            out.push(fill([x, at, width, 1.0]));
        }
        let (at, align) = match plate {
            Plate::Below => ([x + 10.0, y + 22.0], Align::Left),
            Plate::Above => ([x, top + 4.0], Align::Centre),
        };
        out.push(Draw::Text {
            x: at[0] * scale.0,
            y: at[1] * scale.1,
            scale: self.face_scale("NEOSANS_BOLD") * scale.1,
            color: self.global_colour("White2048"),
            border: None,
            align,
            text,
            wrap_width: Some(WRAP * scale.0),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn the_unlock_line_wraps_to_two_and_a_count_to_one() {
        assert_eq!(lines("YOU HAVE UNLOCKED A NEW SHIP"), 2);
        assert_eq!(lines("1"), 1);
    }
}
