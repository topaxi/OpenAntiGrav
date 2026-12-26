//! [`ModelTexture`] and the two forms its texels come in.
//!
//! Split out of `mesh.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`, in the change that stopped copying a texture
//! per material slot that names it.

/// One texture per material slot, positional and never compacted.
///
/// The shape [`crate::mesh::Model::textures`] and
/// [`crate::mesh::Model::lightmaps`] both have, and what every function that
/// builds or reads a set of them passes around. `Option` because a slot whose
/// texture this build cannot decode has to stay in place - see
/// [`ModelTexture`] for why the sharing is an `Arc`.
pub type TextureSlots = Vec<Option<std::sync::Arc<ModelTexture>>>;

/// A texture decoded from the model.
///
/// **Held by `Arc` everywhere, because a slot is not a texture.** The slots in
/// [`Model::textures`] are positional - a chunk names its material by ordinal -
/// so the same texture has to appear in as many of them as name it, and a
/// circuit names far fewer distinct textures than it has slots: Talon's
/// Junction has 442 material slots over 175 textures, with one lightmap atlas
/// named by 275 of them. Filling those slots by value retained **1,858 MiB**
/// where 277 MiB of distinct texels existed, and handed the same duplication to
/// the GPU as 884 uploads of 175 pictures. Sharing costs a pointer and leaves
/// the positional layout exactly as it was.
#[derive(Debug, Clone)]
pub struct ModelTexture {
    pub label: String,
    pub width: u32,
    pub height: u32,
    /// The texels, in the form they will be uploaded in.
    pub texels: Texels,
    /// How many mip levels the source asset itself declares, for a
    /// [`Texels::Rgba8`] texture whose chain this project synthesises.
    ///
    /// `None` means the count is unmeasured for this path, which keeps
    /// today's behaviour: the uploader synthesises a full box-filtered chain
    /// down to 1x1. **A `Some` caps the synthesised chain at the asset's own
    /// depth**, and likewise the levels of a [`Texels::Authored`] one - see
    /// `docs/ghidra/functions/psp-pulse-usa/mesh-draw.md`'s "the asset
    /// decides the chain depth" finding: `Texture_BuildBindList` never
    /// uploads more levels than the texture object's own `+0x05` byte, and
    /// the GE has nowhere to sample a level past what was uploaded. Wired for
    /// the PSP `.vex` embedded-texture path first.
    ///
    /// **A PSP `.vex` texture does not use this**: it arrives as
    /// [`Texels::Chain`], the disc's own levels, and the blur this field was
    /// added to chase was level *selection*, not chain depth - see
    /// `docs/rendering/frame-audit.md`. What passes a `Some` here is a
    /// pre-swizzled Pure texture whose levels are not read, and a PS2 texture,
    /// which authors its own count (`oag_texture::ps2_texture::Ps2Texture::level_count`,
    /// 1 on every texture on the disc).
    pub mip_count: Option<u32>,
    /// Pulse's per-texture level selection, as the value a vertex of a draw under
    /// this texture carries in `GpuVertex::texcoord2.y` -
    /// [`super::texlod_code::texlod_vertex_code`] builds it from the `.vex`
    /// header. `0.0` for every other texture, which keeps the flat slope law.
    pub lod_code: f32,
}

/// How a [`ModelTexture`] carries its texels.
///
/// **Two forms because the disc has two.** Wipeout HD's `.gtf` textures are
/// block-compressed with a mip chain already authored - 6,482 of the 7,131
/// block-compressed 2D files on the disc carry one - and the RSX sampled those
/// blocks directly. Decoding them to RGBA8 to upload costs 4.5x the memory for
/// a picture no better than the one the disc ships: 348 MiB against 78 MiB for
/// the textures one race touches. Every other title's textures arrive already
/// decoded, and so does an HD one whose file authors no chain, so both forms
/// stay.
#[derive(Debug, Clone)]
pub enum Texels {
    /// Straight RGBA8, base level only. The renderer box-filters its own mip
    /// chain from this.
    Rgba8(Vec<u8>),
    /// **The disc's own mip chain**, expanded to RGBA8, base first: level `n`
    /// is `max(width >> n, 1)` by `max(height >> n, 1)`.
    ///
    /// The PSP `.vex` textures, whose levels are authored bytes in the file
    /// (`oag_vex::vex::EmbeddedTexture::levels`) and were being thrown away and
    /// re-derived by box filter. **Its presence on a model is also what turns
    /// on the GE's slope level selection**, `texlod_slope` in `mesh.wesl`: the
    /// levels are the game's and so is the rule that picks among them.
    Chain(Vec<Vec<u8>>),
    /// The levels the file authors, expanded to RGBA8, base first, level `n` sized as
    /// [`Self::Chain`]'s. 2048's `.gxt` textures, which the Vita selects among as usual, so
    /// unlike [`Self::Chain`] this leaves the model's level selection alone. The chain is the
    /// whole GPU texture: nothing samples below the last level the file holds
    /// (`docs/formats/gxt.md`, "Mip chains").
    Authored(Vec<Vec<u8>>),
    /// The disc's own blocks and the disc's own mip chain, base level first,
    /// uploaded without a decode.
    ///
    /// One entry per mip level, each tightly packed - a texture declaring a
    /// pitch takes the [`Self::Rgba8`] path instead, which is 5 files on the
    /// whole HD disc. An adapter without `TEXTURE_COMPRESSION_BC` decodes the
    /// base level back through [`oag_texture::gtf::decode_level`] rather than
    /// drawing nothing.
    Blocks {
        format: BlockFormat,
        levels: Vec<Vec<u8>>,
    },
    /// **Already on the GPU**, uploaded as the texture was decoded by an open
    /// [`crate::mesh::texture_offer`] uploader, so the decoded texels never
    /// sat on the CPU beside every other texture of the circuit.
    ///
    /// The race load decodes every texture of every model before the scene
    /// builds a single `Drawable`; holding them all until then made the peak
    /// the sum of the whole circuit (Tech De Ra: 2.3 GiB of BC7 blocks).
    /// `oag_mesh_render::mesh_render`'s uploader hands this handle's picture back instead of
    /// uploading, so a model decoded under a sink binds exactly the picture a
    /// model decoded without one would have uploaded.
    ///
    /// **Tied to the device that was open when it was decoded.** The one
    /// caller that opens a scope builds the scene from the same device.
    ///
    /// **Not on the web**, where the load that decodes runs on a Web Worker
    /// and the GPU's objects may not leave the page's thread (docs/tools/web.md,
    /// "Threads"); without it a [`ModelTexture`] stays `Send` there.
    #[cfg(not(target_arch = "wasm32"))]
    Uploaded {
        handle: UploadedTexture,
        /// What the upload occupies, mip chain included - see
        /// `mesh_render::texture::gpu_bytes`.
        gpu_bytes: u64,
        /// Whether it went up as the disc's own blocks.
        block_compressed: bool,
        /// How many of the source's leading mip levels were left out because
        /// the base was wider than the device's `max_texture_dimension_2d` -
        /// **chosen, not measured**, 0 for every texture on a device that
        /// holds it whole.
        dropped_levels: u32,
    },
}

/// A picture the renderer already holds, which only the renderer can open.
///
/// **Shared by `Arc`**, so a texture decoded on the load thread carries its
/// picture to the thread that builds the scene, and the picture lives until the
/// last [`ModelTexture`] naming it drops. `mesh_render` makes one and reads it
/// back by type with [`Self::get`]; nothing in `mesh/` looks inside.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub struct UploadedTexture(std::sync::Arc<dyn std::any::Any + Send + Sync>);

#[cfg(not(target_arch = "wasm32"))]
impl UploadedTexture {
    /// Wraps the renderer's own picture.
    pub fn new<T: std::any::Any + Send + Sync>(picture: T) -> Self {
        Self(std::sync::Arc::new(picture))
    }

    /// The picture as `T`, or `None` for a handle made from another type.
    #[must_use]
    pub fn get<T: std::any::Any>(&self) -> Option<&T> {
        self.0.downcast_ref()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl std::fmt::Debug for UploadedTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UploadedTexture")
    }
}

/// Which way a `.gnf` went: kept as the disc's blocks, decoded to RGBA8 with the
/// disc's own chain, or one of the two reasons it was decoded to RGBA8 and given
/// a synthesised chain instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GnfForm {
    /// A BC7 chain of two levels or more, uploaded as authored.
    Blocks,
    /// The file authors one level only, so there is no chain to keep.
    SingleLevel,
    /// A base level that is not a whole number of 4x4 blocks, which WebGPU
    /// refuses for a compressed texture: the authored levels, decoded.
    Decoded,
    /// [`oag_texture::gnf::Texture::block_levels`] refused it: a corrupt block
    /// in a level, or a file that is not one 2D chain.
    BlocksRefused,
}

/// How many `.gnf` textures of a build took each [`GnfForm`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GnfCounts {
    pub blocks: usize,
    pub single_level: usize,
    pub decoded: usize,
    pub blocks_refused: usize,
}

impl GnfCounts {
    /// Counts one decoded `.gnf`.
    pub fn record(&mut self, form: GnfForm) {
        match form {
            GnfForm::Blocks => self.blocks += 1,
            GnfForm::SingleLevel => self.single_level += 1,
            GnfForm::Decoded => self.decoded += 1,
            GnfForm::BlocksRefused => self.blocks_refused += 1,
        }
    }

    /// The textures given a synthesised chain: everything but the two that keep
    /// the disc's.
    #[must_use]
    pub const fn fell_back(&self) -> usize {
        self.single_level + self.blocks_refused
    }

    /// One clause for a loader report, empty when the build decoded no `.gnf`.
    #[must_use]
    pub fn describe(&self) -> String {
        if self.blocks + self.decoded + self.fell_back() == 0 {
            return String::new();
        }
        format!(
            "; {} .gnf texture(s) kept as BC7 blocks, {} decoded to RGBA8 with the disc's chain \
             (off the block grid), {} decoded to RGBA8 with a synthesised chain \
             ({} single-level, {} refused as blocks)",
            self.blocks,
            self.decoded,
            self.fell_back(),
            self.single_level,
            self.blocks_refused
        )
    }
}

/// A block-compressed texel format, as the disc stores it.
///
/// The three the DXT family covers and the three Wipeout HD ships, and BC7,
/// which the PS4's `.gnf` textures are almost all in; the names are the
/// hardware's rather than the file's, because that is the side this binds to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockFormat {
    /// DXT1: 8 bytes per 4x4 block.
    Bc1,
    /// DXT2/3: 16 bytes, four bits of alpha per texel.
    Bc2,
    /// DXT4/5: 16 bytes, interpolated alpha.
    Bc3,
    /// BC7: 16 bytes, the PS4 Omega Collection's own.
    Bc7,
    /// **Not compressed: one half-float channel**, a level being row-major little-endian IEEE half
    /// bits, one texel to a "block". Omega's panel map, a distance field whose values must stay
    /// floats (an 8-bit copy would quantise its 0.42 range coarser than the field's walls);
    /// uploaded as `R16Float`, its one level, never decoded to RGBA8 (`decode_level` is `None`).
    R16Float,
}

impl BlockFormat {
    /// The one this file format names, or `None` for an uncompressed one.
    #[must_use]
    pub const fn of_gtf(format: oag_texture::gtf::Format) -> Option<Self> {
        match format {
            oag_texture::gtf::Format::Dxt1 => Some(Self::Bc1),
            oag_texture::gtf::Format::Dxt23 => Some(Self::Bc2),
            oag_texture::gtf::Format::Dxt45 => Some(Self::Bc3),
            _ => None,
        }
    }

    /// A level's blocks decoded back to RGBA8 texels, for an adapter without
    /// block compression and for a consumer that reads texels.
    ///
    /// `None` for blocks that stop short of `width` x `height`.
    #[must_use]
    pub fn decode_level(self, blocks: &[u8], width: u32, height: u32) -> Option<Vec<[u8; 4]>> {
        let gtf = match self {
            Self::Bc1 => oag_texture::gtf::Format::Dxt1,
            Self::Bc2 => oag_texture::gtf::Format::Dxt23,
            Self::Bc3 => oag_texture::gtf::Format::Dxt45,
            Self::Bc7 => return oag_texture::gnf::decode_bc7_level(blocks, width, height),
            Self::R16Float => return None,
        };
        // `linear` is inert: the decoder does not consult the flag for a
        // block-compressed format.
        oag_texture::gtf::decode_level(gtf, blocks, width, height, 0, true)
    }

    /// Bytes one 4x4 block occupies ([`Self::R16Float`]: one texel).
    #[must_use]
    pub const fn block_len(self) -> u32 {
        match self {
            Self::R16Float => 2,
            Self::Bc1 => 8,
            Self::Bc2 | Self::Bc3 | Self::Bc7 => 16,
        }
    }
}

/// Downsamples `rgba` into a full mip chain by repeated 2x2 box filtering,
/// down to a 1x1 level.
///
/// Track and ship textures are seen at every distance and grazing angle a
/// chase camera produces; without mips, minification aliases into shimmer
/// that a single sample can't fix. Filtering happens on `Rgba8UnormSrgb`
/// sample data, matching what the sampler itself blends between levels.
pub fn mip_chain(width: u32, height: u32, rgba: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut levels: Vec<(u32, u32, Vec<u8>)> = vec![(width, height, rgba.to_vec())];
    loop {
        let (w, h, data) = levels.last().expect("levels is never empty");
        let (w, h) = (*w, *h);
        if w == 1 && h == 1 {
            break;
        }
        let next_width = (w / 2).max(1);
        let next_height = (h / 2).max(1);
        let mut next = vec![0u8; (next_width * next_height * 4) as usize];
        for y in 0..next_height {
            let y0 = (y * 2).min(h - 1);
            let y1 = (y * 2 + 1).min(h - 1);
            for x in 0..next_width {
                let x0 = (x * 2).min(w - 1);
                let x1 = (x * 2 + 1).min(w - 1);
                for c in 0..4usize {
                    let texel = |sx: u32, sy: u32| data[((sy * w + sx) * 4) as usize + c] as u32;
                    let sum = texel(x0, y0) + texel(x1, y0) + texel(x0, y1) + texel(x1, y1);
                    next[((y * next_width + x) * 4) as usize + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push((next_width, next_height, next));
    }
    levels
}

/// Level `level`'s size, halving `width` x `height` down to 1.
fn level_dims(width: u32, height: u32, level: usize) -> (u32, u32) {
    let shift = level.min(31);
    ((width >> shift).max(1), (height >> shift).max(1))
}

/// The `count` levels a file authors, each decoded by `level`, as
/// [`Texels::Authored`]. No level count past 1x1 is bindable, and a level that
/// will not decode or is the wrong size refuses the whole chain: `None`.
pub(super) fn authored(
    label: &str,
    (width, height): (u32, u32),
    count: usize,
    level: impl Fn(usize) -> Option<Vec<[u8; 4]>>,
) -> Option<Texels> {
    let count = count.min(width.max(height).checked_ilog2()? as usize + 1);
    let levels = (0..count)
        .map(|i| {
            let (w, h) = level_dims(width, height, i);
            level(i)
                .filter(|texels| texels.len() == (w * h) as usize)
                .map(Vec::into_flattened)
        })
        .collect::<Option<Vec<_>>>();
    if levels.is_none() {
        log::debug!("{label}: the authored mip chain does not decode, box-filtering");
    }
    levels.map(Texels::Authored)
}

impl ModelTexture {
    /// Decodes one `.gtf` blob, or says `None` for one this build cannot.
    ///
    /// **A `.gtf` that will not decode draws nothing rather than something.**
    /// `Texture::to_rgba` refuses the RSX's Morton-swizzled layouts and
    /// cubemaps - 53 of the disc's 7,333 files - and a refusal here is an
    /// answer, not a fallback to a stand-in picture.
    ///
    /// **A blob already in DXT blocks keeps them**, with the mip chain the
    /// file authors; see [`Self::gtf_blocks`] for exactly when. Decoding those
    /// to RGBA8 was costing 4.5x the memory for the same picture.
    ///
    /// Lives here rather than beside its first caller because the block/RGBA
    /// choice is a property of [`Texels`], and a second caller now wants it.
    #[must_use]
    pub fn from_gtf(label: &str, blob: &[u8]) -> Option<Self> {
        let parsed = oag_texture::gtf::Gtf::parse(blob).ok()?;
        let texture = parsed.only()?;
        let (width, height) = texture.level_size(0);
        let texels = match Self::gtf_blocks(texture, blob) {
            Some(texels) => texels,
            None => match Self::gtf_authored(label, texture, blob) {
                Some(texels) => texels,
                None => Texels::Rgba8(texture.to_rgba(blob).ok()?.into_flattened()),
            },
        };
        Some(Self {
            label: label.to_string(),
            width,
            height,
            texels,
            // Unmeasured for the decode-and-box-filter fallback: the same gap
            // `mip_count`'s own doc names, just not chased here - this path
            // is HD's, and the thread that measured the PSP one is Pulse's.
            mip_count: None,
            lod_code: 0.0,
        })
    }

    /// Decodes one `.gxt` blob, or `None` for one that will not parse or names a format this
    /// build cannot decode.
    ///
    /// **A `.gxt` that will not decode draws nothing rather than something** - the same rule
    /// [`Self::from_gtf`] applies to a Wipeout HD `.gtf`.
    #[must_use]
    pub fn from_gxt(label: &str, blob: &[u8]) -> Option<Self> {
        let parsed = oag_texture::gxt::Gxt::parse(blob).ok()?;
        let texture = parsed.only()?;
        let base = texture.to_rgba(blob).ok()?.into_flattened();
        let (width, height) = texture.level_size(0);
        // A one-level file has no chain to keep and takes the box filter. No level count
        // past 1x1 is bindable.
        let count = u32::from(texture.mip_levels).min(width.max(height).checked_ilog2()? + 1);
        let texels = if count > 1 {
            let mut levels = texture.lower_levels_rgba(blob);
            levels.truncate(count as usize - 1);
            if levels.len() == count as usize - 1 {
                levels.insert(0, base);
                Texels::Authored(levels)
            } else {
                log::warn!("{label}: the authored mip chain does not decode, box-filtering");
                Texels::Rgba8(base)
            }
        } else {
            Texels::Rgba8(base)
        };
        Some(Self {
            label: label.to_string(),
            width,
            height,
            texels,
            mip_count: None,
            lod_code: 0.0,
        })
    }

    /// A mod's picture for the **colour** texture the disc holds at `path` (ADR-0135), or
    /// `None` with none named. Never asked for a normal map, a lightmap or another data map.
    #[must_use]
    pub fn named(path: &str) -> Option<Self> {
        let image = oag_texture::replacer::named(&oag_texture::replacer::Picture::path(path))?;
        Some(Self::rgba8(
            path.to_string(),
            image.width,
            image.height,
            image.rgba.clone(),
            None,
        ))
    }

    /// Decodes one `.gtf`, `.gxt` or `.gnf` blob by the extension of `label`, or `None` for any
    /// other extension or a blob that will not decode.
    #[must_use]
    pub fn from_container(label: &str, blob: &[u8]) -> Option<Self> {
        use oag_texture::decode::Container;
        match Container::of_name(label)? {
            Container::Gtf => Self::from_gtf(label, blob),
            Container::Gxt => Self::from_gxt(label, blob),
            Container::Gnf => Self::from_gnf(label, blob),
            Container::Mip | Container::Pct => None,
        }
    }

    /// Decodes one `.gnf` blob, or says `None` for one this build cannot.
    ///
    /// **A BC7 or BC1 chain the file authors keeps its blocks**, the way
    /// [`Self::from_gtf`] keeps a DXT one: 1 byte a texel on the CPU and on the
    /// GPU where the decoded picture is 4, and the authored chain in place of a
    /// box-filtered one. The conditions are [`Self::gtf_blocks`]'s: a chain of
    /// two levels or more, and a base on the block grid, which
    /// [`oag_texture::gnf::Texture::block_levels`] adds its own refusals to
    /// (a corrupt block in any level, a file that is not one 2D chain). Any
    /// other texture the decoder accepts falls back to RGBA8, and one it
    /// refuses draws nothing.
    #[must_use]
    pub fn from_gnf(label: &str, blob: &[u8]) -> Option<Self> {
        Self::from_gnf_form(label, blob).map(|(texture, _)| texture)
    }

    /// [`Self::from_gnf`], and which of its four outcomes the file took.
    ///
    /// What a loader counts to say how many textures of a circuit fell back to
    /// RGBA8 with a box-filtered chain, and why - see [`GnfForm`].
    #[must_use]
    pub fn from_gnf_form(label: &str, blob: &[u8]) -> Option<(Self, GnfForm)> {
        let parsed = oag_texture::gnf::Texture::parse(blob).ok()?;
        let format = if parsed.surface_format == oag_texture::gnf::SurfaceFormat::Bc1 {
            BlockFormat::Bc1
        } else {
            BlockFormat::Bc7
        };
        let on_grid = parsed.width.is_multiple_of(4) && parsed.height.is_multiple_of(4);
        let (texels, form) = match parsed.block_levels(blob) {
            Ok(levels) if levels.len() == 1 => (None, GnfForm::SingleLevel),
            Ok(levels) if on_grid => (Some(Texels::Blocks { format, levels }), GnfForm::Blocks),
            Ok(levels) => {
                let decoded = authored(label, (parsed.width, parsed.height), levels.len(), |i| {
                    let (w, h) = level_dims(parsed.width, parsed.height, i);
                    format.decode_level(&levels[i], w, h)
                });
                match decoded {
                    Some(texels) => (Some(texels), GnfForm::Decoded),
                    None => (None, GnfForm::BlocksRefused),
                }
            }
            Err(e) => {
                log::debug!("{label}: no authored chain ({e}), box-filtering");
                (None, GnfForm::BlocksRefused)
            }
        };
        let texels = match texels {
            Some(texels) => texels,
            None => Texels::Rgba8(parsed.decode(blob).ok()?.into_iter().flatten().collect()),
        };
        let texture = Self {
            label: label.to_string(),
            width: parsed.width,
            height: parsed.height,
            texels,
            mip_count: None,
            lod_code: 0.0,
        };
        Some((texture, form))
    }

    /// The disc's own blocks and mip chain, for a texture this can bind
    /// untouched.
    ///
    /// Three conditions, each of which an RGBA path handles instead:
    ///
    /// - a block-compressed format, which is 7,131 of the disc's 7,333 files;
    /// - a chain the file authors (`mip_levels > 1`), because a single-level
    ///   upload would leave the surface with no minification filter at all;
    /// - base dimensions on the block grid, which WebGPU requires of a
    ///   compressed texture and 13 chained files miss.
    ///
    /// A declared pitch keeps its blocks: each level's rows are packed tight
    /// ([`oag_texture::gtf::Texture::level_blocks`]).
    #[must_use]
    pub fn gtf_blocks(texture: &oag_texture::gtf::Texture, blob: &[u8]) -> Option<Texels> {
        let format = BlockFormat::of_gtf(texture.format)?;
        if texture.cubemap || texture.mip_levels < 2 {
            return None;
        }
        let (width, height) = texture.level_size(0);
        if width % 4 != 0 || height % 4 != 0 {
            return None;
        }
        let levels = (0..texture.mip_levels)
            .map(|level| texture.level_blocks(blob, level))
            .collect::<Option<Vec<_>>>()?;
        Some(Texels::Blocks { format, levels })
    }

    /// The disc's own chain decoded to RGBA8, for a `.gtf` that
    /// [`Self::gtf_blocks`] cannot bind: a non-block format, or blocks off the
    /// 4x4 grid. `None` leaves the caller to box-filter the base: a single-level
    /// file, a cubemap, or a level that will not decode
    /// (`docs/formats/gtf.md`, "The mip chain is the disc's").
    #[must_use]
    pub fn gtf_authored(
        label: &str,
        texture: &oag_texture::gtf::Texture,
        blob: &[u8],
    ) -> Option<Texels> {
        if texture.cubemap || texture.mip_levels < 2 {
            return None;
        }
        authored(
            label,
            texture.level_size(0),
            usize::from(texture.mip_levels),
            |i| texture.level_to_rgba(blob, i as u8).ok(),
        )
    }

    /// One already-decoded RGBA8 texture.
    ///
    /// `mip_count` is the source asset's own declared depth, where the caller
    /// knows it - see [`Self::mip_count`]'s doc for what a `Some` changes and
    /// why every other call site still passes `None`.
    #[must_use]
    pub fn rgba8(
        label: String,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        mip_count: Option<u32>,
    ) -> Self {
        Self {
            label,
            width,
            height,
            texels: Texels::Rgba8(rgba),
            mip_count,
            lod_code: 0.0,
        }
    }

    /// One PSP `.vex` texture with the levels the disc authors, base first.
    #[must_use]
    pub fn chain(label: String, width: u32, height: u32, levels: Vec<Vec<u8>>) -> Self {
        Self {
            label,
            width,
            height,
            texels: Texels::Chain(levels),
            mip_count: None,
            lod_code: 0.0,
        }
    }

    /// A texture pack's picture in place of a PSP `.vex` texture that is `original` pixels with
    /// `mip_count` levels, in the same form the disc's own would have taken: a
    /// [`Texels::Chain`] when `chained` (so the model's slope level selection stays on for
    /// every slot, as it is for the disc's), else straight RGBA8.
    ///
    /// The picture is some multiple of the original, and a level's footprint on screen is
    /// what the original's levels were chosen for, so the chain gains the levels the scale
    /// adds: the deepest level is as small on screen as the original's was.
    #[must_use]
    pub fn replaced(
        label: String,
        image: &oag_texture::replacer::Image,
        original: (u32, u32),
        mip_count: u8,
        chained: bool,
    ) -> Self {
        let scale = (image.width / original.0.max(1)).max(1);
        let levels = u32::from(mip_count.max(1)) + scale.ilog2();
        if !chained {
            return Self::rgba8(
                label,
                image.width,
                image.height,
                image.rgba.clone(),
                Some(levels),
            );
        }
        let chain = mip_chain(image.width, image.height, &image.rgba)
            .into_iter()
            .take(levels as usize)
            .map(|(_, _, rgba)| rgba)
            .collect();
        Self::chain(label, image.width, image.height, chain)
    }

    /// Bytes of texel data this texture holds on the CPU.
    #[must_use]
    pub fn cpu_bytes(&self) -> u64 {
        match &self.texels {
            Texels::Rgba8(rgba) => rgba.len() as u64,
            Texels::Chain(levels) | Texels::Authored(levels) => {
                levels.iter().map(|level| level.len() as u64).sum()
            }
            Texels::Blocks { levels, .. } => levels.iter().map(|level| level.len() as u64).sum(),
            #[cfg(not(target_arch = "wasm32"))]
            Texels::Uploaded { .. } => 0,
        }
    }

    /// This picture with `texel` applied to every texel of every level the disc
    /// authors, under `label`. A picture with no authored chain keeps one level,
    /// for the renderer to filter; `None` for one whose texels cannot be read.
    ///
    /// For a composite a fragment program computes per sample: minifying the
    /// result by the disc's levels is what the original did to the inputs.
    #[must_use]
    pub(crate) fn mapped(&self, label: String, texel: impl Fn([u8; 4]) -> [u8; 4]) -> Option<Self> {
        let map = |rgba: &[u8]| -> Vec<u8> {
            rgba.as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&t| texel(t))
                .collect()
        };
        let texels = match &self.texels {
            Texels::Authored(levels) | Texels::Chain(levels) if levels.len() > 1 => {
                Texels::Authored(levels.iter().map(|l| map(l)).collect())
            }
            Texels::Blocks { format, levels } if levels.len() > 1 => {
                authored(&label, (self.width, self.height), levels.len(), |i| {
                    let (w, h) = level_dims(self.width, self.height, i);
                    format.decode_level(&levels[i], w, h)
                })
                .and_then(|decoded| match decoded {
                    Texels::Authored(levels) => {
                        Some(Texels::Authored(levels.iter().map(|l| map(l)).collect()))
                    }
                    _ => None,
                })
                .or_else(|| Some(Texels::Rgba8(map(&self.to_rgba()?))))?
            }
            _ => Texels::Rgba8(map(&self.to_rgba()?)),
        };
        Some(Self {
            label,
            width: self.width,
            height: self.height,
            texels,
            mip_count: None,
            lod_code: 0.0,
        })
    }

    /// The base level as RGBA8, or `None` for one still in its blocks or
    /// already uploaded.
    ///
    /// For a consumer that reads texels on the CPU rather than binding them and
    /// knows it is holding a decoded one - the HUD's sight sheet is the only
    /// one, and every texture it reads is a PSP `.vex`, which never takes the
    /// block path. [`Self::to_rgba`] is the one that decodes.
    #[must_use]
    pub fn rgba(&self) -> Option<&[u8]> {
        match &self.texels {
            Texels::Rgba8(rgba) => Some(rgba),
            Texels::Chain(levels) | Texels::Authored(levels) => levels.first().map(Vec::as_slice),
            Texels::Blocks { .. } => None,
            #[cfg(not(target_arch = "wasm32"))]
            Texels::Uploaded { .. } => None,
        }
    }

    /// The base level as RGBA8, decoding the disc's blocks if that is what it
    /// holds.
    ///
    /// For a consumer that has to read texels whatever form they arrived in -
    /// the `hd_*` probes under `crates/render/examples`, which measure a
    /// texture's own colours rather than binding it. Allocates only on the
    /// block path; `None` there for a layout
    /// [`oag_texture::gtf::decode_level`] refuses.
    #[must_use]
    pub fn to_rgba(&self) -> Option<std::borrow::Cow<'_, [u8]>> {
        match &self.texels {
            Texels::Rgba8(rgba) => Some(std::borrow::Cow::Borrowed(rgba)),
            Texels::Chain(levels) | Texels::Authored(levels) => {
                levels.first().map(|l| std::borrow::Cow::Borrowed(&l[..]))
            }
            #[cfg(not(target_arch = "wasm32"))]
            Texels::Uploaded { .. } => None,
            Texels::Blocks { format, levels } => {
                let decoded = format.decode_level(levels.first()?, self.width, self.height)?;
                Some(std::borrow::Cow::Owned(
                    decoded.into_iter().flatten().collect(),
                ))
            }
        }
    }
}

impl ModelTexture {
    /// This texture's name and size with none of its texels.
    ///
    /// What a [`Model`](super::Model) keeps in a slot once the GPU holds the
    /// picture: `label` and the dimensions stay for anything that reports on the
    /// slot, and [`Self::cpu_bytes`] reads 0.
    #[must_use]
    pub fn released(&self) -> Self {
        Self {
            label: self.label.clone(),
            width: self.width,
            height: self.height,
            // An uploaded texture holds no texels to drop, and its view is the
            // one thing the uploader still needs from the stub.
            texels: match &self.texels {
                #[cfg(not(target_arch = "wasm32"))]
                Texels::Uploaded { .. } => self.texels.clone(),
                _ => Texels::Rgba8(Vec::new()),
            },
            mip_count: self.mip_count,
            lod_code: self.lod_code,
        }
    }
}

impl super::Model {
    /// Drops the CPU copy of every texture, keeping each slot occupied.
    ///
    /// **Call it once the model has been uploaded** (`mesh_render::build`):
    /// after that the texels exist on the GPU and the model only needs the slot
    /// to say a texture was decoded there. Left alone, a model keeps its whole
    /// decoded set alive for the life of the race - Tech De Ra's was 2.3 GiB of
    /// BC7 blocks a second time, and 6.8 GiB before those were passed through.
    /// A slot stays `Some` so every count and `all(is_none)` check a caller
    /// makes still reads what it did; a texture another owner still holds
    /// (`Arc`) is freed when that owner lets go.
    pub fn release_texels(&mut self) {
        let release = |slots: &mut TextureSlots| {
            let mut stubs: std::collections::HashMap<usize, std::sync::Arc<ModelTexture>> =
                std::collections::HashMap::new();
            for slot in slots.iter_mut().flatten() {
                let key = std::sync::Arc::as_ptr(slot) as usize;
                *slot = stubs
                    .entry(key)
                    .or_insert_with(|| std::sync::Arc::new(slot.released()))
                    .clone();
            }
        };
        release(&mut self.textures);
        release(&mut self.lightmaps);
        release(&mut self.pad_masks);
        release(&mut self.wave_maps);
        release(&mut self.fifth_maps);
        release(&mut self.sixth_maps);
    }
}

/// Writes into every vertex the level selection of the texture `draws` of `model`
/// bind over it ([`crate::mesh::ModelTexture::lod_code`], `GpuVertex::texcoord2.y`).
///
/// Per draw rather than per vertex at decode, because an extra pass redraws the
/// same vertices under its own texture, which the GE selects by that texture's
/// bind list.
pub fn assign_lod_codes<'a>(
    textures: &TextureSlots,
    indices: &[u32],
    vertices: &mut [super::GpuVertex],
    draws: impl IntoIterator<Item = &'a super::DrawCall>,
) {
    for draw in draws {
        let code = draw
            .texture
            .and_then(|slot| textures.get(slot))
            .and_then(Option::as_ref)
            .map_or(0.0, |texture| texture.lod_code);
        for &index in indices
            .get(draw.range.start as usize..draw.range.end as usize)
            .unwrap_or_default()
        {
            if let Some(vertex) = vertices.get_mut(index as usize) {
                vertex.texcoord2[1] = code;
            }
        }
    }
}

#[cfg(test)]
mod tests;
