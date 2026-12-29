//! Antialiased primitives for the cards: a disc, a ring and a slope, each rasterised once and
//! drawn as a tinted sprite at any size.

use oag_hud::sprite::{DecodedImage, Placed, Sheet};
use oag_ui::frontend::{Align, Draw};

use super::super::baked;
use super::super::icons::{self, PAD, SIZES, key};

pub use super::super::theme::Rgba;
use super::super::theme::Theme;

pub type Rect = [f32; 4];

/// The advance of the built-in font's characters at scale 1.
pub const CHAR: f32 = 6.0;
/// The scale small matter is set at: a whole number of pixels per dot at 800 and 1080 rows.
pub const SMALL: f32 = 0.75;

/// `scale` as the face is set at on a screen of `pixels` pixels a grid unit: under two, on a
/// whole number of pixels a dot, so that no column of a glyph is lost between two pixels.
#[must_use]
pub fn dot(scale: f32, pixels: f32) -> f32 {
    if pixels < 2.0 {
        (scale * pixels).round().max(1.0) / pixels
    } else {
        scale
    }
}

/// The sheet entries: every primitive at every size.
#[must_use]
pub fn artwork(pixels: f32) -> Vec<DecodedImage> {
    icons::primitives(pixels)
        .into_iter()
        .filter_map(|(key, side, svg)| raster(key, &svg, side, side))
        .collect()
}

pub(super) fn raster(src: String, svg: &str, width: u32, height: u32) -> Option<DecodedImage> {
    let mut rgba = baked::draw(&src, svg, width, height)?;
    // White under the clear texels too: the sampler blends across an edge.
    for texel in rgba.as_chunks_mut::<4>().0 {
        texel[..3].fill(255);
    }
    Some(DecodedImage {
        src,
        width,
        height,
        rgba,
        quad_extent: None,
        quad_centre: None,
        blend: None,
    })
}

/// A draw list being built, with the sheet its sprites come from.
pub struct Ink<'a> {
    pub sheet: &'a Sheet,
    /// Screen pixels a grid unit covers.
    pub pixels: f32,
    pub theme: Theme,
    pub out: Vec<Draw>,
}

impl<'a> Ink<'a> {
    pub fn new(sheet: &'a Sheet, pixels: f32, theme: Theme) -> Self {
        Self {
            sheet,
            pixels,
            theme,
            out: Vec::new(),
        }
    }

    pub fn fill(&mut self, rect: Rect, color: Rgba) {
        if rect[2] > 0.0 && rect[3] > 0.0 {
            self.out.push(Draw::Fill { rect, color });
        }
    }

    /// The entry for `name` drawn `size` units across, and its size in texels.
    fn primitive(&self, name: &str, size: f32) -> Option<(Placed, f32)> {
        let sizes = SIZES.map(|s| super::sized(s, self.pixels));
        let wanted = size * self.pixels;
        let texels = sizes
            .into_iter()
            .find(|&s| s as f32 >= wanted)
            .unwrap_or(sizes[sizes.len() - 1]);
        Some((self.sheet.get(&key(name, texels))?, texels as f32))
    }

    fn whole(&mut self, name: &str, centre: [f32; 2], radius: f32, color: Rgba) {
        let Some((placed, size)) = self.primitive(name, radius * 2.0) else {
            return;
        };
        let half = radius * (size + 2.0 * PAD as f32) / size;
        self.out.push(Draw::Sprite {
            rect: [centre[0] - half, centre[1] - half, half * 2.0, half * 2.0],
            uv: whole_uv(placed),
            color,
        });
    }

    /// Whether the sheet has the shapes yet.
    pub fn has_shapes(&self) -> bool {
        self.primitive("disc", 1.0).is_some()
    }

    pub fn disc(&mut self, centre: [f32; 2], radius: f32, color: Rgba) {
        self.whole("disc", centre, radius, color);
    }

    pub fn ring(&mut self, centre: [f32; 2], radius: f32, color: Rgba) {
        self.whole("ring", centre, radius, color);
    }

    /// A block with its top left corner cut off, `cut` along each side.
    pub fn tag(&mut self, [x, y, w, h]: Rect, cut: f32, color: Rgba) {
        let Some((placed, texels)) = self.primitive("slope", cut) else {
            self.fill([x, y, w, h], color);
            return;
        };
        self.fill([x + cut, y, w - cut, cut], color);
        self.fill([x, y + cut, w, h - cut], color);
        // The triangle fills the top left of its square: turned over, the bottom right.
        let (left, top) = (placed.x as f32 + PAD as f32, placed.y as f32 + PAD as f32);
        self.out.push(Draw::Sprite {
            rect: [x, y, cut, cut],
            uv: [left + texels, top + texels, -texels, -texels],
            color,
        });
    }

    /// The mark before the program's name.
    pub fn mark(&mut self, [x, y]: [f32; 2], color: Rgba) {
        self.tag([x, y, 5.5, 5.5], 2.0, color);
    }

    /// A button with its label.
    pub fn button(&mut self, rect: Rect, scale: f32, label: &str, focused: bool) {
        let (ground, text) = if focused {
            (self.theme.focus, self.theme.focus_text)
        } else {
            (self.theme.button, self.theme.button_text)
        };
        let [x, y, w, h] = rect;
        self.tag(rect, h * 5.0 / 14.0, ground);
        let at = [x + w / 2.0, y + (h - 8.0 * scale) / 2.0];
        self.text(at, scale, Align::Centre, text, label);
    }

    /// A note across the screen.
    pub fn band(&mut self, rect: Rect, note: &str) {
        self.tag(rect, 9.0, self.theme.focus);
        let at = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0 - 4.0];
        self.text(at, 1.0, Align::Centre, self.theme.focus_text, note);
    }

    /// A stop on the route.
    pub fn station(&mut self, at: [f32; 2], size: f32) {
        self.disc(at, 5.2 * size, self.theme.text);
        self.disc(at, 2.6 * size, self.theme.background);
    }

    /// The signal, where the focus is.
    pub fn signal(&mut self, at: [f32; 2], size: f32) {
        self.disc(at, 10.5 * size, self.theme.text);
        self.disc(at, 7.0 * size, self.theme.line);
        self.disc(at, 3.0 * size, self.theme.background);
    }

    /// `rect` with its corners `[top left, top right, bottom right, bottom left]` rounded by
    /// `radii`, or cut off straight by a negative one, filled with `color`, or with the part `uv`
    /// of the sheet tinted by it. Drawn in rows, each with a soft end, so what is behind shows in
    /// the corners.
    pub fn rounded(&mut self, rect: Rect, radii: [f32; 4], uv: Option<Rect>, color: Rgba) {
        let [x, y, w, h] = rect;
        let clear = [color[0], color[1], color[2], 0.0];
        let mut piece = |[px, py, pw, ph]: Rect, left: Rgba, right: Rgba| {
            if pw <= 0.0 || ph <= 0.0 {
                return;
            }
            let rect = [px, py, pw, ph];
            self.out.push(match uv {
                Some([u, v, uw, vh]) => Draw::GradientSprite {
                    rect,
                    uv: [
                        u + (px - x) / w * uw,
                        v + (py - y) / h * vh,
                        pw / w * uw,
                        ph / h * vh,
                    ],
                    left,
                    right,
                },
                None => Draw::GradientFill { rect, left, right },
            });
        };
        // How far a corner of `radius` stands in `depth` from its edge.
        let inset = |radius: f32, depth: f32| {
            if radius < 0.0 {
                return (-radius - depth).max(0.0);
            }
            let up = (radius - depth).max(0.0);
            radius - (radius * radius - up * up).max(0.0).sqrt()
        };
        let [tl, tr, br, bl] = radii;
        let (upper, lower) = (tl.abs().max(tr.abs()), bl.abs().max(br.abs()));
        let mut rows = |from: f32, to: f32| {
            let count = ((to - from) * self.pixels).ceil() as usize;
            let high = (to - from) / count.max(1) as f32;
            // A side between its top corner and its bottom one: where ink starts, and is full.
            let side = |top: f32, bottom: f32, a: f32, b: f32| {
                let at = |depth: f32| inset(top, depth).max(inset(bottom, h - depth));
                let (one, other) = (at(a), at(b));
                match (one.min(other), one.max(other)) {
                    (_, full) if full <= 0.0 => (0.0, 0.0),
                    // At least a pixel to soften the edge over.
                    (start, full) => (start, full.max(start + 1.0 / self.pixels)),
                }
            };
            for row in 0..count {
                let a = from + row as f32 * high;
                let ((l0, l1), (r0, r1)) = (side(tl, bl, a, a + high), side(tr, br, a, a + high));
                piece([x + l0, y + a, l1 - l0, high], clear, color);
                piece([x + l1, y + a, w - l1 - r1, high], color, color);
                piece([x + w - r1, y + a, r1 - r0, high], color, clear);
            }
        };
        if upper + lower >= h {
            rows(0.0, h);
        } else {
            rows(0.0, upper);
            rows(h - lower, h);
            piece([x, y + upper, w, h - upper - lower], color, color);
        }
    }

    /// A thick line through `points` with round joints.
    pub fn line(&mut self, points: &[[f32; 2]], width: f32, color: Rgba) {
        for pair in points.windows(2) {
            self.segment([pair[0], pair[1]], width, color);
        }
        for &point in points {
            self.disc(point, width / 2.0, color);
        }
    }

    /// One stretch of [`Self::line`], its ends cut square.
    pub fn segment(&mut self, [[ax, ay], [bx, by]]: [[f32; 2]; 2], width: f32, color: Rgba) {
        let (dx, dy) = (bx - ax, by - ay);
        let length = dx.hypot(dy);
        if length < 0.01 {
            return;
        }
        if dy.abs() < 0.01 || dx.abs() < 0.01 {
            let r = width / 2.0;
            self.fill(
                if dy.abs() < 0.01 {
                    [ax.min(bx), ay - r, length, width]
                } else {
                    [ax - r, ay.min(by), width, length]
                },
                color,
            );
        } else if let Some((placed, size)) = self.primitive("disc", width) {
            // The disc's middle column, stretched along the segment: its two ends of alpha
            // are the line's smooth edges.
            let high = width * (size + 2.0 * PAD as f32) / size;
            let middle = placed.x as f32 + placed.width as f32 / 2.0;
            self.out.push(Draw::RotatedSprite {
                rect: [
                    (ax + bx - length) / 2.0,
                    (ay + by - high) / 2.0,
                    length,
                    high,
                ],
                uv: [middle - 0.5, placed.y as f32, 1.0, placed.height as f32],
                color,
                rotation: dy.atan2(dx),
            });
        }
    }

    /// A line of the built-in font.
    pub fn text(&mut self, at: [f32; 2], scale: f32, align: Align, color: Rgba, body: &str) {
        let scale = dot(scale, self.pixels);
        self.out.push(Draw::Text {
            x: at[0],
            y: at[1],
            scale,
            color,
            border: None,
            align,
            text: body.to_string(),
            wrap_width: None,
        });
    }

    /// [`Self::text`] at [`SMALL`], cut to `width`.
    pub fn small(&mut self, at: [f32; 2], align: Align, color: Rgba, body: &str, width: f32) {
        let scale = dot(SMALL, self.pixels);
        self.text(at, scale, align, color, &fit(body, scale, width));
    }
}

/// All of `placed`.
#[must_use]
pub fn whole_uv(placed: Placed) -> Rect {
    placed.sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32])
}

/// The part of the sheet entry that fills `rect` without stretching (centre crop): the `uv` of a
/// [`Draw::Sprite`] drawn at `rect`.
#[must_use]
pub fn cover_uv(placed: Placed, rect: [f32; 4]) -> [f32; 4] {
    let (pw, ph) = (placed.width as f32, placed.height as f32);
    let aspect = rect[2] / rect[3];
    let (w, h) = if pw / ph > aspect {
        (ph * aspect, ph)
    } else {
        (pw, pw / aspect)
    };
    // Half a texel in from each side, so no sample reaches the sheet's gutter.
    [
        placed.x as f32 + (pw - w) / 2.0 + 0.5,
        placed.y as f32 + (ph - h) / 2.0 + 0.5,
        w - 1.0,
        h - 1.0,
    ]
}

/// How wide the built-in font sets `text`.
#[must_use]
pub fn text_width(text: &str, scale: f32) -> f32 {
    text.chars().count() as f32 * CHAR * scale
}

/// `text` cut to `width`, with dots where something is missing.
#[must_use]
pub fn fit(text: &str, scale: f32, width: f32) -> String {
    let most = (width / (CHAR * scale) + 0.01).max(0.0) as usize;
    if text.chars().count() <= most {
        return text.to_string();
    }
    let kept: String = text.chars().take(most.saturating_sub(2)).collect();
    format!("{}..", kept.trim_end())
}

/// Slows to a stop: 0 to 1 over `length` seconds.
#[must_use]
pub fn ease(seconds: f32, length: f32) -> f32 {
    let left = 1.0 - (seconds / length).clamp(0.0, 1.0);
    1.0 - left * left * left
}

#[must_use]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
