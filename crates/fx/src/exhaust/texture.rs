//! [`FlareTexture`]: the pixels the exhaust pipeline draws with.
//!
//! Split out of `exhaust.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py` when the ribbon grew a second texture; the
//! struct and its `placeholder` are a move, and only `bind` in `oag_fx_render::texture`
//! changed.

/// An RGBA8 image for the flare, with its dimensions.
///
/// A plain struct rather than a borrow of `oag_formats`' type, so this crate
/// does not depend on the texture decoders for the exhaust: the
/// caller decodes the `.mip` and hands the pixels over.
#[derive(Debug, Clone, PartialEq)]
pub struct FlareTexture {
    /// Width in texels.
    pub width: u32,
    /// Height in texels.
    pub height: u32,
    /// `width * height * 4` bytes, RGBA8.
    pub rgba: Vec<u8>,
    /// The levels the file authors below [`Self::rgba`], largest first; empty where it
    /// authors none or the title samples the base alone.
    pub mips: Vec<Vec<u8>>,
    /// The title's sampler LOD bias, in levels. `0`, every title but one whose loader
    /// biases its textures, samples [`Self::rgba`] alone and leaves [`Self::mips`] unused.
    pub lod_bias: f32,
}

impl FlareTexture {
    /// The mean colour of the texels, `0..1`, weighted by their alpha. White for a texture with
    /// no coverage at all, which carries no hue.
    #[must_use]
    pub fn mean_rgb(&self) -> [f32; 3] {
        let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
        for texel in self.rgba.as_chunks::<4>().0 {
            let alpha = f32::from(texel[3]);
            for (c, total) in sum.iter_mut().enumerate() {
                *total += f32::from(texel[c]) * alpha;
            }
            weight += alpha;
        }
        if weight > 0.0 {
            sum.map(|c| c / weight / 255.0)
        } else {
            [1.0; 3]
        }
    }

    /// A soft radial glow, for when the disc's own texture is unavailable.
    ///
    /// Used by tests and by the headless capture path. **Not** a silent
    /// substitute in the game: the caller reports a missing archive entry rather
    /// than quietly drawing this, because a stand-in that looks plausible is how
    /// a decode failure survives review.
    #[must_use]
    pub fn placeholder(size: u32) -> Self {
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        let centre = (size as f32 - 1.0) / 2.0;
        for y in 0..size {
            for x in 0..size {
                let dx = (x as f32 - centre) / centre;
                let dy = (y as f32 - centre) / centre;
                // Squared falloff, so the edge reaches zero rather than clipping.
                let d = (dx * dx + dy * dy).sqrt().min(1.0);
                let a = (1.0 - d) * (1.0 - d);
                rgba.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
            }
        }
        Self {
            width: size,
            height: size,
            rgba,
            mips: Vec::new(),
            lod_bias: 0.0,
        }
    }
}
