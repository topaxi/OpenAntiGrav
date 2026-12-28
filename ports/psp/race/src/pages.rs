//! A list of 2D draws on the GE: the pages a screen samples, each cut into bands no higher than
//! the GE reads.

use alloc::vec::Vec;
use std::format;
use std::string::String;

use n3ds_drive::ui::Screen;
use oag_ui::font::Atlas;
use oag_ui::quads::triangles::{Texture, Vertex};
use psp::sys::{self, GuState, TexturePixelFormat};

use crate::gu;
use crate::painter::{self, Corner, Page, Picture};

/// A band of a page's rows: the GE reads no page higher than [`painter::MOST`].
pub(crate) struct Band {
    pub(crate) top: f32,
    pub(crate) page: Page,
    /// The texels `page` reads, where the band owns them: they do not move with it.
    owned: Option<Picture>,
}

impl Band {
    fn owned(top: u32, picture: Picture) -> Self {
        Self {
            top: top as f32,
            page: picture.page(),
            owned: Some(picture),
        }
    }

    /// The bytes this band holds of its own.
    pub(crate) fn bytes(&self) -> usize {
        self.owned.as_ref().map_or(0, Picture::bytes)
    }
}

/// The rows one band of a glyph page shares with the next: a glyph is far lower.
const OVERLAP: u32 = 96;

/// A glyph page in bands of equal height, each sharing [`OVERLAP`] rows with the one before.
pub(crate) fn glyph_bands(atlas: &Atlas) -> Result<Vec<Band>, String> {
    let most = painter::MOST as u32;
    let mut bands = Vec::new();
    let mut top = 0;
    loop {
        let end = atlas.height.min(top + most);
        let picture = painter::glyphs(atlas, top..end)
            .ok_or_else(|| format!("a glyph page {} wide does not fit", atlas.width))?;
        bands.push(Band::owned(top, picture));
        if end == atlas.height {
            return Ok(bands);
        }
        top += most - OVERLAP;
    }
}

/// The rows of a sheet band: a picture of its own or a few small ones, so a band's colours
/// fit one palette.
const SHEET_BAND: u32 = 256;

/// RGBA8888 `texels` as their colours and a byte a texel, or `None` past 256 colours.
fn indexed(texels: &[u8]) -> Option<(Vec<[u8; 4]>, Vec<u8>)> {
    // Colour number plus one by a hash of the colour; nought is free.
    let mut slots = [0_u16; 1024];
    let mut colours: Vec<[u8; 4]> = Vec::new();
    let mut indices = Vec::with_capacity(texels.len() / 4);
    for texel in texels.chunks_exact(4) {
        let colour = [texel[0], texel[1], texel[2], texel[3]];
        let mut slot = (u32::from_le_bytes(colour).wrapping_mul(0x9E37_79B1) >> 22) as usize;
        let index = loop {
            match usize::from(slots[slot]) {
                0 if colours.len() == 256 => return None,
                0 => {
                    colours.push(colour);
                    slots[slot] = colours.len() as u16;
                    break colours.len() - 1;
                }
                found if colours[found - 1] == colour => break found - 1,
                _ => slot = (slot + 1) % slots.len(),
            }
        };
        indices.push(index as u8);
    }
    Some((colours, indices))
}

/// The sheet copied into pages of the GE's own.
pub(crate) fn sheet_bands(sheet: &oag_hud::sprite::Sheet) -> Result<Vec<Band>, String> {
    let mut bands = Vec::new();
    for (top, end) in n3ds_drive::painter::cuts(sheet, SHEET_BAND) {
        let first = (top * sheet.width) as usize;
        let texels = &sheet.rgba[first * 4..(end * sheet.width) as usize * 4];
        let picture = match indexed(texels) {
            Some((colours, indices)) => {
                painter::picture(sheet.width, end - top, TexturePixelFormat::PsmT8, 1, |at| {
                    [indices[at], 0, 0, 0]
                })
                .map(|page| page.with_palette(&colours))
            }
            None => painter::picture(
                sheet.width,
                end - top,
                TexturePixelFormat::Psm8888,
                4,
                |at| {
                    let p = &texels[at * 4..][..4];
                    [p[0], p[1], p[2], p[3]]
                },
            ),
        }
        .ok_or_else(|| format!("a menu picture of {} rows does not fit", end - top))?;
        bands.push(Band::owned(top, picture));
    }
    Ok(bands)
}

/// A still of its own, `top` rows down where the page's draws name it, in its own palette.
pub(crate) fn card_band(top: u32, texture: &oag_texture::texture::Texture) -> Option<Band> {
    let indices = &texture.indices;
    let picture = painter::picture(
        u32::from(texture.width),
        u32::from(texture.height),
        TexturePixelFormat::PsmT8,
        1,
        |at| [indices[at], 0, 0, 0],
    )?;
    Some(Band::owned(top, picture.with_palette(&texture.palette)))
}

/// Whether the GE can read `sheet` where it lies.
pub(crate) fn fits_in_place(sheet: &oag_hud::sprite::Sheet) -> bool {
    sheet.width % 4 == 0 && sheet.width as usize <= 2 * painter::MOST
}

/// The sheet read by the GE where it lies, with no copy of it: its pixels are put into the
/// GE's blocks, so nothing else can read them afterwards. Its width is a multiple of four, so
/// that a row is one of the GE's.
///
/// # Safety
///
/// `sheet` outlives the bands and its pixels are not changed while they are drawn.
pub(crate) unsafe fn sheet_in_place(
    sheet: &mut oag_hud::sprite::Sheet,
) -> Result<Vec<Band>, String> {
    if !fits_in_place(sheet) {
        return Err(format!(
            "a sheet {} wide cannot be read in place",
            sheet.width
        ));
    }
    let row = sheet.width as usize * 4;
    let rows = sheet.height.next_multiple_of(BLOCK);
    let len = rows as usize * row;
    // Exactly: a buffer grown by doubling would keep a second sheet's worth of room.
    sheet.rgba.reserve_exact(len - sheet.rgba.len());
    sheet.rgba.resize(len, 0);
    // SAFETY: any bytes are a whole number.
    let (before, texels, _) = unsafe { sheet.rgba.align_to_mut::<u128>() };
    if !before.is_empty() {
        return Err("the sheet's pixels are not aligned for the GE".into());
    }
    crate::texels::into_blocks(texels, row / 16);
    // SAFETY: the pixels are written and are the GE's from here.
    unsafe {
        sys::sceKernelDcacheWritebackRange(sheet.rgba.as_ptr().cast(), sheet.rgba.len() as u32)
    };
    n3ds_drive::painter::cuts(sheet, painter::MOST as u32 - BLOCK)
        .into_iter()
        .map(|(top, end)| {
            // A page begins with a row of blocks.
            let top = top / BLOCK * BLOCK;
            if end - top > painter::MOST as u32 {
                return Err(format!("a picture of {} rows does not fit", end - top));
            }
            // SAFETY: inside the sheet, 16-byte aligned as its rows are of 16-byte runs.
            let page = unsafe {
                Page::in_place(
                    sheet.rgba.as_ptr().add(top as usize * row),
                    sheet.width as usize,
                )
            };
            Ok(Band {
                top: top as f32,
                page,
                owned: None,
            })
        })
        .collect()
}

/// The rows of one of the GE's blocks.
const BLOCK: u32 = 8;

/// Which of a sheet's `bands` a triangle is read from, and the row that band begins at: the
/// last one that starts above the triangle holds all of it.
pub(crate) fn band_of(bands: &[Band], triangle: &[Vertex]) -> (usize, f32) {
    let highest = triangle.iter().map(|v| v.uv[1]).fold(f32::MAX, f32::min);
    let at = bands
        .iter()
        .rposition(|band| band.top <= highest + 0.5)
        .unwrap_or(0);
    (at, bands.get(at).map_or(0.0, |band| band.top))
}

/// Draws `screen`'s triangles, laid out in a grid of `(wide, high)`, in the frame being built.
/// `pages` are the sheet's bands and then each glyph page's, as [`Texture`] names them.
pub(crate) fn submit(screen: &Screen, grid: (f32, f32), pages: [&[Band]; 4]) {
    submit_faded(screen, 1.0, grid, pages);
}

/// [`submit`] with `alpha` over all of `screen`'s colours.
pub(crate) fn submit_faded(screen: &Screen, alpha: f32, grid: (f32, f32), pages: [&[Band]; 4]) {
    let count = screen.triangles.vertices.len();
    // SAFETY: state calls inside an open list, whose memory the corners are written to,
    // as many as are drawn; the pages were written back.
    unsafe {
        begin();
        let block = (count > 0)
            .then(|| gu::memory(count * size_of::<Corner>()))
            .flatten();
        if let Some(block) = block {
            let corners = block.cast::<Corner>();
            let mut state = None;
            write(screen, alpha, grid, pages, corners, |key, from, many| {
                key.draw(pages, &mut state, corners.add(from), many);
            });
        }
        sys::sceGuEnable(GuState::DepthTest);
    }
}

/// The GE's state for a page's draws.
///
/// # Safety
///
/// Inside an open list.
unsafe fn begin() {
    // SAFETY: the caller's.
    unsafe {
        sys::sceGuDisable(GuState::DepthTest);
        sys::sceGuDisable(GuState::CullFace);
        sys::sceGuDisable(GuState::AlphaTest);
        sys::sceGuEnable(GuState::Blend);
        sys::sceGuEnable(GuState::Texture2D);
    }
}

/// A screen's corners and draws in memory of their own, for a page that stays as it is. Its
/// owner holds the [`gu::Waits`].
pub(crate) struct Kept {
    corners: Vec<Corner>,
    /// Each draw's state, first corner and number of them.
    draws: Vec<(Key, usize, usize)>,
}

impl Kept {
    /// `screen` as [`submit`] draws it with the same `grid` and `pages`.
    pub(crate) fn new(screen: &Screen, grid: (f32, f32), pages: [&[Band]; 4]) -> Self {
        let mut corners = Vec::with_capacity(screen.triangles.vertices.len());
        let mut draws = Vec::new();
        // SAFETY: room for every corner, and as many are taken as were written, which the
        // GE reads from memory.
        unsafe {
            let written = write(
                screen,
                1.0,
                grid,
                pages,
                corners.as_mut_ptr(),
                |key, from, many| draws.push((key, from, many)),
            );
            corners.set_len(written);
            sys::sceKernelDcacheWritebackRange(
                corners.as_ptr().cast(),
                size_of_val(&corners[..]) as u32,
            );
        }
        Self { corners, draws }
    }

    /// Draws it in the frame being built. `pages` are those it was made with.
    pub(crate) fn submit(&self, pages: [&[Band]; 4]) {
        let mut state = None;
        // SAFETY: state calls inside an open list; the corners were written back and are held
        // until the GE is through with them.
        unsafe {
            begin();
            for (key, from, many) in &self.draws {
                key.draw(pages, &mut state, self.corners.as_ptr().add(*from), *many);
            }
            sys::sceGuEnable(GuState::DepthTest);
        }
    }
}

/// Writes `screen`'s corners to `corners` and gives `drawn` each draw's state, first corner and
/// number of them, in paint order. Gives back how many corners.
///
/// # Safety
///
/// `corners` has room for as many as `screen` has vertices.
unsafe fn write(
    screen: &Screen,
    alpha: f32,
    (wide, high): (f32, f32),
    pages: [&[Band]; 4],
    corners: *mut Corner,
    mut drawn: impl FnMut(Key, usize, usize),
) -> usize {
    let scale = (gu::WIDTH as f32 / wide).min(gu::HEIGHT as f32 / high);
    let offset = [
        (gu::WIDTH as f32 - wide * scale) / 2.0,
        (gu::HEIGHT as f32 - high * scale) / 2.0,
    ];
    let mut written = 0;
    for run in &screen.triangles.runs {
        // Neighbouring triangles of one band, window and colour are one draw.
        let mut open: Option<(Key, usize)> = None;
        for triangle in screen.triangles.vertices[run.vertices.clone()].chunks_exact(3) {
            let Some((key, top)) = key(pages, run.texture, run.additive, triangle, alpha) else {
                continue;
            };
            let bound = bounded(triangle, scale, offset);
            for v in triangle {
                let [r, g, b, a] = v.color;
                let a = a * alpha;
                // SAFETY: the caller's.
                unsafe {
                    corners.add(written).write(Corner {
                        uv: [v.uv[0] - key.from as f32, v.uv[1] - top],
                        color: painter::packed(if run.texture == Texture::Sheet {
                            [r, g, b, a]
                        } else {
                            [v.border[0], v.border[1], v.border[2], a]
                        }),
                        at: placed(v.at, scale, offset, bound),
                    });
                }
                written += 1;
            }
            match &mut open {
                Some((last, many)) if *last == key => *many += 3,
                _ => {
                    if let Some((last, many)) = open.replace((key, 3)) {
                        drawn(last, written - 3 - many, many);
                    }
                }
            }
        }
        if let Some((last, many)) = open {
            drawn(last, written - many, many);
        }
    }
    written
}

/// Further from the screen than anything a page lays out, in pixels.
const FAR: f32 = 1024.0;

/// Whether `triangle` is a fill of one colour reaching far past the screen, as a prompt's dim
/// over the whole frame is. The GE does not draw one of those whole.
fn bounded(triangle: &[Vertex], scale: f32, offset: [f32; 2]) -> bool {
    let first = &triangle[0];
    triangle
        .iter()
        .all(|v| v.uv == first.uv && v.color == first.color)
        && triangle.iter().any(|v| {
            let [x, y, _] = placed(v.at, scale, offset, false);
            x.abs() > FAR || y.abs() > FAR
        })
}

/// Where the corner `at` of a list's grid lands on the screen, held to the screen if `bound`:
/// one texel over fewer pixels is the same pixels.
fn placed(at: [f32; 2], scale: f32, offset: [f32; 2], bound: bool) -> [f32; 3] {
    let (x, y) = (offset[0] + at[0] * scale, offset[1] + at[1] * scale);
    if bound {
        let (wide, high) = (gu::WIDTH as f32, gu::HEIGHT as f32);
        [x.clamp(0.0, wide), y.clamp(0.0, high), 0.0]
    } else {
        [x, y, 0.0]
    }
}

/// How a triangle of a run is read, and the row its band begins at: `None` for a face this disc
/// did not give.
fn key(
    pages: [&[Band]; 4],
    texture: Texture,
    additive: bool,
    triangle: &[Vertex],
    alpha: f32,
) -> Option<(Key, f32)> {
    let slot = match texture {
        Texture::Sheet => 0,
        Texture::Atlas => 1,
        Texture::Face => 2,
        Texture::Buttons => 3,
    };
    let at = band_of(pages[slot], triangle).0;
    let band = pages[slot].get(at)?;
    // A glyph's first corner is its left one, so past the line it is all past it.
    let second = band.page.wide() > painter::MOST && triangle[0].uv[0] > painter::MOST as f32;
    let [r, g, b, a] = triangle[0].color;
    let key = Key {
        band: (slot as u8, at as u8),
        from: if second { painter::MOST as u16 } else { 0 },
        additive,
        body: (slot != 0).then_some([r, g, b, a * alpha]),
    };
    Some((key, band.top))
}

/// Triangles that one set of the GE's texture state draws.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    /// Which of the pages, and which of its bands.
    band: (u8, u8),
    from: u16,
    additive: bool,
    body: Option<[f32; 4]>,
}

impl Key {
    /// # Safety
    ///
    /// Inside an open list, and the GE can read `vertices` until it is through with it.
    unsafe fn draw(
        &self,
        pages: [&[Band]; 4],
        state: &mut painter::State,
        vertices: *const Corner,
        count: usize,
    ) {
        let (slot, band) = self.band;
        // SAFETY: the caller's.
        unsafe {
            painter::submit(
                &pages[usize::from(slot)][usize::from(band)].page,
                usize::from(self.from),
                self.additive,
                self.body,
                state,
                vertices,
                count,
            );
        }
    }
}
