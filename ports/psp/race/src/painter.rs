//! The disc's HUD and the race's screens: `n3ds-drive`'s triangles through the GE, drawn
//! in screen space over the finished picture.

use alloc::vec::Vec;
use core::ffi::c_void;

use n3ds_drive::field::Field;
use n3ds_drive::screens::Overlay;
use n3ds_drive::ui::Screen;
use oag_ui::frontend::Draw;
use oag_ui::quads::HudStretch;
use oag_ui::quads::triangles::Texture;
use psp::sys::{
    self, BlendFactor, BlendOp, GuPrimitive, GuState, MipmapLevel, TextureColorComponent,
    TextureEffect, TextureFilter, TexturePixelFormat, VertexType,
};

use crate::gu;

/// The largest side of a texture. A page up to twice as wide is read through two windows.
const MOST: usize = 512;

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

struct Picture {
    /// Texels a row in memory.
    width: usize,
    height: i32,
    format: TexturePixelFormat,
    texels: Vec<Block>,
}

/// `pixels` of `width` by `height`, `size` bytes each, padded to powers of two.
fn picture(
    width: u32,
    height: u32,
    format: TexturePixelFormat,
    size: usize,
    pixel: impl Fn(usize) -> [u8; 4],
) -> Option<Picture> {
    let (wide, high) = (width.next_power_of_two(), height.next_power_of_two());
    if wide as usize > 2 * MOST || high as usize > MOST {
        return None;
    }
    // A row is a multiple of 16 bytes.
    let wide = if wide as usize > MOST {
        width.next_multiple_of(16 / size as u32)
    } else {
        wide.max(16 / size as u32 * 2)
    };
    let mut texels = vec![Block([0; 16]); (wide * high) as usize * size / 16 + 1];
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
    Some(Picture {
        width: wide as usize,
        height: high as i32,
        format,
        texels,
    })
}

/// A glyph page: the body mask as grey, the silhouette as alpha.
fn glyphs(atlas: &oag_ui::font::Atlas) -> Option<Picture> {
    picture(
        atlas.width,
        atlas.height,
        TexturePixelFormat::Psm4444,
        2,
        |at| {
            let grey = u16::from(atlas.luma[at] >> 4);
            let alpha = u16::from(atlas.coverage[at] >> 4);
            let value = grey | grey << 4 | grey << 8 | alpha << 12;
            let [a, b] = value.to_le_bytes();
            [a, b, 0, 0]
        },
    )
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Corner {
    uv: [f32; 2],
    color: u32,
    at: [f32; 3],
}

fn packed(color: [f32; 4]) -> u32 {
    u32::from_le_bytes(color.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
}

/// The faces the lists are set in, by their place in [`Painter::fonts`]: the HUD's sprites
/// and its four texts, then the two of a screen laid over it.
const FACES: [usize; 7] = [0, 0, 1, 2, 3, 2, 0];

/// Triangles that one set of the GE's texture state draws.
#[derive(Clone, Copy, PartialEq)]
struct Part {
    texture: Texture,
    additive: bool,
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
    sheet: Picture,
    fonts: [Picture; 4],
    /// Lays out the draws that changed.
    screen: Screen,
    kept: [Vec<Kept>; FACES.len()],
}

impl Painter {
    #[inline(never)]
    pub fn new(field: &Field) -> Result<Self, std::string::String> {
        let hud = &field.hud;
        let big = |w, h| format!("a HUD page of {w} by {h} does not fit two windows of {MOST}");
        let sheet = &hud.sheet;
        let sheet = picture(
            sheet.width,
            sheet.height,
            TexturePixelFormat::Psm8888,
            4,
            |at| {
                let p = &sheet.rgba[at * 4..][..4];
                [p[0], p[1], p[2], p[3]]
            },
        )
        .ok_or_else(|| big(sheet.width, sheet.height))?;
        let font = |atlas: &oag_ui::font::Atlas| {
            glyphs(atlas).ok_or_else(|| big(atlas.width, atlas.height))
        };
        let fonts = [
            font(&hud.font)?,
            font(&hud.small_font)?,
            font(&hud.default_font)?,
            font(&hud.skin_font)?,
        ];
        Ok(Self {
            sheet,
            fonts,
            screen: Screen::default(),
            kept: Default::default(),
        })
    }

    /// The pages' bytes.
    pub fn bytes(&self) -> usize {
        core::iter::once(&self.sheet)
            .chain(&self.fonts)
            .map(|p| p.texels.len() * 16)
            .sum()
    }

    /// The HUD, where `shown`, and `overlay` over it, into the frame being built.
    /// Returns the vertices handed to the GE.
    #[inline(never)]
    pub fn draw(&mut self, field: &Field, shown: bool, overlay: Option<Overlay>) -> u32 {
        let hud = shown
            .then(|| hud_frame(field))
            .flatten()
            .unwrap_or_default();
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
            self.keep(field, at, list);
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
            if count > 0 {
                let block = sys::sceGuGetMemory((count * size_of::<Corner>()) as i32);
                let (mut into, mut drawn) = (block.cast::<Corner>(), block.cast::<Corner>());
                for (list, &face) in self.kept.iter().zip(&FACES) {
                    let mut state = None;
                    let mut submit = |part, count| {
                        self.submit(face, part, &mut state, drawn, count);
                        drawn = drawn.add(count);
                    };
                    // Neighbours that share a part are one draw.
                    let mut open: Option<(Part, usize)> = None;
                    for kept in list {
                        let corners = &kept.corners;
                        into.copy_from_nonoverlapping(corners.as_ptr(), corners.len());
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
            sys::sceGuEnable(GuState::DepthTest);
        }
        count as u32
    }

    /// Lays out the draws of list `at` that are not what they were.
    fn keep(&mut self, field: &Field, at: usize, list: Vec<Draw>) {
        let hud = &field.hud;
        let face = FACES[at];
        let atlas = [
            &hud.font,
            &hud.small_font,
            &hud.default_font,
            &hud.skin_font,
        ][face];
        // The layout's grid fitted into the screen, its shapes kept.
        let (wide, high) = hud.space.size;
        let scale = (gu::WIDTH as f32 / wide).min(gu::HEIGHT as f32 / high);
        let offset = [
            (gu::WIDTH as f32 - wide * scale) / 2.0,
            (gu::HEIGHT as f32 - high * scale) / 2.0,
        ];
        let mut style = HudStretch::default();
        style.take_hud_text(hud.art);
        let kept = &mut self.kept[at];
        kept.truncate(list.len());
        for (at, draw) in list.into_iter().enumerate() {
            if kept.get(at).is_some_and(|kept| kept.draw == draw) {
                continue;
            }
            // A boost draws each widget several times over, each a step further on: the
            // one before, moved, is this one.
            let moved_by = at
                .checked_sub(1)
                .and_then(|before| shifted(&kept[before].draw, &draw));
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
                kept.draw = draw;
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
                .list(core::slice::from_ref(&draw), atlas, face, style);
            kept.draw = draw;
            kept.corners.clear();
            kept.parts.clear();
            for run in &self.screen.triangles.runs {
                let sheet = run.texture == Texture::Sheet;
                let page = if sheet {
                    &self.sheet
                } else {
                    &self.fonts[face]
                };
                for v in &self.screen.triangles.vertices[run.vertices.clone()] {
                    // A glyph's first corner is its left one, so past the line it is all past it.
                    let second = page.width > MOST && v.uv[0] > MOST as f32;
                    let part = Part {
                        texture: run.texture,
                        additive: run.additive,
                        from: if second { MOST } else { 0 },
                        colors: (!sheet).then_some([v.color, v.border]),
                    };
                    match kept.parts.last_mut() {
                        Some((last, count)) if *last == part => *count += 1,
                        _ => kept.parts.push((part, 1)),
                    }
                    kept.corners.push(Corner {
                        uv: [v.uv[0] - part.from as f32, v.uv[1]],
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
        state: &mut Option<(Texture, bool)>,
        vertices: *const Corner,
        count: usize,
    ) {
        let sheet = part.texture == Texture::Sheet;
        let page = if sheet {
            &self.sheet
        } else {
            &self.fonts[face]
        };
        let size = if sheet { 4 } else { 2 };
        // SAFETY: the caller's.
        unsafe {
            if state.replace((part.texture, part.additive)) != Some((part.texture, part.additive)) {
                sys::sceGuTexMode(page.format, 0, 0, 0);
                sys::sceGuTexFilter(TextureFilter::Linear, TextureFilter::Linear);
                sys::sceGuBlendFunc(
                    BlendOp::Add,
                    BlendFactor::SrcAlpha,
                    if part.additive {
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
                (page.width - part.from).min(MOST).next_power_of_two() as i32,
                page.height,
                page.width as i32,
                page.texels
                    .as_ptr()
                    .cast::<u8>()
                    .add(part.from * size)
                    .cast(),
            );
            sys::sceGuTexFlush();
            if let Some([body, _]) = part.colors {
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

/// The HUD's lists for this tick, as `Field::paint_hud` asks for them.
fn hud_frame(field: &Field) -> Option<oag_hud::Frame> {
    let hud = &field.hud;
    let layout = hud.layout.as_ref()?;
    let context = oag_hud::Context {
        layout,
        strings: &hud.strings,
        sheet: &hud.sheet,
        art: hud.art,
        hud_line_height: hud.font.line_height,
        small_line_height: hud.small_font.line_height,
        default_line_height: hud.default_font.line_height,
        skin_line_height: hud.skin_font.line_height,
        skin_atlas: Some(&hud.skin_font),
        template_digit: oag_hud::TemplateDigit::of(&hud.font),
        default_border: layout.default_border(),
        tag_label: hud.tag_label.as_ref(),
    };
    Some(oag_hud::draw_list(&context, &field.readout()))
}
