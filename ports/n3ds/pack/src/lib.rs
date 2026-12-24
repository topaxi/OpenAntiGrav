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

#![no_std]

extern crate alloc;

use alloc::vec::Vec;

pub mod craft;
pub mod moving;

pub const MAGIC: [u8; 4] = *b"OAGP";
pub const VERSION: u32 = 1;
/// Bytes of one 3DS vertex: position `3 x f32`, texture coordinate `2 x f32`, colour `4 x u8`.
pub const PICA_VERTEX: usize = 24;
/// The data folder's format (`check/src/bin/convert.rs`), its `version` file. A program
/// refuses any other.
pub const DATA_VERSION: &str = "oag-n3ds-data 1";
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

#[derive(Debug, Clone, Default)]
pub struct Pack<'a> {
    pub draws: Vec<Draw>,
    pub materials: Vec<Material>,
    pub path: Vec<PathPoint>,
    pub pica: Pica<'a>,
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
    let mut r = section(*b"PICA")?;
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
    Ok(pack)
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

    let sections = [
        (*b"MATL", matl),
        (*b"DRAW", draw),
        (*b"PATH", path),
        (*b"PICA", pica),
    ];
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC);
    u32s(&mut out, VERSION);
    u32s(&mut out, sections.len() as u32);
    let mut offset = out.len() + sections.len() * 12;
    for (tag, bytes) in &sections {
        out.extend_from_slice(tag);
        u32s(&mut out, offset as u32);
        u32s(&mut out, bytes.len() as u32);
        offset += bytes.len();
    }
    for (_, bytes) in &sections {
        out.extend_from_slice(bytes);
    }
    out
}
