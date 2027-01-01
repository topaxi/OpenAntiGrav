//! The picture of the secondary screen in column-major bottom-up RGB565 order, and what draws on it.

use std::sync::Arc;

use oag_ui::font::Atlas;

use super::{HEIGHT, Rgba, WIDTH};

/// A cut out of a disc's sheet of pictures: RGBA, row by row.
#[derive(Debug, Clone)]
pub struct Art {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// A face and the size it is written in; without a face the engine's own small letters.
#[derive(Debug, Clone)]
pub struct Type {
    pub face: Option<Arc<Atlas>>,
    pub scale: f32,
    /// Where a capital begins and ends in a line of `face`, in its pixels.
    pub capital: [f32; 2],
}

impl Type {
    /// This, made smaller where `text` would be wider than `room`.
    #[must_use]
    pub fn within(&self, room: f32, text: &str) -> Self {
        let scale = self.scale * (room / self.width(text).max(1.0)).min(1.0);
        Self {
            scale,
            ..self.clone()
        }
    }

    /// The engine's own small letters, `scale` pixels a dot.
    #[must_use]
    pub fn built_in(scale: f32) -> Self {
        Self {
            face: None,
            scale,
            capital: [0.0, 7.0],
        }
    }

    #[must_use]
    pub fn of(face: Atlas, scale: f32) -> Option<Self> {
        let cell = face.cell('H')?;
        let inked = |row: &u32| {
            let start = (cell.y + row) * face.width + cell.x;
            let across = start as usize..(start + cell.width) as usize;
            face.coverage[across].iter().any(|&ink| ink > 127)
        };
        let top = (0..cell.height).find(inked)?;
        let last = (top..cell.height).rfind(inked)?;
        Some(Self {
            capital: [top as f32, (last + 1) as f32],
            face: Some(Arc::new(face)),
            scale,
        })
    }

    fn pixels(&self) -> f32 {
        self.scale * self.face.as_ref().map_or(1.0, |face| face.texel_scale)
    }

    /// How high a capital is.
    #[must_use]
    pub fn height(&self) -> f32 {
        (self.capital[1] - self.capital[0]) * self.pixels()
    }

    /// How wide `text` is.
    #[must_use]
    pub fn width(&self, text: &str) -> f32 {
        let Some(face) = &self.face else {
            return text.chars().count() as f32 * 6.0 * self.scale;
        };
        let scale = self.pixels();
        let advance = |letter| face.cell(letter).map_or(0.0, |cell| cell.advance);
        text.chars().map(advance).sum::<f32>() * scale
    }
}

/// A picture in column-major bottom-up RGB565 order.
#[derive(Debug, Clone)]
pub(super) struct Sheet(pub Vec<u16>);

pub(super) fn at(x: usize, y: usize) -> usize {
    x * HEIGHT + (HEIGHT - 1 - y)
}

pub(super) fn packed(colour: Rgba) -> u16 {
    let part = |value: f32, most: f32| (value * most + 0.5) as u16;
    part(colour[0], 31.0) << 11 | part(colour[1], 63.0) << 5 | part(colour[2], 31.0)
}

/// `over` on `under`, `share` of 32.
fn mixed(under: u16, over: u16, share: u32) -> u16 {
    // Green apart from red and blue, so that one product takes both.
    let spread = |pixel: u16| (u32::from(pixel) | u32::from(pixel) << 16) & 0x07e0_f81f;
    let (under, over) = (spread(under), spread(over));
    let sum = (under * (32 - share) + over * share) >> 5 & 0x07e0_f81f;
    (sum | sum >> 16) as u16
}

impl Sheet {
    pub fn dot(&mut self, [x, y]: [f32; 2], radius: f32, colour: Rgba) {
        self.stroke([x, y], [x, y], radius * 2.0, colour);
    }

    /// A line with round ends, its rim smoothed.
    pub fn stroke(&mut self, from: [f32; 2], to: [f32; 2], width: f32, colour: Rgba) {
        let colour = packed(colour);
        let reach = width * 0.5 + 0.5;
        let along = [to[0] - from[0], to[1] - from[1]];
        let length = (along[0] * along[0] + along[1] * along[1]).max(1e-6);
        let span = |axis: usize, end: usize| {
            let low = (from[axis].min(to[axis]) - reach).floor().max(0.0) as usize;
            let high = (from[axis].max(to[axis]) + reach).ceil().max(0.0) as usize;
            low..high.min(end)
        };
        for x in span(0, WIDTH) {
            for y in span(1, HEIGHT) {
                let off = [x as f32 + 0.5 - from[0], y as f32 + 0.5 - from[1]];
                let t = ((off[0] * along[0] + off[1] * along[1]) / length).clamp(0.0, 1.0);
                let [dx, dy] = [off[0] - along[0] * t, off[1] - along[1] * t];
                let inside = (reach - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                let pixel = &mut self.0[at(x, y)];
                *pixel = mixed(*pixel, colour, (inside * 32.0) as u32);
            }
        }
    }

    pub fn fill(&mut self, [x, y, w, h]: [usize; 4], colour: Rgba) {
        for x in x..(x + w).min(WIDTH) {
            let end = (y + h).min(HEIGHT);
            self.0[at(x, end - 1)..=at(x, y)].fill(packed(colour));
        }
    }

    /// `colour` over one pixel, `share` of 1 of it.
    fn tint(&mut self, x: usize, y: usize, colour: u16, share: f32) {
        if x < WIDTH && y < HEIGHT {
            let pixel = &mut self.0[at(x, y)];
            *pixel = mixed(*pixel, colour, (share.clamp(0.0, 1.0) * 32.0 + 0.5) as u32);
        }
    }

    /// A line of `width` that fades out to the right.
    pub fn fading(&mut self, [x, y]: [usize; 2], width: usize, colour: Rgba) {
        let paint = packed(colour);
        for step in 0..width {
            let share = colour[3] * (1.0 - step as f32 / width as f32);
            self.tint(x + step, y, paint, share);
        }
    }

    /// `rect` as `other` has it.
    pub fn restore(&mut self, other: &Self, [x, y, w, h]: [usize; 4]) {
        let end = (y + h).min(HEIGHT);
        for x in x..(x + w).min(WIDTH) {
            let column = at(x, end - 1)..=at(x, y);
            self.0[column.clone()].copy_from_slice(&other.0[column]);
        }
    }

    /// `art` with its corner at `x`, `y`, each colour multiplied by `colour`.
    pub fn picture(&mut self, art: &Art, [x, y]: [usize; 2], colour: Rgba) {
        self.stretched(art, [x, y], art.width, |_| colour);
    }

    /// `art` drawn `width` wide: its ends as they are, its middle column between them.
    /// `colour` multiplies each column.
    pub fn stretched(
        &mut self,
        art: &Art,
        [x, y]: [usize; 2],
        width: usize,
        colour: impl Fn(usize) -> Rgba,
    ) {
        let left = (width / 2).min(art.width / 2);
        let right = (width - left).min(art.width - left);
        for step in 0..width {
            let from = if step < left {
                step
            } else if step >= width - right {
                art.width - (width - step)
            } else {
                art.width / 2
            };
            let colour = colour(step);
            for row in 0..art.height {
                let texel = &art.rgba[(row * art.width + from) * 4..][..4];
                let part = |channel: usize| f32::from(texel[channel]) / 255.0 * colour[channel];
                let paint = packed([part(0), part(1), part(2), 1.0]);
                self.tint(x + step, y + row, paint, part(3));
            }
        }
    }

    /// `text` with the top of its capitals at `y`. Gives back where it ends.
    pub fn text(&mut self, [x, y]: [f32; 2], letters: &Type, colour: Rgba, text: &str) -> f32 {
        let Some(face) = &letters.face else {
            return self.built_in(
                [x as usize, y as usize],
                letters.scale as usize,
                colour,
                text,
            ) as f32;
        };
        let paint = packed(colour);
        let scale = letters.pixels();
        let y = (y - letters.capital[0] * scale + 0.5).floor().max(0.0);
        let mut pen = x;
        for letter in text.chars() {
            let Some(cell) = face.cell(letter) else {
                continue;
            };
            // Whole pixels for the upright strokes, which are most of these faces.
            let left = (pen + 0.5).floor().max(0.0);
            let (wide, high) = (cell.width as f32 * scale, cell.height as f32 * scale);
            for column in 0..wide.ceil() as usize {
                for row in 0..high.ceil() as usize {
                    let share = covered(face, &cell, scale, [column, row]);
                    if share > 0.0 {
                        let to = [left as usize + column, y as usize + row];
                        self.tint(to[0], to[1], paint, share * colour[3]);
                    }
                }
            }
            pen += cell.advance * scale;
        }
        pen
    }

    /// `text` in the engine's own small letters, `scale` pixels a dot. Gives back where it ends.
    fn built_in(&mut self, [x, y]: [usize; 2], scale: usize, colour: Rgba, text: &str) -> usize {
        let mut pen = x;
        for letter in text.chars() {
            let rows = oag_ui::font::built_in_rows(letter);
            for (row, bits) in rows.into_iter().enumerate() {
                for column in (0..5).filter(|column| bits >> (4 - column) & 1 == 1) {
                    let place = [pen + column * scale, y + row * scale, scale, scale];
                    self.fill(place, colour);
                }
            }
            pen += 6 * scale;
        }
        pen
    }
}

/// How much of the pixel `column`, `row` of a letter drawn at `scale` its ink covers.
fn covered(face: &Atlas, cell: &oag_ui::font::Cell, scale: f32, [column, row]: [usize; 2]) -> f32 {
    if scale == 1.0 {
        let line = (cell.y as usize + row) * face.width as usize;
        return f32::from(face.coverage[line + cell.x as usize + column]) / 255.0;
    }
    let span = |pixel: usize, most: u32| {
        let from = pixel as f32 / scale;
        (from, ((pixel + 1) as f32 / scale).min(most as f32))
    };
    let ((left, right), (top, bottom)) = (span(column, cell.width), span(row, cell.height));
    let mut sum = 0.0;
    for y in top as usize..bottom.ceil() as usize {
        let down = bottom.min((y + 1) as f32) - top.max(y as f32);
        let start = (cell.y as usize + y) * face.width as usize + cell.x as usize;
        for x in left as usize..right.ceil() as usize {
            let across = right.min((x + 1) as f32) - left.max(x as f32);
            sum += f32::from(face.coverage[start + x]) * across * down;
        }
    }
    sum / 255.0 * scale * scale
}
