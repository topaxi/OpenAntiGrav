//! `--glow`: a hull's absorb and LeachBeam overlay as a pack of its own, beside the hull's.
//! It holds the meshes the overlay covers (`oag_fx::hull_overlay::overlaid_meshes`), their
//! texture coordinates the desktop's projection, and both overlays' textures, the absorb's
//! first (`oag_raceplay::craft_glow::Overlay::ALL`). Which craft wears one, how strongly and
//! where its texture has slid to are the race's, at draw time.

use std::ops::Range;

use anyhow::{Context as _, Result};
use oag_console_pack as pack;
use oag_core::math::Vec3;
use oag_fx::hull_overlay;
use oag_mesh::mesh::Model;

use crate::{Texture, tile};

pub struct Glow {
    covered: Vec<Range<u32>>,
    scale: f32,
}

impl Glow {
    /// Loads the overlay reusing an already-opened archive set.
    pub fn load_with(
        archives: &mut oag_assets::Archives,
        title: &'static oag_title::Title,
        blob: &[u8],
        model: &Model,
    ) -> Result<(Self, Vec<Texture>)> {
        let covered = hull_overlay::overlaid_meshes(model, blob)
            .context("the hull's meshes do not match its file")?;
        let scale = hull_overlay::projection_scale(blob).context("the hull has no one scale")?;
        let mut report = Vec::new();
        let art = oag_raceplay::craft_fx::hull_overlay_art(archives, title, &mut report);
        let worn = oag_raceplay::craft_glow::overlays_worn(title);
        report.iter().for_each(|line| say!("{line}"));
        // The absorb one is first, so a title without the second keeps its place.
        let textures = art
            .into_iter()
            .zip(worn)
            .filter(|(_, worn)| *worn)
            .map(|(art, _)| {
                let art = art.context("an overlay's texture is not on the disc")?;
                let (width, height) = (art.width as usize, art.height as usize);
                anyhow::ensure!(
                    width.is_power_of_two() && height.is_power_of_two() && width.min(height) >= 8,
                    "an overlay texture of {width}x{height}"
                );
                // The texels are premultiplied and opaque or black, so no alpha is kept.
                let format = pack::PicaFormat::Rgb565;
                Ok(Texture {
                    width: width as u16,
                    height: height as u16,
                    format,
                    lod_code: 0.0,
                    levels: vec![tile(width, height, &art.rgba, format)],
                    rgba: vec![art.rgba],
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok((Self { covered, scale }, textures))
    }

    /// The overlay of `model`, built from the file `blob`; its textures, in `Overlay::ALL`
    /// order, come with it. `spec` is `<image>:<archive>`.
    pub fn load(spec: &str, blob: &[u8], model: &Model) -> Result<(Self, Vec<Texture>)> {
        let image = spec.rsplit_once(':').map_or(spec, |(image, _)| image);
        let mut opened = oag_source::title::open_source(image, Vec::new(), Vec::new())?;
        Self::load_with(&mut opened.archives, opened.title, blob, model)
    }

    /// Whether the overlay covers the draw whose first vertex is `index`.
    pub fn covers(&self, index: u32) -> bool {
        self.covered.iter().any(|range| range.contains(&index))
    }

    /// Where a vertex standing at `position` samples.
    pub fn texcoord(&self, position: [f32; 3]) -> [f32; 2] {
        hull_overlay::texcoord(Vec3::from_array(position) / self.scale)
    }
}
