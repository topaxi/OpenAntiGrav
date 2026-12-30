//! The disc's HUD and the race's screens: `n3ds-drive`'s triangles through the GE, drawn
//! in screen space over the finished picture.

use alloc::vec::Vec;
use core::ffi::c_void;

use n3ds_drive::field::Field;
use n3ds_drive::glow as hud_glow;
use n3ds_drive::painter::FACES;
use n3ds_drive::screens::Overlay;
use n3ds_drive::ui::Screen;
use oag_hud::concave::{Bend, bends};
use oag_ui::frontend::Draw;
use oag_ui::quads::HudStretch;
use oag_ui::quads::triangles::Texture;
use psp::sys::{
    self, BlendFactor, BlendOp, ClutPixelFormat, GuPrimitive, GuState, MipmapLevel,
    TextureColorComponent, TextureEffect, TextureFilter, TexturePixelFormat, VertexType,
};

mod glow;

use crate::gu;
use crate::pages::{self, Band};

/// The largest side of a texture. A page up to twice as wide is read through two windows.
pub(crate) const MOST: usize = 512;

pub(crate) struct Picture {
    /// Texels a row in memory.
    width: usize,
    height: i32,
    format: TexturePixelFormat,
    texels: Vec<u128>,
    /// The RGBA8888 colours a paletted picture's bytes index.
    palette: Vec<u128>,
}

impl Picture {
    pub(crate) fn bytes(&self) -> usize {
        (self.texels.len() + self.palette.len()) * 16
    }

    pub(crate) fn wide(&self) -> usize {
        self.width
    }

    pub(crate) fn page(&self) -> Page {
        Page {
            texels: self.texels.as_ptr().cast(),
            width: self.width,
            height: self.height,
            format: self.format,
            palette: (!self.palette.is_empty()).then(|| {
                let blocks = self.palette.len() * 4;
                (self.palette.as_ptr().cast(), (blocks / 8) as i32)
            }),
        }
    }

    /// The colours `indices` stand for, as the GE reads them; at most 256.
    pub(crate) fn with_palette(mut self, colours: &[[u8; 4]]) -> Self {
        let mut bytes = [0_u8; 256 * 4];
        let used = colours.len().min(256).next_multiple_of(8).max(8);
        for (into, colour) in bytes.chunks_exact_mut(4).zip(colours) {
            into.copy_from_slice(colour);
        }
        self.palette = bytes[..used * 4]
            .chunks_exact(16)
            .map(|block| u128::from_le_bytes(block.try_into().unwrap_or_default()))
            .collect();
        self
    }
}

/// Texels the GE reads: a [`Picture`]'s own, or rows of a buffer that somebody else keeps.
#[derive(Clone, Copy)]
pub(crate) struct Page {
    texels: *const u8,
    /// Texels a row in memory.
    width: usize,
    height: i32,
    format: TexturePixelFormat,
    /// A paletted page's colours and how many blocks of eight of them.
    palette: Option<(*const u8, i32)>,
}

impl Page {
    /// RGBA8888 rows `width` across, in the GE's blocks, at `pixels`, read where they are. The
    /// page is as high as the GE takes: only the rows that are drawn are read.
    ///
    /// # Safety
    ///
    /// The rows are 16-byte aligned, their cache is written back, and they stay as they are
    /// for as long as the page is drawn.
    pub(crate) unsafe fn in_place(pixels: *const u8, width: usize) -> Self {
        Self {
            texels: pixels,
            width,
            height: MOST as i32,
            format: TexturePixelFormat::Psm8888,
            palette: None,
        }
    }

    pub(crate) fn wide(&self) -> usize {
        self.width
    }
}

/// `pixels` of `width` by `height`, `size` bytes each, padded to powers of two.
pub(crate) fn picture(
    width: u32,
    height: u32,
    format: TexturePixelFormat,
    size: usize,
    pixel: impl Fn(usize) -> [u8; 4],
) -> Option<Picture> {
    let (wide, high) = (width.next_power_of_two(), height.next_power_of_two().max(8));
    if wide as usize > 2 * MOST || high as usize > MOST {
        return None;
    }
    // A row is a multiple of 16 bytes.
    let wide = if wide as usize > MOST {
        width.next_multiple_of(16 / size as u32)
    } else {
        wide.max(16 / size as u32 * 2)
    };
    let mut texels = vec![0_u128; (wide * high) as usize * size / 16];
    let into = texels.as_mut_ptr().cast::<u8>();
    for y in 0..height as usize {
        for x in 0..width as usize {
            let value = pixel(y * width as usize + x);
            // SAFETY: inside the `wide` by `high` picture.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    value.as_ptr(),
                    into.add((y * wide as usize + x) * size),
                    size,
                );
            }
        }
    }
    crate::texels::into_blocks(&mut texels, wide as usize * size / 16);
    Some(Picture {
        width: wide as usize,
        height: high as i32,
        format,
        texels,
        palette: Vec::new(),
    })
}

/// `rows` of a glyph page: the body mask as grey, the silhouette as alpha, four bits each.
///
/// A byte a texel, grey in the low nibble and alpha in the high one; the palette widens each
/// by repeating it, as the GE widens a 4444 texel.
pub(crate) fn glyphs(atlas: &oag_ui::font::Atlas, rows: core::ops::Range<u32>) -> Option<Picture> {
    let first = (rows.start * atlas.width) as usize;
    let page = picture(
        atlas.width,
        rows.end - rows.start,
        TexturePixelFormat::PsmT8,
        1,
        |at| {
            let at = first + at;
            [atlas.luma[at] >> 4 | atlas.coverage[at] & 0xf0, 0, 0, 0]
        },
    )?;
    let colours: Vec<[u8; 4]> = (0..=u8::MAX)
        .map(|byte| {
            let (grey, alpha) = ((byte & 0xf) * 17, (byte >> 4) * 17);
            [grey, grey, grey, alpha]
        })
        .collect();
    Some(page.with_palette(&colours))
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Corner {
    pub(crate) uv: [f32; 2],
    pub(crate) color: u32,
    pub(crate) at: [f32; 3],
}

pub(crate) fn packed(color: [f32; 4]) -> u32 {
    u32::from_le_bytes(color.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
}

/// Triangles that one set of the GE's texture state draws.
#[derive(Clone, Copy, PartialEq)]
struct Part {
    texture: Texture,
    additive: bool,
    /// The band of the sheet it is read from.
    band: usize,
    /// The first texel column of the window of the page it is read through.
    from: usize,
    /// A glyph's body and outline; nothing on the sheet, whose corners carry their own.
    colors: Option<[[f32; 4]; 2]>,
}

/// One draw of a list as the GE takes it, kept while the draw stays the same: most of a
/// HUD does from one picture to the next.
struct Kept {
    draw: Draw,
    corners: Vec<Corner>,
    /// How many of `corners` each part has.
    parts: Vec<(Part, usize)>,
}

pub struct Painter {
    /// The HUD sheet, cut as the menu's is: Pure's is higher than the GE reads.
    sheet: Vec<Band>,
    /// The glyph pages, one for each plane a face shares.
    pages: Vec<Picture>,
    /// The page of each of the four faces.
    fonts: [usize; 4],
    /// Lays out the draws that changed.
    screen: Screen,
    kept: [Vec<Kept>; FACES.len()],
    /// Whether the sheet's pixels lie in the GE's blocks, not row after row.
    blocks: bool,
}

impl Painter {
    #[inline(never)]
    ///
    /// The HUD's sheet is read by the GE where it lies where its width allows: its pixels are
    /// the GE's from here, so the field outlives the painter and nothing reads them again.
    pub fn new(field: &mut Field) -> Result<Self, std::string::String> {
        let blocks = pages::fits_in_place(&field.hud.sheet);
        let sheet = if blocks {
            // SAFETY: the caller keeps the field's sheet as long as the painter, and the race
            // reads only its placements.
            unsafe { pages::sheet_in_place(&mut field.hud.sheet) }?
        } else {
            pages::sheet_bands(&field.hud.sheet)?
        };
        let hud = &field.hud;
        let big = |w, h| format!("a HUD page of {w} by {h} does not fit two windows of {MOST}");
        let font = |atlas: &oag_ui::font::Atlas| {
            glyphs(atlas, 0..atlas.height).ok_or_else(|| big(atlas.width, atlas.height))
        };
        let (distinct, fonts) = n3ds_drive::painter::distinct(n3ds_drive::painter::faces(hud));
        let pages = distinct
            .into_iter()
            .map(font)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            sheet,
            pages,
            fonts,
            screen: Screen::default(),
            kept: Default::default(),
            blocks,
        })
    }

    /// The pages' bytes.
    pub fn bytes(&self) -> usize {
        let fonts: usize = self.pages.iter().map(Picture::bytes).sum();
        fonts + self.sheet.iter().map(Band::bytes).sum::<usize>()
    }

    /// The HUD, where `shown`, and `overlay` over it, into the frame being built.
    /// Returns the vertices handed to the GE.
    #[inline(never)]
    pub fn draw(&mut self, field: &Field, shown: bool, overlay: Option<Overlay>) -> u32 {
        let (mut hud, sight) = shown
            .then(|| field.hud_frame_and_sight())
            .flatten()
            .unwrap_or_default();
        // The lock brackets lie over the texts and are never bent.
        let flat_from = hud.hud_text.len();
        hud.hud_text.extend(sight);
        let hud_bend = hud.bend;
        let glow = (!hud.glow.is_empty()).then(|| self.glow_mesh(field, &hud));
        // The song line's text is cut to its bar, in grid units; the brackets are not.
        let cuts: [Vec<Option<(f32, f32)>>; 5] = core::array::from_fn(|list| {
            let flat = if list == 1 { flat_from } else { usize::MAX };
            let longest = [
                hud.sprites.len(),
                hud.hud_text.len(),
                hud.small_text.len(),
                hud.default_text.len(),
                hud.skin_text.len(),
            ];
            (0..longest[list])
                .map(|at| hud.cut_of(list, at).filter(|_| at < flat))
                .collect()
        });
        let over = overlay.map_or_else(Default::default, |over| [over.rows, over.large]);
        let [rows, large] = over;
        let lists = [
            hud.sprites,
            hud.hud_text,
            hud.small_text,
            hud.default_text,
            hud.skin_text,
            rows,
            large,
        ];
        for (at, list) in lists.into_iter().enumerate() {
            self.keep(
                field,
                at,
                &list,
                cuts.get(at).map_or(&[][..], Vec::as_slice),
            );
        }
        let count = self.kept.iter().flatten().map(|kept| kept.corners.len());
        let count: usize = count.sum();
        // SAFETY: state calls inside an open list; the vertices are the list's own memory,
        // as many as are written, and the pages were written back.
        unsafe {
            sys::sceGuDisable(GuState::DepthTest);
            sys::sceGuDisable(GuState::CullFace);
            sys::sceGuDisable(GuState::AlphaTest);
            sys::sceGuEnable(GuState::Blend);
            sys::sceGuEnable(GuState::Texture2D);
            let block = (count > 0)
                .then(|| gu::memory(count * size_of::<Corner>()))
                .flatten();
            if let Some(block) = block {
                let (mut into, mut drawn) = (block.cast::<Corner>(), block.cast::<Corner>());
                let fit = Fit::of(field);
                for (at, (list, &face)) in self.kept.iter().zip(&FACES).enumerate() {
                    let mut state: State = None;
                    let mut submit = |part, count| {
                        self.submit(face, part, &mut state, drawn, count);
                        drawn = drawn.add(count);
                    };
                    // Neighbours that share a part are one draw.
                    let mut open: Option<(Part, usize)> = None;
                    for (index, kept) in list.iter().enumerate() {
                        let corners = &kept.corners;
                        // The HUD's own lists bend; the screens laid over it stay flat.
                        let bend = hud_bend.filter(|_| {
                            at < 5 && !(at == 1 && index >= flat_from) && bends(&kept.draw)
                        });
                        match bend {
                            Some(bend) => {
                                for (to, corner) in corners.iter().enumerate() {
                                    let mut corner = *corner;
                                    corner.at[1] += fit.lift(bend, corner.at);
                                    into.add(to).write(corner);
                                }
                            }
                            None => into.copy_from_nonoverlapping(corners.as_ptr(), corners.len()),
                        }
                        into = into.add(corners.len());
                        for &(part, more) in &kept.parts {
                            match &mut open {
                                Some((last, count)) if *last == part => *count += more,
                                _ => {
                                    if let Some((last, count)) = open.replace((part, more)) {
                                        submit(last, count);
                                    }
                                }
                            }
                        }
                    }
                    if let Some((last, count)) = open {
                        submit(last, count);
                    }
                }
            }
            if let Some(mesh) = &glow {
                glow::draw(mesh, Fit::of(field));
            }
            sys::sceGuEnable(GuState::DepthTest);
        }
        count as u32
    }

    /// The glow of `frame`, read off the sheet where the painter left it.
    #[inline(never)]
    fn glow_mesh(&self, field: &Field, frame: &oag_hud::Frame) -> hud_glow::Mesh {
        let sheet = &field.hud.sheet;
        let (row, blocks) = (sheet.width as usize * 4, self.blocks);
        // One reader for both layouts: a second would be a second copy of the mesh's code.
        let texels = hud_glow::Texels {
            width: sheet.width,
            height: sheet.height,
            at: move |x, y| {
                if blocks {
                    crate::texels::block_texel(&sheet.rgba, row, x, y)
                } else {
                    let p = &sheet.rgba[y * row + x * 4..][..4];
                    [p[0], p[1], p[2], p[3]]
                }
            },
        };
        hud_glow::mesh_of(frame, &texels, field.hud.space.size)
    }

    /// Lays out the draws of list `at` that are not what they were.
    fn keep(&mut self, field: &Field, at: usize, list: &[Draw], cuts: &[Option<(f32, f32)>]) {
        let hud = &field.hud;
        let face = FACES[at];
        let atlas = [
            &hud.font,
            &hud.small_font,
            &hud.default_font,
            &hud.skin_font,
        ][face];
        let Fit { scale, offset } = Fit::of(field);
        let mut style = HudStretch::default();
        style.take_hud_text(hud.art);
        let kept = &mut self.kept[at];
        kept.truncate(list.len());
        for (at, draw) in list.iter().enumerate() {
            if kept.get(at).is_some_and(|kept| kept.draw == *draw) {
                continue;
            }
            // A boost draws each widget several times over, each a step further on: the
            // one before, moved, is this one.
            let cut = cuts.get(at).copied().flatten();
            let moved_by = at
                .checked_sub(1)
                .filter(|_| cut.is_none())
                .and_then(|before| shifted(&kept[before].draw, draw));
            if at == kept.len() {
                kept.push(Kept {
                    draw: draw.clone(),
                    corners: Vec::new(),
                    parts: Vec::new(),
                });
            }
            if let Some([dx, dy]) = moved_by {
                let (before, after) = kept.split_at_mut(at);
                let (from, kept) = (&before[at - 1], &mut after[0]);
                kept.draw.clone_from(draw);
                kept.parts.clone_from(&from.parts);
                kept.corners.clear();
                kept.corners.extend(from.corners.iter().map(|corner| {
                    let mut corner = *corner;
                    corner.at[0] += dx * scale;
                    corner.at[1] += dy * scale;
                    corner
                }));
                continue;
            }
            let kept = &mut kept[at];
            self.screen.clear();
            self.screen
                .list_within(core::slice::from_ref(draw), atlas, face, style, cut);
            kept.draw.clone_from(draw);
            kept.corners.clear();
            kept.parts.clear();
            for run in &self.screen.triangles.runs {
                let sheet = run.texture == Texture::Sheet;
                for triangle in self.screen.triangles.vertices[run.vertices.clone()].chunks_exact(3)
                {
                    let (band, top, wide) = if sheet {
                        let (band, top) = pages::band_of(&self.sheet, triangle);
                        (band, top, self.sheet[band].page.wide())
                    } else {
                        (0, 0.0, self.pages[self.fonts[face]].width)
                    };
                    for v in triangle {
                        // A glyph's first corner is its left one, so past the line it is all
                        // past it.
                        let second = wide > MOST && v.uv[0] > MOST as f32;
                        let part = Part {
                            texture: run.texture,
                            additive: run.additive,
                            band,
                            from: if second { MOST } else { 0 },
                            colors: (!sheet).then_some([v.color, v.border]),
                        };
                        match kept.parts.last_mut() {
                            Some((last, count)) if *last == part => *count += 1,
                            _ => kept.parts.push((part, 1)),
                        }
                        kept.corners.push(Corner {
                            uv: [v.uv[0] - part.from as f32, v.uv[1] - top],
                            color: packed(if sheet {
                                v.color
                            } else {
                                [v.border[0], v.border[1], v.border[2], v.color[3]]
                            }),
                            at: [
                                offset[0] + v.at[0] * scale,
                                offset[1] + v.at[1] * scale,
                                0.0,
                            ],
                        });
                    }
                }
            }
        }
    }

    /// Draws `count` corners from `vertices` as `part`; `state` is the texture and blend the
    /// list last set.
    ///
    /// # Safety
    ///
    /// Inside an open list, whose memory `vertices` are.
    unsafe fn submit(
        &self,
        face: usize,
        part: Part,
        state: &mut State,
        vertices: *const Corner,
        count: usize,
    ) {
        let page = if part.texture == Texture::Sheet {
            self.sheet[part.band].page
        } else {
            self.pages[self.fonts[face]].page()
        };
        let colors = part.colors.map(|[body, _]| body);
        // SAFETY: the caller's.
        unsafe {
            submit(
                &page,
                part.from,
                part.additive,
                colors,
                state,
                vertices,
                count,
            );
        }
    }
}

/// The page and blend the GE was last set to.
pub(crate) type State = Option<(*const u8, bool)>;

/// Draws `count` corners from `vertices` of `page`, read from its texel column `from`. `body`
/// is a glyph page's text colour; a page without one carries its colours in the corners.
///
/// # Safety
///
/// Inside an open list, whose memory `vertices` are.
pub(crate) unsafe fn submit(
    page: &Page,
    from: usize,
    additive: bool,
    body: Option<[f32; 4]>,
    state: &mut State,
    vertices: *const Corner,
    count: usize,
) {
    let size = match page.format {
        TexturePixelFormat::Psm8888 => 4,
        TexturePixelFormat::PsmT8 => 1,
        _ => 2,
    };
    // SAFETY: the caller's.
    unsafe {
        let set = (page.texels, additive);
        if state.replace(set) != Some(set) {
            if let Some((colours, blocks)) = page.palette {
                sys::sceGuClutMode(ClutPixelFormat::Psm8888, 0, 0xff, 0);
                sys::sceGuClutLoad(blocks, colours.cast());
            }
            sys::sceGuTexMode(page.format, 0, 0, 1);
            sys::sceGuTexFilter(TextureFilter::Linear, TextureFilter::Linear);
            sys::sceGuBlendFunc(
                BlendOp::Add,
                BlendFactor::SrcAlpha,
                if additive {
                    BlendFactor::Fix
                } else {
                    BlendFactor::OneMinusSrcAlpha
                },
                0,
                0xff_ffff,
            );
        }
        sys::sceGuTexImage(
            MipmapLevel::None,
            (page.width - from).min(MOST).next_power_of_two() as i32,
            page.height,
            page.width as i32,
            page.texels
                // Its first column's block, which is eight rows.
                .add(from * size * 8)
                .cast(),
        );
        sys::sceGuTexFlush();
        if let Some(body) = body {
            sys::sceGuTexEnvColor(packed(body));
            sys::sceGuTexFunc(TextureEffect::Blend, TextureColorComponent::Rgba);
        } else {
            sys::sceGuTexFunc(TextureEffect::Modulate, TextureColorComponent::Rgba);
        }
        sys::sceGuDrawArray(
            GuPrimitive::Triangles,
            VertexType::TEXTURE_32BITF
                | VertexType::COLOR_8888
                | VertexType::VERTEX_32BITF
                | VertexType::TRANSFORM_2D,
            count as i32,
            core::ptr::null(),
            vertices.cast::<c_void>(),
        );
    }
}

/// How far `draw` stands from `from`, where that is all that differs.
fn shifted(from: &Draw, draw: &Draw) -> Option<[f32; 2]> {
    let (a, b) = (place(from)?, place(draw)?);
    let mut there = from.clone();
    match &mut there {
        Draw::Sprite { rect, .. }
        | Draw::RotatedSprite { rect, .. }
        | Draw::GradientSprite { rect, .. } => [rect[0], rect[1]] = b,
        Draw::Text { x, y, .. } => [*x, *y] = b,
        _ => return None,
    }
    (there == *draw).then_some([b[0] - a[0], b[1] - a[1]])
}

/// Where a sprite or a text stands.
fn place(draw: &Draw) -> Option<[f32; 2]> {
    match draw {
        Draw::Sprite { rect, .. }
        | Draw::RotatedSprite { rect, .. }
        | Draw::GradientSprite { rect, .. } => Some([rect[0], rect[1]]),
        Draw::Text { x, y, .. } => Some([*x, *y]),
        _ => None,
    }
}

/// The layout's grid fitted into the screen, its shapes kept.
#[derive(Clone, Copy)]
struct Fit {
    scale: f32,
    offset: [f32; 2],
}

impl Fit {
    fn of(field: &Field) -> Self {
        let (wide, high) = field.hud.space.size;
        let scale = (gu::WIDTH as f32 / wide).min(gu::HEIGHT as f32 / high);
        Self {
            scale,
            offset: [
                (gu::WIDTH as f32 - wide * scale) / 2.0,
                (gu::HEIGHT as f32 - high * scale) / 2.0,
            ],
        }
    }

    /// How far down the screen `bend` moves a corner placed at `at`.
    fn lift(&self, bend: Bend, at: [f32; 3]) -> f32 {
        let x = (at[0] - self.offset[0]) / self.scale;
        let y = (at[1] - self.offset[1]) / self.scale;
        bend.dy(x, y) * self.scale
    }
}
