//! Antialiased primitives for the prototypes: a disc, a ring, a corner and a slope, each
//! rasterised once and drawn as a tinted sprite at any size. Everything both screens draw is
//! these and [`Draw::Fill`], so lettering can stretch without its curves going rough.

use oag_hud::sprite::{DecodedImage, Placed, Sheet};
use oag_hud::svg::VectorIcon;
use oag_ui::frontend::{Align, Draw};

pub type Rgba = [f32; 4];
pub type Rect = [f32; 4];

/// The raster sizes a primitive is kept at. The sheet has no mip levels, so a draw takes the
/// smallest that is not magnified on a 1080p screen.
const SIZES: [u32; 5] = [16, 40, 96, 224, 512];
/// Texels of margin around a primitive, so a sample at its edge never reaches a neighbour.
const PAD: u32 = 2;
/// The pixels of a grid unit [`SIZES`] is chosen for.
const PIXELS: f32 = 4.0;
/// The advance of the built-in font's characters at scale 1.
const CHAR: f32 = 6.0;
/// The scale small matter is set at: a whole number of pixels per dot at 800 and 1080 rows.
pub const SMALL: f32 = 0.75;

/// Which corner of a rectangle a corner or slope sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl Corner {
    fn right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight)
    }

    fn bottom(self) -> bool {
        matches!(self, Self::BottomRight | Self::BottomLeft)
    }
}

/// The sheet entries: every primitive at every size.
#[must_use]
pub fn artwork() -> Vec<DecodedImage> {
    let mut out = Vec::new();
    for size in SIZES {
        let side = size + 2 * PAD;
        let (c, r) = (side as f32 / 2.0, size as f32 / 2.0);
        let ring = r * RING;
        let shapes = [
            ("disc", format!("<circle cx='{c}' cy='{c}' r='{r}'/>")),
            (
                "ring",
                format!(
                    "<circle cx='{c}' cy='{c}' r='{}' fill='none' stroke='#fff' stroke-width='{ring}'/>",
                    r - ring / 2.0
                ),
            ),
            (
                "hole",
                format!(
                    "<path fill-rule='evenodd' d='M0 0H{side}V{side}H0Z M{} {c}a{r} {r} 0 1 0 {size} 0a{r} {r} 0 1 0 -{size} 0Z'/>",
                    c - r
                ),
            ),
            ("slope", format!("<path d='M0 0H{side}L0 {side}Z'/>")),
        ];
        for (name, body) in shapes {
            let svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{side}' height='{side}' fill='#fff'>{body}</svg>"
            );
            out.extend(raster(key(name, size), &svg, side, side));
        }
    }
    out
}

/// A ring's stroke, as a share of its radius.
const RING: f32 = 0.34;

fn key(name: &str, size: u32) -> String {
    format!("proto:{name}:{size}")
}

/// One white shape, for a tint to colour.
pub(super) fn raster(src: String, svg: &str, width: u32, height: u32) -> Option<DecodedImage> {
    let mut image = raster_color(src, svg, width, height)?;
    // White under the clear texels too: the sampler blends across an edge.
    for texel in image.rgba.as_chunks_mut::<4>().0 {
        texel[..3].fill(255);
    }
    Some(image)
}

/// A drawing in its own colours.
pub(super) fn raster_color(
    src: String,
    svg: &str,
    width: u32,
    height: u32,
) -> Option<DecodedImage> {
    let rgba = VectorIcon::parse(src.clone(), svg.as_bytes())
        .inspect_err(|e| log::warn!("launcher prototype art {src}: {e}"))
        .ok()?
        .rasterise(width, height)?;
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
    pub out: Vec<Draw>,
}

impl<'a> Ink<'a> {
    pub fn new(sheet: &'a Sheet) -> Self {
        Self {
            sheet,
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
        let pixels = size * PIXELS;
        let texels = SIZES
            .into_iter()
            .find(|&s| s as f32 >= pixels)
            .unwrap_or(SIZES[SIZES.len() - 1]);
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

    pub fn disc(&mut self, centre: [f32; 2], radius: f32, color: Rgba) {
        self.whole("disc", centre, radius, color);
    }

    pub fn ring(&mut self, centre: [f32; 2], radius: f32, color: Rgba) {
        self.whole("ring", centre, radius, color);
    }

    /// What a rounded corner takes away: `color` over the corner of `rect` outside the ellipse
    /// `radii`. Draw it in the colour behind a block to round the block.
    pub fn round(&mut self, rect: Rect, corner: Corner, radii: [f32; 2], color: Rgba) {
        let Some((placed, size)) = self.primitive("hole", radii[0].max(radii[1]) * 2.0) else {
            return;
        };
        let half = size / 2.0;
        let start = |far: bool| PAD as f32 + if far { half } else { 0.0 };
        self.corner_sprite(
            rect,
            corner,
            radii,
            [
                placed.x as f32 + start(corner.right()),
                placed.y as f32 + start(corner.bottom()),
                half,
                half,
            ],
            color,
        );
    }

    /// A right triangle filling the corner of `rect`, `size` along each side.
    pub fn slope(&mut self, rect: Rect, corner: Corner, size: [f32; 2], color: Rgba) {
        let Some((placed, texels)) = self.primitive("slope", size[0].max(size[1])) else {
            return;
        };
        let (left, top) = (placed.x as f32 + PAD as f32, placed.y as f32 + PAD as f32);
        let (u, w) = if corner.right() {
            (left + texels, -texels)
        } else {
            (left, texels)
        };
        let (v, h) = if corner.bottom() {
            (top + texels, -texels)
        } else {
            (top, texels)
        };
        self.corner_sprite(rect, corner, size, [u, v, w, h], color);
    }

    fn corner_sprite(
        &mut self,
        [x, y, w, h]: Rect,
        corner: Corner,
        [cw, ch]: [f32; 2],
        uv: Rect,
        color: Rgba,
    ) {
        let left = if corner.right() { x + w - cw } else { x };
        let top = if corner.bottom() { y + h - ch } else { y };
        self.out.push(Draw::Sprite {
            rect: [left, top, cw, ch],
            uv,
            color,
        });
    }

    /// A block with its top left corner cut off, `cut` along each side.
    pub fn tag(&mut self, [x, y, w, h]: Rect, cut: f32, color: Rgba) {
        self.fill([x + cut, y, w - cut, cut], color);
        self.fill([x, y + cut, w, h - cut], color);
        self.slope([x, y, cut, cut], Corner::BottomRight, [cut; 2], color);
    }

    /// `rect` with its corners rounded by `radii` (in [`Corner::ALL`]'s order), filled with
    /// `color`, or with the part `uv` of the sheet tinted by it. Cut into rows, each with a soft
    /// end, so what is behind shows in the corners.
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
            let up = (radius - depth).max(0.0);
            radius - (radius * radius - up * up).max(0.0).sqrt()
        };
        let [tl, tr, br, bl] = radii;
        let (upper, lower) = (tl.max(tr), bl.max(br));
        let mut rows = |from: f32, to: f32| {
            let count = ((to - from) * PIXELS).ceil() as usize;
            let high = (to - from) / count.max(1) as f32;
            // A side between its top corner and its bottom one: where ink starts, and is full.
            let side = |top: f32, bottom: f32, a: f32, b: f32| {
                let at = |depth: f32| inset(top, depth).max(inset(bottom, h - depth));
                let (one, other) = (at(a), at(b));
                match (one.min(other), one.max(other)) {
                    (_, full) if full <= 0.0 => (0.0, 0.0),
                    // At least a pixel to soften the edge over.
                    (start, full) => (start, full.max(start + 1.0 / PIXELS)),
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
            let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx.hypot(dy);
            if length < 0.01 {
                continue;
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
        for &point in points {
            self.disc(point, width / 2.0, color);
        }
    }

    /// A line of the built-in font.
    pub fn text(&mut self, at: [f32; 2], scale: f32, align: Align, color: Rgba, body: &str) {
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
        self.text(at, SMALL, align, color, &fit(body, SMALL, width));
    }
}

/// All of `placed`.
#[must_use]
pub fn whole_uv(placed: Placed) -> Rect {
    placed.sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32])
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

/// `color` from its 0xRRGGBB code. The renderer takes display values, so nothing is converted.
#[must_use]
pub const fn rgb(code: u32) -> Rgba {
    [
        ((code >> 16) & 0xff) as f32 / 255.0,
        ((code >> 8) & 0xff) as f32 / 255.0,
        (code & 0xff) as f32 / 255.0,
        1.0,
    ]
}
