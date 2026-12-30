//! A circuit packed for a console with a fixed-function GPU: what both consoles read, and
//! one section per console for what is its own (texture format, vertex layout, index order).
//!
//! Little-endian. A header (`OAGP`, version, section count), a table of
//! `(tag, offset, length)`, then the sections. Every read is checked against its section.
//!
//! | Tag | Holds |
//! | --- | --- |
//! | `DRAW` | the draws in submission order: list, flags, material, texture, bounds, counts |
//! | `MATL` | the materials the draws name |
//! | `PATH` | the camera's way round the circuit: position and up |
//! | `PICA` | the 3DS's textures, vertices and indices, in the order of `DRAW` |
//! | `PSPG` | the PSP's, in the order of `DRAW`, each block on 16 bytes of the file |
//!
//! `PICA` and `PSPG` are each optional: a pack carries the consoles it was written for.
//! A reader that hands blocks of `PSPG` to the GE loads the file at a 16-byte address.

#![no_std]

extern crate alloc;

use alloc::vec::Vec;

pub mod craft;
pub mod moving;
pub mod ripple;

pub const MAGIC: [u8; 4] = *b"OAGP";
pub const VERSION: u32 = 1;
/// Bytes of one 3DS vertex: position `3 x f32`, texture coordinate `2 x f32`, colour `4 x u8`.
pub const PICA_VERTEX: usize = 24;
/// The data folder's format (`check/src/bin/convert.rs`), its `version` file. A program
/// refuses any other.
pub const DATA_VERSION: &str = "oag-n3ds-data 4";
/// A circuit's folder of the environment Zone flies, inside its own.
pub const ZONE_FOLDER: &str = "zone";
pub const NO_TEXTURE: u16 = u16::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Opaque,
    Cutout,
    Transparent,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Draw {
    pub list: List,
    /// Back faces are not drawn.
    pub culled: bool,
    pub writes_depth: bool,
    pub material: u16,
    pub texture: u16,
    pub centre: [f32; 3],
    pub radius: f32,
    pub vertices: u32,
    pub indices: u32,
    /// The track sections this draw belongs to: it is drawn when it shares a bit with
    /// [`PathPoint::visible`].
    pub sections: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    Opaque,
    Alpha,
    Additive,
}

/// Which program the desktop renderer runs for the surface. `Other` is one a fixed-function
/// console has no stand-in for yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Lit,
    Water,
    Other,
    /// The extra pass of a batch: its texture is read under environment mapping, the
    /// coordinates made from the vertex normals, and added over what was drawn.
    Environment,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub surface: Surface,
    pub blend: Blend,
    /// Fragments with less alpha are dropped; 0 draws them all.
    pub alpha_ref: f32,
    /// What the desktop's bloom takes as glow.
    pub glow: f32,
}

impl Material {
    /// The reference the PSP's alpha test takes, with the test off where [`Self::alpha_ref`]
    /// is 0. At least 1: a test for "greater than 0" was seen to keep fully clear texels
    /// (`ports/psp/README.md`, "Alpha tests").
    #[must_use]
    pub fn ge_alpha_ref(&self) -> i32 {
        ((self.alpha_ref * 255.0) as i32).max(1)
    }
}

/// How far from the eye a sky's furthest vertex is put: inside the far plane, and far
/// enough that neither eye's offset shows against it. **Chosen**: the authored box is tens
/// of units, and the desktop draws it about the camera with its depth pinned to the far
/// plane.
pub const SKY_REACH: f32 = 3500.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathPoint {
    pub position: [f32; 3],
    pub up: [f32; 3],
    /// The sections the disc's visibility sets let a camera here see.
    pub visible: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PicaFormat {
    Rgba4444,
    Rgb565,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicaTexture<'a> {
    pub width: u16,
    pub height: u16,
    pub format: PicaFormat,
    /// Tiled 8x8 in Morton order, top row first, one level after another.
    pub levels: Vec<&'a [u8]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicaGeometry<'a> {
    pub vertices: &'a [u8],
    /// `u16` indices into this draw's own vertices.
    pub indices: &'a [u8],
}

#[derive(Debug, Clone, Default)]
pub struct Pica<'a> {
    pub textures: Vec<PicaTexture<'a>>,
    pub geometry: Vec<PicaGeometry<'a>>,
}

/// Bytes of one PSP vertex: texture coordinate `2 x f32`, colour `4 x u8` (red first),
/// position `3 x f32`, the order the GE reads.
pub const PSP_VERTEX: usize = 24;
/// The sections of the file and the blocks of `PSPG` start on multiples of this.
pub const ALIGN: usize = 16;

/// The GE's 16-bit formats hold red in the low bits, unlike the PICA200's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PspFormat {
    Rgb565,
    Rgba4444,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PspTexture<'a> {
    pub width: u16,
    pub height: u16,
    pub format: PspFormat,
    /// The texture's own level selection, `oag_mesh::mesh::ModelTexture::lod_code`.
    pub lod_code: f32,
    /// Swizzled in blocks of 16 bytes by 8 rows, top row first, one level after another.
    pub levels: Vec<&'a [u8]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PspGeometry<'a> {
    pub vertices: &'a [u8],
    /// `u16` indices into this draw's own vertices.
    pub indices: &'a [u8],
}

#[derive(Debug, Clone, Default)]
pub struct Psp<'a> {
    pub textures: Vec<PspTexture<'a>>,
    pub geometry: Vec<PspGeometry<'a>>,
}

#[derive(Debug, Clone, Default)]
pub struct Pack<'a> {
    pub draws: Vec<Draw>,
    pub materials: Vec<Material>,
    pub path: Vec<PathPoint>,
    pub pica: Pica<'a>,
    pub psp: Psp<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NotAPack,
    Version(u32),
    Truncated,
    MissingSection([u8; 4]),
    Value(&'static str),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let (head, tail) = self.0.split_at_checked(count).ok_or(Error::Truncated)?;
        self.0 = tail;
        Ok(head)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        self.take(N)?.try_into().map_err(|_| Error::Truncated)
    }
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.array::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    fn f32(&mut self) -> Result<f32, Error> {
        Ok(f32::from_le_bytes(self.array()?))
    }
    fn vec3(&mut self) -> Result<[f32; 3], Error> {
        Ok([self.f32()?, self.f32()?, self.f32()?])
    }
    /// A count of records of at least `each` bytes, refused when they cannot be there.
    fn count(&mut self, each: usize) -> Result<usize, Error> {
        let count = self.u32()? as usize;
        match count.checked_mul(each) {
            Some(bytes) if bytes <= self.0.len() => Ok(count),
            _ => Err(Error::Truncated),
        }
    }
}

/// Bytes of one level of a 16-bit texture.
#[must_use]
pub fn level_bytes(width: u16, height: u16, level: usize) -> usize {
    (usize::from(width >> level)) * (usize::from(height >> level)) * 2
}

/// # Errors
///
/// A wrong magic or version, a section that is missing or runs past the file, a count or a
/// value that does not fit.
pub fn read(data: &[u8]) -> Result<Pack<'_>, Error> {
    let mut head = Reader(data);
    if head.array::<4>()? != MAGIC {
        return Err(Error::NotAPack);
    }
    let version = head.u32()?;
    if version != VERSION {
        return Err(Error::Version(version));
    }
    let mut sections = Vec::new();
    for _ in 0..head.count(12)? {
        let tag = head.array::<4>()?;
        let offset = head.u32()? as usize;
        let length = head.u32()? as usize;
        let end = offset.checked_add(length).ok_or(Error::Truncated)?;
        sections.push((tag, data.get(offset..end).ok_or(Error::Truncated)?));
    }
    let section = |tag: [u8; 4]| {
        sections
            .iter()
            .find(|(found, _)| *found == tag)
            .map(|(_, bytes)| Reader(bytes))
            .ok_or(Error::MissingSection(tag))
    };

    let mut pack = Pack::default();
    let mut r = section(*b"MATL")?;
    for _ in 0..r.count(12)? {
        let surface = match r.u8()? {
            0 => Surface::Lit,
            1 => Surface::Water,
            3 => Surface::Environment,
            _ => Surface::Other,
        };
        let blend = match r.u8()? {
            0 => Blend::Opaque,
            1 => Blend::Alpha,
            2 => Blend::Additive,
            _ => return Err(Error::Value("blend")),
        };
        r.u16()?;
        pack.materials.push(Material {
            surface,
            blend,
            alpha_ref: r.f32()?,
            glow: r.f32()?,
        });
    }
    let mut r = section(*b"DRAW")?;
    for _ in 0..r.count(40)? {
        let list = match r.u8()? {
            0 => List::Opaque,
            1 => List::Cutout,
            2 => List::Transparent,
            _ => return Err(Error::Value("list")),
        };
        let flags = r.u8()?;
        let draw = Draw {
            list,
            culled: flags & 1 != 0,
            writes_depth: flags & 2 != 0,
            material: r.u16()?,
            texture: r.u16()?,
            centre: {
                r.u16()?;
                r.vec3()?
            },
            radius: r.f32()?,
            vertices: r.u32()?,
            indices: r.u32()?,
            sections: r.u64()?,
        };
        if usize::from(draw.material) >= pack.materials.len() {
            return Err(Error::Value("material"));
        }
        pack.draws.push(draw);
    }
    let mut r = section(*b"PATH")?;
    for _ in 0..r.count(32)? {
        pack.path.push(PathPoint {
            position: r.vec3()?,
            up: r.vec3()?,
            visible: r.u64()?,
        });
    }
    if let Ok(mut r) = section(*b"PICA") {
        read_pica(&mut r, &mut pack)?;
    }
    if let Ok(mut r) = section(*b"PSPG") {
        read_psp(&mut r, &mut pack)?;
    }
    Ok(pack)
}

fn read_pica<'a>(r: &mut Reader<'a>, pack: &mut Pack<'a>) -> Result<(), Error> {
    for _ in 0..r.count(8)? {
        let width = r.u16()?;
        let height = r.u16()?;
        let format = match r.u8()? {
            0 => PicaFormat::Rgba4444,
            1 => PicaFormat::Rgb565,
            _ => return Err(Error::Value("texture format")),
        };
        let count = usize::from(r.u8()?);
        r.u16()?;
        let fits = |side: u16| side.is_power_of_two() && (8..=1024).contains(&side);
        if !fits(width) || !fits(height) || count == 0 || (width.min(height) >> (count - 1)) < 8 {
            return Err(Error::Value("texture size"));
        }
        let mut levels = Vec::with_capacity(count);
        for level in 0..count {
            levels.push(r.take(level_bytes(width, height, level))?);
        }
        pack.pica.textures.push(PicaTexture {
            width,
            height,
            format,
            levels,
        });
    }
    for draw in &pack.draws {
        if draw.texture != NO_TEXTURE && usize::from(draw.texture) >= pack.pica.textures.len() {
            return Err(Error::Value("texture"));
        }
        if draw.vertices > 0x1_0000 {
            return Err(Error::Value("vertex count"));
        }
        let vertices = r.take(draw.vertices as usize * PICA_VERTEX)?;
        let indices = (draw.indices as usize)
            .checked_mul(2)
            .ok_or(Error::Truncated)?;
        let indices_bytes = r.take(indices)?;
        if indices_bytes
            .as_chunks::<2>()
            .0
            .iter()
            .any(|i| u32::from(u16::from_le_bytes([i[0], i[1]])) >= draw.vertices)
        {
            return Err(Error::Value("index"));
        }
        // Each draw starts on four bytes.
        r.take((4 - indices % 4) % 4)?;
        pack.pica.geometry.push(PicaGeometry {
            vertices,
            indices: indices_bytes,
        });
    }
    Ok(())
}

/// Skips the padding before the next block of a section that starts on [`ALIGN`] bytes,
/// `length` bytes long in all.
fn align(r: &mut Reader<'_>, length: usize) -> Result<(), Error> {
    let at = length - r.0.len();
    r.take((ALIGN - at % ALIGN) % ALIGN)?;
    Ok(())
}

fn read_psp<'a>(r: &mut Reader<'a>, pack: &mut Pack<'a>) -> Result<(), Error> {
    let length = r.0.len();
    for _ in 0..r.count(8)? {
        let width = r.u16()?;
        let height = r.u16()?;
        let format = match r.u8()? {
            0 => PspFormat::Rgb565,
            1 => PspFormat::Rgba4444,
            _ => return Err(Error::Value("texture format")),
        };
        let count = usize::from(r.u8()?);
        r.u16()?;
        let lod_code = f32::from_bits(r.u32()?);
        let fits = |side: u16| side.is_power_of_two() && (8..=512).contains(&side);
        if !fits(width) || !fits(height) || count == 0 || (width.min(height) >> (count - 1)) < 8 {
            return Err(Error::Value("texture size"));
        }
        let mut levels = Vec::with_capacity(count);
        for level in 0..count {
            align(r, length)?;
            levels.push(r.take(level_bytes(width, height, level))?);
        }
        pack.psp.textures.push(PspTexture {
            width,
            height,
            format,
            lod_code,
            levels,
        });
    }
    if r.count(8)? != pack.draws.len() {
        return Err(Error::Value("geometry count"));
    }
    for draw in &pack.draws {
        if draw.texture != NO_TEXTURE && usize::from(draw.texture) >= pack.psp.textures.len() {
            return Err(Error::Value("texture"));
        }
        let vertices = r.u32()?;
        let indices = r.u32()?;
        if vertices > 0x1_0000 {
            return Err(Error::Value("vertex count"));
        }
        align(r, length)?;
        let vertex_bytes = r.take(vertices as usize * PSP_VERTEX)?;
        align(r, length)?;
        let index_bytes = r.take((indices as usize).checked_mul(2).ok_or(Error::Truncated)?)?;
        if index_bytes
            .as_chunks::<2>()
            .0
            .iter()
            .any(|i| u32::from(u16::from_le_bytes([i[0], i[1]])) >= vertices)
        {
            return Err(Error::Value("index"));
        }
        pack.psp.geometry.push(PspGeometry {
            vertices: vertex_bytes,
            indices: index_bytes,
        });
    }
    Ok(())
}

/// The bytes of `pack`; [`read`] gives it back.
#[must_use]
pub fn write(pack: &Pack<'_>) -> Vec<u8> {
    fn u32s(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    fn u16s(out: &mut Vec<u8>, value: u16) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    fn f32s(out: &mut Vec<u8>, values: &[f32]) {
        for value in values {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }

    let mut matl = Vec::new();
    u32s(&mut matl, pack.materials.len() as u32);
    for m in &pack.materials {
        matl.push(m.surface as u8);
        matl.push(m.blend as u8);
        u16s(&mut matl, 0);
        f32s(&mut matl, &[m.alpha_ref, m.glow]);
    }
    let mut draw = Vec::new();
    u32s(&mut draw, pack.draws.len() as u32);
    for d in &pack.draws {
        draw.push(d.list as u8);
        draw.push(u8::from(d.culled) | u8::from(d.writes_depth) << 1);
        u16s(&mut draw, d.material);
        u16s(&mut draw, d.texture);
        u16s(&mut draw, 0);
        f32s(&mut draw, &d.centre);
        f32s(&mut draw, &[d.radius]);
        u32s(&mut draw, d.vertices);
        u32s(&mut draw, d.indices);
        draw.extend_from_slice(&d.sections.to_le_bytes());
    }
    let mut path = Vec::new();
    u32s(&mut path, pack.path.len() as u32);
    for p in &pack.path {
        f32s(&mut path, &p.position);
        f32s(&mut path, &p.up);
        path.extend_from_slice(&p.visible.to_le_bytes());
    }
    let mut pica = Vec::new();
    u32s(&mut pica, pack.pica.textures.len() as u32);
    for t in &pack.pica.textures {
        u16s(&mut pica, t.width);
        u16s(&mut pica, t.height);
        pica.push(t.format as u8);
        pica.push(t.levels.len() as u8);
        u16s(&mut pica, 0);
        for level in &t.levels {
            pica.extend_from_slice(level);
        }
    }
    for g in &pack.pica.geometry {
        pica.extend_from_slice(g.vertices);
        pica.extend_from_slice(g.indices);
        pica.resize(pica.len() + (4 - g.indices.len() % 4) % 4, 0);
    }

    let mut psp = Vec::new();
    let padded = |out: &mut Vec<u8>| out.resize(out.len().next_multiple_of(ALIGN), 0);
    u32s(&mut psp, pack.psp.textures.len() as u32);
    for t in &pack.psp.textures {
        u16s(&mut psp, t.width);
        u16s(&mut psp, t.height);
        psp.push(t.format as u8);
        psp.push(t.levels.len() as u8);
        u16s(&mut psp, 0);
        u32s(&mut psp, t.lod_code.to_bits());
        for level in &t.levels {
            padded(&mut psp);
            psp.extend_from_slice(level);
        }
    }
    u32s(&mut psp, pack.psp.geometry.len() as u32);
    for g in &pack.psp.geometry {
        u32s(&mut psp, (g.vertices.len() / PSP_VERTEX) as u32);
        u32s(&mut psp, (g.indices.len() / 2) as u32);
        padded(&mut psp);
        psp.extend_from_slice(g.vertices);
        padded(&mut psp);
        psp.extend_from_slice(g.indices);
    }

    let mut sections = Vec::from([(*b"MATL", matl), (*b"DRAW", draw), (*b"PATH", path)]);
    if !pack.pica.geometry.is_empty() {
        sections.push((*b"PICA", pica));
    }
    if !pack.psp.geometry.is_empty() {
        sections.push((*b"PSPG", psp));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC);
    u32s(&mut out, VERSION);
    u32s(&mut out, sections.len() as u32);
    let mut offset = out.len() + sections.len() * 12;
    for (tag, bytes) in &sections {
        offset = offset.next_multiple_of(ALIGN);
        out.extend_from_slice(tag);
        u32s(&mut out, offset as u32);
        u32s(&mut out, bytes.len() as u32);
        offset += bytes.len();
    }
    for (_, bytes) in &sections {
        out.resize(out.len().next_multiple_of(ALIGN), 0);
        out.extend_from_slice(bytes);
    }
    out
}

#[cfg(test)]
mod material_tests {
    use super::*;

    #[test]
    fn a_test_for_any_alpha_at_all_still_drops_a_clear_texel_on_the_ge() {
        let material = |alpha_ref| Material {
            surface: Surface::Other,
            blend: Blend::Opaque,
            alpha_ref,
            glow: 0.0,
        };
        assert_eq!(material(0.5 / 255.0).ge_alpha_ref(), 1);
        assert_eq!(material(127.5 / 255.0).ge_alpha_ref(), 127);
    }
}
