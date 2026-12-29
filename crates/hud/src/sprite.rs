//! The front end's own images, decoded once into a single texture.
//!
//! An `Image` widget names a `.mip` entry, and [`oag_texture::texture`] decodes
//! that to RGBA. Everything referenced is put in **one** texture so the renderer
//! keeps one bind group, the same way text and solid fills already share the
//! glyph atlas.
//!
//! The packing is a vertical stack - width is the widest image, height is the
//! sum - and that is deliberate rather than lazy. A real packer earns its
//! complexity when the wasted area matters, and the front-end root references
//! three images. When a screen needs enough of them for the waste to show, the
//! lookup below is already in pixels, so only this file has to change.

mod packed;

use oag_texture::box_average::box_average;
use oag_texture::decode::{Container, decode_as, decode_sniffed};
use oag_vex::vex;

/// One decoded image, from any of the four sources' texture formats.
///
/// Four different formats, not versions of one - a PSP `.mip` is a header, a
/// palette and pixels; a PS2 texture is the GS upload packet that would put
/// one in video memory; a PS3 `.gtf` is a big-endian RSX descriptor over DXT
/// or straight ARGB; a Vita `.gxt` is a little-endian GXM descriptor over a
/// Morton-tiled BC2 block grid - but a sheet only needs a size and RGBA, so
/// the difference stops here. See `docs/formats/psp-texture.md`,
/// `docs/formats/ps2-texture.md`, `docs/formats/gtf.md` and
/// `docs/formats/2048-hud.md`.
struct Image {
    width: u16,
    height: u16,
    bits_per_pixel: u8,
    rgba: Vec<u8>,
}

impl Image {
    /// Decodes whichever format this blob is: this project's own mask, then
    /// [`oag_texture::decode::decode_sniffed`]'s order (`.mip`, `.pct`, `.gtf`,
    /// `.gxt`, `.gnf`), whose error is the `.mip` reader's when nothing reads it.
    ///
    /// A blob reaches a sheet without the name it was resolved under, so the
    /// container is read off its bytes. `boot::sprites`'s `gnf_sibling` decides
    /// *whether* to hand a `.gnf` blob over and names the reason when it will not.
    ///
    /// **A `.gtf`'s rows are flipped here, because they run bottom-up and a
    /// sheet is top-down.** Measured against a screenshot of the running game:
    /// `Pilot_Assist_fury.gtf` decoded straight into a sheet draws the craft
    /// inverted, and reversed it matches the original's own loading screen
    /// exactly (`docs/formats/hd-loading.md`). Not in `oag_texture::decode`,
    /// whose other consumers are 3D ones already right for the file's row order:
    /// the row order is a property of the file, which way up a consumer wants it
    /// is the consumer's. The Vita's `.gxt` and the PS4's `.gnf` are top-down as
    /// decoded (`docs/formats/2048-hud.md`, `docs/formats/gnf.md`).
    fn decode(blob: &[u8]) -> Result<Self, String> {
        // This project's own art first: a magic check no game texture passes,
        // and the only branch whose complaint is not a `.mip`'s.
        if oag_texture::mask::is_mask(blob) {
            return oag_texture::mask::parse(blob)
                .map(|mask| Self {
                    width: mask.width,
                    height: mask.height,
                    bits_per_pixel: 32,
                    rgba: mask.rgba,
                })
                .map_err(|error| error.to_string());
        }
        let picture = decode_sniffed(blob).map_err(|error| match error {
            oag_texture::decode::Error::Parse(why) => why,
            other => other.to_string(),
        })?;
        let (Ok(width), Ok(height)) = (u16::try_from(picture.width), u16::try_from(picture.height))
        else {
            return Err(decode_as(Container::Mip, blob).err().map_or_else(
                || "a size a sheet cannot hold".to_string(),
                |e| e.to_string(),
            ));
        };
        Ok(Self {
            width,
            height,
            bits_per_pixel: picture.bits_per_pixel,
            rgba: picture.into_top_down_rgba(),
        })
    }

    /// An image somebody else already decoded, for [`Sheet::build_with`].
    ///
    /// `None` when the dimensions and the buffer disagree, or when either
    /// exceeds what a sheet coordinate can hold - a caller handing over pixels
    /// is doing so *because* it decoded them elsewhere, so the one thing worth
    /// checking here is that the two halves match.
    ///
    /// `bits_per_pixel` is reported as 32 because that is what the caller hands
    /// over, whatever the source packed it as; the field only reaches a report
    /// line.
    fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        let width = u16::try_from(width).ok()?;
        let height = u16::try_from(height).ok()?;
        if rgba.len() != usize::from(width) * usize::from(height) * 4 {
            return None;
        }
        Some(Self {
            width,
            height,
            bits_per_pixel: 32,
            rgba,
        })
    }

    /// The active texture pack's picture of this `.mip` in its place, with the disc's own
    /// size, or the image as it is and `None`.
    ///
    /// A mod's texture file finds it by `name`; a pack finds a PSP `.mip`
    /// (`oag_texture::replacer::mip`) or a PS2 texture blob (`oag_texture::replacer::ps2`) by its
    /// key. With no pack on this is a lock read. A picture too large for a sheet (`MAX_ATLAS_SIDE`) is left to the disc's.
    fn replaced_by_pack(
        self,
        name: &str,
        blob: &[u8],
        cap: Option<u32>,
    ) -> (Self, Option<[u32; 2]>) {
        let Some(picture) = oag_texture::replacer::mip(name, blob).or_else(|| {
            oag_texture::replacer::ps2(&oag_texture::replacer::Picture::path(name), blob)
        }) else {
            return (self, None);
        };
        let logical = [u32::from(self.width), u32::from(self.height)];
        let limit = |disc: u32, pack: u32| cap.map_or(pack, |factor| pack.min(disc * factor));
        let size = [
            limit(logical[0], picture.width),
            limit(logical[1], picture.height),
        ];
        if size[0].max(size[1]) > oag_texture::replacer::MAX_ATLAS_SIDE {
            return (self, None);
        }
        let (Ok(width), Ok(height)) = (u16::try_from(size[0]), u16::try_from(size[1])) else {
            return (self, None);
        };
        let rgba = if size == [picture.width, picture.height] {
            picture.rgba.clone()
        } else {
            box_average(
                &picture.rgba,
                picture.width,
                picture.height,
                size[0],
                size[1],
            )
        };
        (
            Self {
                width,
                height,
                bits_per_pixel: 32,
                rgba,
            },
            Some(logical),
        )
    }

    /// The decoded pixels, consuming the image: the sheet copies them out and
    /// nothing wants them twice.
    fn into_rgba(self) -> Vec<u8> {
        self.rgba
    }
}

/// One image on its way into a sheet, with the two model-only properties that
/// travel beside it.
///
/// The blob path and the [`DecodedImage`] path converge here, which is the
/// only reason it exists - a tuple of four said nothing about which `Option`
/// was which.
struct Staged {
    src: String,
    image: Image,
    /// The disc's own pixel size when `image` is a texture pack's larger picture of it,
    /// which is what [`Placed::width`] and [`Placed::height`] keep saying.
    logical: Option<[u32; 2]>,
    quad_extent: Option<[f32; 2]>,
    quad_centre: Option<[f32; 2]>,
    blend: Option<vex::BlendClass>,
}

/// Transparent rows left between stacked images, and columns between the sheet's columns.
///
/// Not optional. The sheet is sampled with linear filtering, so without a gutter
/// a sample at an image's edge blends in the last row or column of its neighbour,
/// which shows as a faint line drawn beside it.
const GUTTER: u32 = 1;

/// The tallest a sheet stacks before it starts another column - wgpu's own
/// default `max_texture_dimension_2d`.
const MAX_SIDE: u32 = 8192;

/// A sheet past this on either side draws a texture pack's pictures at no more than
/// [`PACK_FACTOR`] times the disc's size. Pure's menu sheet with a pack on passes it (every
/// picture is 8 times the disc's, and the art beside its menus is added later); Pulse's does
/// not.
const PACK_SOFT_SIDE: u32 = 4096;

/// The most a pack picture is scaled up from the disc's in a sheet past [`PACK_SOFT_SIDE`]: the
/// PSP's 480-wide screen at 1920.
const PACK_FACTOR: u32 = 4;

/// Which pictures a sheet is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pictures {
    /// The disc's own.
    Disc,
    /// The active texture pack's where it has one.
    Pack,
    /// The pack's, no larger than [`PACK_FACTOR`] times the disc's.
    CappedPack,
}

// `Placed` moved to `oag_ui::frontend::placement`: it is pure data, and the
// front end needs to name it without pulling in this module's decode step.
// `pub use` rather than a private import: `crate::race::hud` names
// `crate::sprite::Placed::quad_extent`/`::blend` in its own doc comments, and
// this keeps that path resolving without editing a file this change does not
// otherwise touch. Safe to drop once `crate::race::hud`'s doc links are
// repointed at `oag_ui::frontend::Placed` directly.
pub use oag_ui::frontend::Placed;

/// Every front-end image, in one RGBA buffer.
///
/// `Clone` because the menus draw through the same pipeline the picker does and
/// build their own renderer from the same sheet - see `main.rs`'s `Shell`. It
/// is a few hundred kilobytes copied once at startup, against tying the menus
/// to a stage that must have run first.
#[derive(Debug, Clone)]
pub struct Sheet {
    /// Sheet width in pixels.
    pub width: u32,
    /// Sheet height in pixels.
    pub height: u32,
    /// RGBA8888, row-major from the top left.
    pub rgba: Vec<u8>,
    /// Entry name to placement, in the order the images were loaded.
    ///
    /// A `Vec` rather than a map: there are a handful of entries, and a stable
    /// order keeps the sheet byte-identical from one run to the next, which is
    /// what makes a screenshot comparable.
    placed: Vec<(String, Placed)>,
    /// Texels per layout unit of the entries rasterised for one size (a vector icon);
    /// an entry not listed is drawn at one texel per unit.
    density: Vec<(String, f32)>,
}

impl Default for Sheet {
    /// An empty sheet is one transparent texel, not nothing.
    ///
    /// The renderer binds this unconditionally, so it has to be a real texture
    /// even when no screen asked for an image.
    fn default() -> Self {
        Self {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
            placed: Vec::new(),
            density: Vec::new(),
        }
    }
}

/// One [`Sheet::build_with`] entry: an image somebody else already decoded,
/// plus the two model-only properties that ride along with it.
///
/// A struct rather than the tuple this was, because both trailing fields are
/// `Option`s of the same shape of thing - something read off a `.vex` model
/// and carried to the draw - and a five-element tuple stopped saying which was
/// which at the call site.
#[derive(Debug, Clone)]
pub struct DecodedImage {
    /// The reference the layout spells, and the key the sheet is looked up by.
    pub src: String,
    /// Pixel width of `rgba`.
    pub width: u32,
    /// Pixel height of `rgba`.
    pub height: u32,
    /// RGBA8888, row-major from the top left.
    pub rgba: Vec<u8>,
    /// Becomes [`Placed::quad_extent`].
    pub quad_extent: Option<[f32; 2]>,
    /// Becomes [`Placed::quad_centre`].
    pub quad_centre: Option<[f32; 2]>,
    /// Becomes [`Placed::blend`].
    pub blend: Option<oag_vex::vex::BlendClass>,
}

impl Sheet {
    /// Decodes `blobs` and stacks them.
    ///
    /// One that does not decode is reported and skipped rather than made fatal:
    /// an unreadable image should cost that image, not the front end. Reading
    /// the bytes is the caller's job because the images are spread across more
    /// than one archive.
    #[must_use]
    pub fn build(blobs: &[(String, Vec<u8>)], report: &mut Vec<String>) -> Self {
        Self::build_with(blobs, Vec::new(), report)
    }

    /// [`Self::build`], plus images somebody else already decoded.
    ///
    /// `extra` is a [`DecodedImage`] apiece, appended after the blobs in the
    /// order given, so a sheet built the same way twice is byte-identical and a
    /// screenshot stays comparable. Its `quad_extent` and `blend` carry
    /// straight through to the matching [`Placed::quad_extent`] and
    /// [`Placed::blend`] - see those fields for what they are and why they
    /// travel separately from the pixel dimensions beside them.
    ///
    /// **It exists for art that is not in an image file.** The lock-on
    /// reticle's three pieces and Pure's ten weapon-icon pieces are `.vex`
    /// *models* whose texture is embedded in the model, so there is no `.mip`
    /// for [`Image::decode`] to read - `oag_mesh::mesh` is what unpacks
    /// them, and it hands back pixels rather than a blob. See
    /// `oag_race::sight` and `crate::race::hud::model_art`.
    #[must_use]
    pub fn build_with(
        blobs: &[(String, Vec<u8>)],
        extra: Vec<DecodedImage>,
        report: &mut Vec<String>,
    ) -> Self {
        Self::assemble(blobs, extra, Pictures::Disc, report)
    }

    /// [`Self::build_with`], each `.mip` in `blobs` drawn from the active texture pack's picture
    /// of it when it has one (`oag_texture::replacer::mip`).
    ///
    /// Only for a sheet whose every draw goes through [`Placed::sheet_rect`]: a replaced image
    /// is larger than its [`Placed`] says, and a draw that adds a rect to `placed.x` as it was
    /// would sample a corner of it. The race HUD and the front end's screens are that.
    #[must_use]
    pub fn build_replaced(
        blobs: &[(String, Vec<u8>)],
        extra: Vec<DecodedImage>,
        report: &mut Vec<String>,
    ) -> Self {
        let mark = report.len();
        let sheet = Self::assemble(blobs, extra.clone(), Pictures::Pack, report);
        if sheet.width.max(sheet.height) <= PACK_SOFT_SIDE || !sheet.holds_pack_pictures() {
            return sheet;
        }
        report.truncate(mark);
        Self::assemble(blobs, extra, Pictures::CappedPack, report)
    }

    fn holds_pack_pictures(&self) -> bool {
        self.placed
            .iter()
            .any(|(_, placed)| placed.scale != [1.0, 1.0])
    }

    fn assemble(
        blobs: &[(String, Vec<u8>)],
        extra: Vec<DecodedImage>,
        pictures: Pictures,
        report: &mut Vec<String>,
    ) -> Self {
        let mut decoded: Vec<Staged> = Vec::new();

        for (src, blob) in blobs {
            match Image::decode(blob) {
                Ok(image) => {
                    let (image, logical) = match pictures {
                        Pictures::Disc => (image, None),
                        Pictures::Pack => image.replaced_by_pack(src, blob, None),
                        Pictures::CappedPack => {
                            image.replaced_by_pack(src, blob, Some(PACK_FACTOR))
                        }
                    };
                    decoded.push(Staged {
                        src: src.clone(),
                        image,
                        logical,
                        quad_extent: None,
                        quad_centre: None,
                        blend: None,
                    });
                }
                Err(e) => report.push(format!("image {src}: {e}")),
            }
        }

        for image in extra {
            let DecodedImage {
                src,
                width,
                height,
                rgba,
                quad_extent,
                quad_centre,
                blend,
            } = image;
            match Image::from_rgba(width, height, rgba) {
                Some(image) => decoded.push(Staged {
                    src,
                    image,
                    logical: None,
                    quad_extent,
                    quad_centre,
                    blend,
                }),
                None => report.push(format!(
                    "image {src}: {width}x{height} does not match the pixels handed over"
                )),
            }
        }

        if decoded.is_empty() {
            return Self::default();
        }

        // One column, stacked, unless that would be taller than a texture
        // may be: 2048's campaign cards add ten 512x512 photos to a sheet
        // that was already most of the way there (11,068 rows against a
        // GPU limit of 8,192), so past `MAX_SIDE` the stack continues in a
        // further column to the right. A sheet that fits is laid out exactly
        // as it always was - byte-identical, which is what keeps every
        // screenshot comparable.
        let mut origins: Vec<(u32, u32)> = Vec::with_capacity(decoded.len());
        let (mut column_x, mut column_width, mut pen) = (0u32, 0u32, 0u32);
        let mut height = 0u32;
        for staged in &decoded {
            let (w, h) = (
                u32::from(staged.image.width),
                u32::from(staged.image.height),
            );
            if pen > 0 && pen + h > MAX_SIDE {
                column_x += column_width + GUTTER;
                column_width = 0;
                pen = 0;
            }
            origins.push((column_x, pen));
            column_width = column_width.max(w);
            pen += h + GUTTER;
            height = height.max(pen);
        }
        let width = column_x + column_width;

        let mut rgba = vec![0u8; (width * height * 4) as usize];
        let mut placed = Vec::with_capacity(decoded.len());
        for (
            Staged {
                src,
                image: texture,
                logical,
                quad_extent,
                quad_centre,
                blend,
            },
            (x, y),
        ) in decoded.into_iter().zip(origins)
        {
            let (w, h) = (u32::from(texture.width), u32::from(texture.height));
            let bits_per_pixel = texture.bits_per_pixel;
            let pixels = texture.into_rgba();

            // Copied row by row because the sheet is wider than the image
            // whenever another image is wider than this one.
            for row in 0..h {
                let from = (row * w * 4) as usize;
                let to = (((y + row) * width + x) * 4) as usize;
                rgba[to..to + (w * 4) as usize]
                    .copy_from_slice(&pixels[from..from + (w * 4) as usize]);
            }

            let [logical_w, logical_h] = logical.unwrap_or([w, h]);
            let scale = if logical.is_some() {
                [w as f32 / logical_w as f32, h as f32 / logical_h as f32]
            } else {
                [1.0, 1.0]
            };
            if logical.is_some() {
                report.push(format!(
                    "image {src}: {w}x{h} from the texture pack, for the disc's {logical_w}x{logical_h}"
                ));
            } else {
                report.push(format!("image {src}: {w}x{h}, {bits_per_pixel}bpp"));
            }
            placed.push((
                src,
                Placed {
                    x,
                    y,
                    width: logical_w,
                    height: logical_h,
                    quad_extent,
                    quad_centre,
                    blend,
                    scale,
                },
            ));
        }

        Self {
            width,
            height,
            rgba,
            placed,
            density: Vec::new(),
        }
    }

    /// Reads each named image as drawn at a whole number of sheet pixels per pixel of its own:
    /// [`Placed::width`] and [`Placed::height`] go back to the image's size at `1`, and
    /// [`Placed::scale`] carries the factor, as for a texture pack's picture of a `.mip`.
    pub fn drawn_larger(&mut self, scales: &[(String, u32)]) {
        for (src, scale) in scales.iter().filter(|(_, scale)| *scale > 1) {
            for (_, placed) in self.placed.iter_mut().filter(|(name, _)| name == src) {
                placed.width /= scale;
                placed.height /= scale;
                placed.scale = [*scale as f32; 2];
            }
        }
    }

    /// This sheet with `blobs` decoded and stacked **under** it.
    ///
    /// Every placement this sheet already holds keeps its rectangle - the
    /// new images go below the last gutter, and the sheet only ever gets
    /// wider - so a renderer that swaps to the extended sheet
    /// (`crate::render::Renderer::set_sprites`) keeps drawing every widget
    /// it already drew, and nothing has to be swapped back. What the
    /// selection screens need: their stills are per circuit and read when
    /// the circuit is selected, long after the front end's own sheet was
    /// built at boot. A `src` this sheet already holds is not added twice;
    /// an image that will not decode is reported and skipped, as
    /// [`Self::build`] does.
    #[must_use]
    pub fn extended(&self, blobs: &[(String, Vec<u8>)], report: &mut Vec<String>) -> Self {
        self.extended_with(blobs, Vec::new(), report)
    }

    /// [`Self::extended`], each `.mip` drawn from the active texture pack's picture of it as
    /// [`Self::build_replaced`] does, under the same condition on how it is drawn.
    #[must_use]
    pub fn extended_replaced(&self, blobs: &[(String, Vec<u8>)], report: &mut Vec<String>) -> Self {
        self.grown(blobs, Vec::new(), Pictures::Pack, report)
    }

    /// [`Self::extended`], plus images somebody else already decoded (see
    /// [`Self::build_with`]): an author's PNG, which no blob decoder here reads.
    #[must_use]
    pub fn extended_with(
        &self,
        blobs: &[(String, Vec<u8>)],
        extra: Vec<DecodedImage>,
        report: &mut Vec<String>,
    ) -> Self {
        self.grown(blobs, extra, Pictures::Disc, report)
    }

    /// [`Self::extended_replaced`], plus images somebody else already decoded, which a pack's
    /// picture never replaces.
    #[must_use]
    pub fn extended_replaced_with(
        &self,
        blobs: &[(String, Vec<u8>)],
        extra: Vec<DecodedImage>,
        report: &mut Vec<String>,
    ) -> Self {
        self.grown(blobs, extra, Pictures::Pack, report)
    }

    fn grown(
        &self,
        blobs: &[(String, Vec<u8>)],
        extra: Vec<DecodedImage>,
        pictures: Pictures,
        report: &mut Vec<String>,
    ) -> Self {
        let fresh: Vec<(String, Vec<u8>)> = blobs
            .iter()
            .filter(|(src, _)| self.get(src).is_none())
            .cloned()
            .collect();
        let extra: Vec<DecodedImage> = extra
            .into_iter()
            .filter(|image| self.get(&image.src).is_none())
            .collect();
        if fresh.is_empty() && extra.is_empty() {
            return self.clone();
        }
        // An empty sheet is one transparent texel with nothing placed in it,
        // so there is nothing to keep.
        let keep = if self.placed.is_empty() {
            None
        } else {
            Some([self.width, self.height])
        };
        let mark = report.len();
        let mut below = Self::assemble(&fresh, extra.clone(), pictures, report);
        let joined = |below: &Self| {
            keep.map_or([below.width, below.height], |held| {
                let (at_x, at_y) = Self::beside(held, below.height);
                [
                    held[0].max(at_x + below.width),
                    held[1].max(at_y + below.height),
                ]
            })
        };
        if pictures == Pictures::Pack
            && below.holds_pack_pictures()
            && joined(&below).iter().any(|&side| side > PACK_SOFT_SIDE)
        {
            report.truncate(mark);
            below = Self::assemble(&fresh, extra.clone(), Pictures::CappedPack, report);
        }
        if below.holds_pack_pictures() && joined(&below).iter().any(|&side| side > MAX_SIDE) {
            report.truncate(mark);
            report.push(
                "texture pack: these pictures would make the sheet larger than a texture may be, \
                 the disc's own are drawn"
                    .to_string(),
            );
            below = Self::assemble(&fresh, extra, Pictures::Disc, report);
        }
        let Some(held) = keep else {
            return below;
        };
        if below.placed.is_empty() {
            return self.clone();
        }
        let (at_x, at_y) = Self::beside(held, below.height);
        let width = self.width.max(at_x + below.width);
        let height = self.height.max(at_y + below.height);
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        let copy_rows = |rgba: &mut Vec<u8>, from: &Self, x: u32, y: u32| {
            for row in 0..from.height {
                let src = (row * from.width * 4) as usize;
                let dst = (((y + row) * width + x) * 4) as usize;
                rgba[dst..dst + (from.width * 4) as usize]
                    .copy_from_slice(&from.rgba[src..src + (from.width * 4) as usize]);
            }
        };
        copy_rows(&mut rgba, self, 0, 0);
        copy_rows(&mut rgba, &below, at_x, at_y);
        let mut placed = self.placed.clone();
        placed.extend(below.placed.into_iter().map(|(src, mut at)| {
            at.x += at_x;
            at.y += at_y;
            (src, at)
        }));
        Self {
            width,
            height,
            rgba,
            placed,
            density: self.density.clone(),
        }
    }

    /// Where a sheet `height` tall goes against one of `held`'s size: under it while that stays
    /// within `MAX_SIDE`, the limit [`Self::build`] wraps its own columns at, otherwise in a
    /// column of its own to the right. Either way every placement already held keeps its
    /// rectangle.
    fn beside(held: [u32; 2], height: u32) -> (u32, u32) {
        if held[1] + height <= MAX_SIDE {
            (0, held[1])
        } else {
            (held[0] + GUTTER, 0)
        }
    }

    /// This sheet with `src` marked as rasterised at `density` texels per layout unit.
    #[must_use]
    pub fn with_texel_density(mut self, src: &str, density: f32) -> Self {
        self.density.retain(|(name, _)| name != src);
        self.density.push((src.to_string(), density));
        self
    }

    /// Texels per layout unit `src` was rasterised at; `None` for an entry that was not
    /// (one texel per unit).
    #[must_use]
    pub fn texel_density(&self, src: &str) -> Option<f32> {
        self.density
            .iter()
            .find(|(name, _)| name == src)
            .map(|(_, density)| *density)
    }

    /// Where `src` sits, if it was loaded.
    #[must_use]
    pub fn get(&self, src: &str) -> Option<Placed> {
        self.placed
            .iter()
            .find(|(name, _)| name == src)
            .map(|(_, placed)| *placed)
    }

    /// Sheet pixels per pixel of the disc's own picture, on each axis, for `src`: `[1.0, 1.0]`
    /// unless a texture pack drew it larger ([`Placed::scale`]).
    #[must_use]
    pub fn scale(&self, src: &str) -> [f32; 2] {
        self.get(src).map_or([1.0, 1.0], |placed| placed.scale)
    }

    /// The images `srcs` name, cut out of this sheet into one of their own: what a renderer
    /// that draws only those has to upload. A `src` this sheet lacks is left out. Each entry
    /// keeps its pixels and everything about its [`Placed`] but where it sits.
    #[must_use]
    pub fn subset<S: AsRef<str>>(&self, srcs: &[S]) -> Self {
        // A texture pack's picture is `scale` times the size `Placed` says.
        let texels = |p: &Placed| {
            let side = |size: u32, scale: f32| (size as f32 * scale).round() as u32;
            (side(p.width, p.scale[0]), side(p.height, p.scale[1]))
        };
        let mut kept: Vec<(String, Placed)> = Vec::new();
        for src in srcs.iter().map(AsRef::as_ref) {
            if let Some(placed) = self.get(src)
                && !kept.iter().any(|(name, _)| name == src)
            {
                kept.push((src.to_string(), placed));
            }
        }
        if kept.is_empty() {
            return Self::default();
        }
        // Stacked in one column, another beside it past `MAX_SIDE`, as `assemble` wraps. Each
        // crop carries the ring of texels round it, so filtering at its edge reads what it did.
        const RING: u32 = 1;
        let (mut x, mut y, mut column, mut width, mut height) = (0, 0, 0, 0, 0);
        let mut at = Vec::with_capacity(kept.len());
        for (_, placed) in &kept {
            let (w, h) = texels(placed);
            let (w, h) = (w + 2 * RING, h + 2 * RING);
            if y > 0 && y + h > MAX_SIDE {
                x += column;
                (y, column) = (0, 0);
            }
            at.push((x, y));
            column = column.max(w);
            width = width.max(x + w);
            height = height.max(y + h);
            y += h;
        }
        let mut rgba = vec![0u8; width as usize * height as usize * 4];
        let mut placed_out = Vec::with_capacity(kept.len());
        for ((name, placed), (x, y)) in kept.into_iter().zip(at) {
            let (w, h) = texels(&placed);
            for row in 0..h + 2 * RING {
                // Clamped to this sheet's edge, as the sampler clamps.
                let from_y = (placed.y + row).saturating_sub(RING).min(self.height - 1);
                for col in 0..w + 2 * RING {
                    let from_x = (placed.x + col).saturating_sub(RING).min(self.width - 1);
                    let from = (from_y as usize * self.width as usize + from_x as usize) * 4;
                    let to = ((y + row) as usize * width as usize + (x + col) as usize) * 4;
                    rgba[to..to + 4].copy_from_slice(&self.rgba[from..from + 4]);
                }
            }
            let placed = Placed {
                x: x + RING,
                y: y + RING,
                ..placed
            };
            placed_out.push((name, placed));
        }
        let density = self
            .density
            .iter()
            .filter(|(name, _)| placed_out.iter().any(|(kept, _)| kept == name))
            .cloned()
            .collect();
        Self {
            width,
            height,
            rgba,
            placed: placed_out,
            density,
        }
    }

    /// The alpha of one texel of `placed`, addressed as a fraction of the
    /// image on each axis, `0.0..=1.0`.
    ///
    /// Nearest texel, no filtering: what the menu blocks' fill samples off
    /// its nine-patch is a swatch the texture's author painted flat two
    /// texels wide, so the bilinear tap the original takes at its centre
    /// reads the same. `None` for a point outside the sheet, which a
    /// placement this sheet handed out cannot produce.
    #[must_use]
    pub fn alpha_at(&self, placed: Placed, u: f32, v: f32) -> Option<f32> {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a texel index inside a placement, clamped below"
        )]
        let texel = |fraction: f32, size: u32| -> u32 {
            ((fraction * size as f32).floor().max(0.0) as u32).min(size.saturating_sub(1))
        };
        let [sx, sy] = placed.scale;
        let x = placed.x + texel(u, (placed.width as f32 * sx) as u32);
        let y = placed.y + texel(v, (placed.height as f32 * sy) as u32);
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = ((y * self.width + x) * 4 + 3) as usize;
        self.rgba.get(at).map(|alpha| f32::from(*alpha) / 255.0)
    }

    /// The box of `src`'s visible pixels inside its own placement, `[x, y,
    /// width, height]` in texels from the placement's top-left - `None` for an
    /// image this sheet does not hold, or one with nothing visible.
    ///
    /// Textures are padded to a power of two, so a placement's rectangle can
    /// hold far more than its art: `Hexagon_HD.mip` is 128x64 around a 72x62
    /// hexagon. A pixel counts as visible at half coverage or more - **chosen,
    /// not measured**: the art's edge is anti-aliased, and half coverage is
    /// where the eye puts it.
    #[must_use]
    pub fn opaque_extent(&self, src: &str) -> Option<[f32; 4]> {
        let placed = self.get(src)?;
        let [sx, sy] = self.scale(src);
        let [x, y, width, height] = self.ink_within(
            placed.sheet_rect([0.0, 0.0, placed.width as f32, placed.height as f32]),
            |texel| texel[3] >= 128,
        )?;
        Some([
            (x - placed.x as f32) / sx,
            (y - placed.y as f32) / sy,
            width / sx,
            height / sy,
        ])
    }

    /// The box of the texels `is_ink` accepts (RGBA8) inside `rect`, `[x, y, width, height]` in
    /// sheet pixels, or `None` when there are none. `rect` is a sheet rectangle in whole texels:
    /// a placement, or the source of one draw.
    #[must_use]
    pub fn ink_within(&self, rect: [f32; 4], is_ink: impl Fn([u8; 4]) -> bool) -> Option<[f32; 4]> {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a texel rectangle inside the sheet, clamped to it"
        )]
        let texels = |from: f32, length: f32, limit: u32| -> (u32, u32) {
            let first = (from.max(0.0) as u32).min(limit);
            (first, ((from + length).max(0.0).ceil() as u32).min(limit))
        };
        let (x_from, x_to) = texels(rect[0], rect[2], self.width);
        let (y_from, y_to) = texels(rect[1], rect[3], self.height);
        let mut bounds: Option<(u32, u32, u32, u32)> = None;
        for row in y_from..y_to {
            for column in x_from..x_to {
                let at = ((row * self.width + column) * 4) as usize;
                let Some(&[r, g, b, a]) = self
                    .rgba
                    .get(at..at + 4)
                    .map(|t| <&[u8; 4]>::try_from(t).unwrap_or(&[0; 4]))
                else {
                    continue;
                };
                if !is_ink([r, g, b, a]) {
                    continue;
                }
                bounds = Some(match bounds {
                    None => (column, row, column, row),
                    Some((x0, y0, x1, y1)) => {
                        (x0.min(column), y0.min(row), x1.max(column), y1.max(row))
                    }
                });
            }
        }
        let (x0, y0, x1, y1) = bounds?;
        Some([
            x0 as f32,
            y0 as f32,
            (x1 - x0 + 1) as f32,
            (y1 - y0 + 1) as f32,
        ])
    }

    /// Every placement this sheet holds, name and rectangle together.
    ///
    /// The same shape `crate::frontend::Frontend`'s own `placements` field
    /// is - `crate::menu::frame::read` takes this rather than `&Sheet`
    /// itself, so it can look widgets up the same way `Frontend` already
    /// looks its own up, without `oag-ui` naming this crate's decode type.
    #[must_use]
    pub fn entries(&self) -> &[(String, Placed)] {
        &self.placed
    }

    /// The one image this sheet holds, when it holds exactly one.
    ///
    /// For a sheet built to carry a single picture - the loading screen's
    /// backdrop is the only one so far - where naming the entry again to look it
    /// up would mean carrying the name beside the sheet for no other reason.
    /// `None` for a sheet with none or several, so a caller cannot silently get
    /// "the first of many". Mirrors `oag_texture::gtf::Gtf::only`.
    #[must_use]
    pub fn only(&self) -> Option<(&str, Placed)> {
        match self.placed.as_slice() {
            [(name, placed)] => Some((name.as_str(), *placed)),
            _ => None,
        }
    }

    /// How many images the sheet holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.placed.len()
    }

    /// Whether no image was loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.placed.is_empty()
    }

    /// A sheet with these placements and no pixels, for a test about geometry.
    ///
    /// The alternative is fabricating a `.mip` per entry to make the packer put
    /// an image somewhere known, which is a lot of bytes to say "this one is 200
    /// rows down".
    #[cfg(test)]
    pub(crate) fn placed_at(entries: &[(&str, Placed)]) -> Self {
        Self {
            placed: entries
                .iter()
                .map(|(name, placed)| ((*name).to_string(), *placed))
                .collect(),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    /// A cut sheet holds the named images' own pixels at its own places, and nothing else.
    #[test]
    fn a_subset_keeps_the_named_images_pixels_and_drops_the_rest() {
        let image = |src: &str, width: u32, height: u32, shade: u8| super::DecodedImage {
            src: src.to_string(),
            width,
            height,
            rgba: (0..width * height * 4)
                .map(|i| shade + (i % 7) as u8)
                .collect(),
            quad_extent: Some([3.0, 4.0]),
            quad_centre: None,
            blend: None,
        };
        let sheet = super::Sheet::build_with(
            &[],
            vec![
                image("a", 4, 3, 10),
                image("big", 64, 64, 80),
                image("b", 5, 2, 160),
            ],
            &mut Vec::new(),
        );
        let cut = sheet.subset(&["b", "a", "b", "missing"]);
        assert!(cut.get("big").is_none() && cut.get("missing").is_none());
        assert!(cut.rgba.len() < sheet.rgba.len() / 8);
        for src in ["a", "b"] {
            let (from, to) = (sheet.get(src).unwrap(), cut.get(src).unwrap());
            assert_eq!(
                (to.width, to.height, to.quad_extent),
                (from.width, from.height, from.quad_extent)
            );
            let pixels = |s: &super::Sheet, p: super::Placed| -> Vec<u8> {
                (p.y..p.y + p.height)
                    .flat_map(|y| {
                        let at = ((y * s.width + p.x) * 4) as usize;
                        s.rgba[at..at + p.width as usize * 4].to_vec()
                    })
                    .collect()
            };
            assert_eq!(pixels(&cut, to), pixels(&sheet, from), "{src}");
        }
    }

    use super::*;

    /// A `.mip` of `width` by `height`, 8bpp, in a palette of one opaque colour.
    fn mip(width: u16, height: u16, value: u8) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.push(8);
        out.resize(oag_texture::texture::HEADER_LEN, 0);
        for index in 0..256u32 {
            let level = u8::try_from(index).unwrap_or(255);
            out.extend_from_slice(&[level, level, level, 255]);
        }
        out.extend(std::iter::repeat_n(
            value,
            usize::from(width) * usize::from(height),
        ));
        out
    }

    #[test]
    fn images_stack_with_a_gutter_between_them() {
        let mut report = Vec::new();
        let sheet = Sheet::build(
            &[
                ("a".to_string(), mip(4, 2, 10)),
                ("b".to_string(), mip(8, 3, 20)),
            ],
            &mut report,
        );

        assert_eq!(sheet.width, 8, "the widest image sets the width");
        assert_eq!(sheet.height, 2 + GUTTER + 3 + GUTTER);

        let a = sheet.get("a").expect("a");
        let b = sheet.get("b").expect("b");
        assert_eq!((a.x, a.y, a.width, a.height), (0, 0, 4, 2));
        assert_eq!(
            (b.x, b.y, b.width, b.height),
            (0, 2 + GUTTER, 8, 3),
            "the second image starts past the first plus its gutter"
        );

        // The gutter row really is transparent, which is the whole point of it.
        let row = (2 * sheet.width * 4) as usize;
        assert!(
            sheet.rgba[row..row + (sheet.width * 4) as usize]
                .iter()
                .all(|&b| b == 0),
            "the gutter must not carry either image's pixels"
        );
    }

    #[test]
    fn an_extended_sheet_keeps_every_placement_it_had() {
        let mut report = Vec::new();
        let base = Sheet::build(&[("a".to_string(), mip(4, 2, 10))], &mut report);
        let extended = base.extended(
            &[
                ("b".to_string(), mip(8, 3, 20)),
                ("a".to_string(), mip(2, 2, 30)),
            ],
            &mut report,
        );
        assert_eq!(base.get("a"), extended.get("a"), "a keeps its rectangle");
        assert_eq!(extended.width, 8, "the wider new image widens the sheet");
        let b = extended.get("b").expect("b");
        assert_eq!(
            (b.x, b.y, b.width, b.height),
            (0, base.height, 8, 3),
            "b starts where the old sheet ended, past its own last gutter"
        );
        assert_eq!(extended.len(), 2, "a is not added twice");
        // The old pixels are where they were, re-strided to the new width.
        let old_row = &base.rgba[0..4 * 4];
        let new_row = &extended.rgba[0..4 * 4];
        assert_eq!(old_row, new_row);
        // Extending with nothing new is a copy.
        let same = extended.extended(&[("a".to_string(), mip(1, 1, 1))], &mut report);
        assert_eq!(
            (same.width, same.height, same.len()),
            (8, extended.height, 2)
        );
    }

    #[test]
    fn an_extension_past_a_texture_s_height_goes_in_a_column_of_its_own() {
        // The crash this guards: Wipeout HD's campaign screens extend the
        // front end's sheet with their stills, and a stack under it reached
        // 8747 rows, past wgpu's 8192.
        let mut report = Vec::new();
        let base = Sheet::build(&[("a".to_string(), mip(4, 5000, 10))], &mut report);
        let extended = base.extended(&[("b".to_string(), mip(6, 5000, 20))], &mut report);
        assert!(extended.height <= MAX_SIDE, "{} rows", extended.height);
        assert_eq!(base.get("a"), extended.get("a"), "a keeps its rectangle");
        let b = extended.get("b").expect("b");
        assert_eq!(
            (b.x, b.y, b.width, b.height),
            (base.width + GUTTER, 0, 6, 5000)
        );
        assert_eq!(extended.width, base.width + GUTTER + 6);
        let texel = |sheet: &Sheet, x: u32, y: u32| {
            let at = ((y * sheet.width + x) * 4) as usize;
            sheet.rgba[at..at + 4].to_vec()
        };
        assert_eq!(texel(&extended, 0, 4999), texel(&base, 0, 4999));
        assert_eq!(texel(&extended, b.x, 4999), vec![20, 20, 20, 255]);
    }

    #[test]
    fn a_stack_taller_than_a_texture_continues_in_a_second_column() {
        let tall = |src: &str| DecodedImage {
            src: src.to_string(),
            width: 4,
            height: 5000,
            rgba: vec![255; 4 * 5000 * 4],
            quad_extent: None,
            quad_centre: None,
            blend: None,
        };
        let mut report = Vec::new();
        let sheet = Sheet::build_with(&[], vec![tall("a"), tall("b"), tall("c")], &mut report);
        assert!(sheet.height <= MAX_SIDE, "{} rows", sheet.height);
        let (a, b, c) = (
            sheet.get("a").unwrap(),
            sheet.get("b").unwrap(),
            sheet.get("c").unwrap(),
        );
        assert_eq!((a.x, a.y), (0, 0));
        assert_eq!(
            (b.x, b.y),
            (4 + GUTTER, 0),
            "b would end at 10001 rows, so it starts a column"
        );
        assert_eq!((c.x, c.y), (8 + 2 * GUTTER, 0));
        assert_eq!(sheet.width, 12 + 2 * GUTTER);
        let at = ((b.y * sheet.width + b.x) * 4) as usize;
        assert_eq!(sheet.rgba[at..at + 4], [255, 255, 255, 255]);
    }

    /// A linear sample at any image's edge reads its gutter, never a neighbour, whether the
    /// neighbour is above it or in the column beside it.
    #[test]
    fn no_two_images_touch_in_a_sheet_of_columns() {
        let solid = |src: &str, width: u32, height: u32| DecodedImage {
            src: src.to_string(),
            width,
            height,
            rgba: vec![255; (width * height * 4) as usize],
            quad_extent: None,
            quad_centre: None,
            blend: None,
        };
        let mut report = Vec::new();
        let built = Sheet::build_with(
            &[],
            vec![
                solid("a", 4, 5000),
                solid("b", 4, 3000),
                solid("c", 6, 4000),
                solid("d", 2, 4000),
            ],
            &mut report,
        );
        let sheet = built.extended_with(&[], vec![solid("e", 3, 5000)], &mut report);
        let rects: Vec<_> = sheet.entries().iter().map(|(_, at)| *at).collect();
        assert!(rects.iter().any(|at| at.x > 0), "the test needs columns");
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                assert!(
                    a.x + a.width + GUTTER <= b.x
                        || b.x + b.width + GUTTER <= a.x
                        || a.y + a.height + GUTTER <= b.y
                        || b.y + b.height + GUTTER <= a.y,
                    "{a:?} touches {b:?}"
                );
            }
        }
    }

    #[test]
    fn an_image_that_does_not_decode_is_reported_and_skipped() {
        let mut report = Vec::new();
        let sheet = Sheet::build(
            &[
                ("bad".to_string(), vec![1, 2, 3]),
                ("good".to_string(), mip(2, 2, 7)),
            ],
            &mut report,
        );
        assert_eq!(sheet.len(), 1);
        assert!(sheet.get("bad").is_none());
        assert!(sheet.get("good").is_some());
        assert!(
            report.iter().any(|line| line.starts_with("image bad:")),
            "the failure has to be visible: {report:?}"
        );
    }

    #[test]
    fn an_empty_sheet_is_still_a_texture() {
        let sheet = Sheet::default();
        assert!(sheet.is_empty());
        assert_eq!((sheet.width, sheet.height), (1, 1));
        assert_eq!(sheet.rgba.len(), 4, "one transparent texel");
        assert_eq!(sheet.get(r"Data\FE\Images\pulse_logo.mip"), None);
    }
}
