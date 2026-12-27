//! Pulse's caustic pass: reading the sixteen ripple frames for a circuit whose `.vex` flags
//! batches for it (`oag_mesh::mesh::caustic_pass`).

use std::sync::Arc;

use oag_mesh::mesh::ModelTexture;
use oag_mesh::mesh::caustic_pass::{self, FRAMES};
use oag_mesh::mesh::texlod_code::TEXLOD_CODE_OFFSET;
use oag_mesh_render::mesh_render::texlod::PSP_TEXLOD_FRAME;

use super::Loaded;

/// Reads one frame as a model texture: by its `.mip` name, then the PS2 disc's `.pct` rewrite of it
/// (`Texture_FindOrLoad`).
fn frame(archives: &mut oag_assets::Archives, index: usize) -> Result<Arc<ModelTexture>, String> {
    let name = caustic_pass::frame_name(index);
    let blob = archives
        .read_name(&name)
        .or_else(|first| {
            oag_formats::wad::ps2_texture_name(&name)
                .map_or(Err(first), |ps2| archives.read_name(&ps2))
        })
        .map_err(|e| format!("{name}: {e}"))?;
    let picture = oag_texture::decode::decode_sniffed(&blob).map_err(|e| format!("{name}: {e}"))?;
    Ok(Arc::new(ModelTexture {
        label: name,
        width: picture.width,
        height: picture.height,
        texels: oag_mesh::mesh::Texels::Rgba8(picture.rgba),
        mip_count: None,
        lod_code: 0.0,
    }))
}

/// Frame `index` among the circuit's own embedded textures, which is where Pure keeps them: the
/// `.vex` embeds `Z:\\data\\Tex\\caustics\\save.NN.tga` and a model texture's label is the file
/// name alone (`docs/ghidra/functions/psp-pure-usa/caustic-pass.md`).
fn embedded_frame(
    textures: &[Option<Arc<ModelTexture>>],
    index: usize,
) -> Option<Arc<ModelTexture>> {
    let wanted = format!("save.{:02}.tga", index * 2 + 1);
    textures
        .iter()
        .flatten()
        .find(|t| t.label.eq_ignore_ascii_case(&wanted))
        .cloned()
}

/// The GE's `TEXLEVEL` bias at the pass's redraws, sixteenths of a level: `0x2a0002`, slope mode,
/// on every one of the 150 of a Vineta K frame
/// (`docs/ghidra/functions/psp-pure-usa/caustic-pass.md`, "The texture level").
const LEVEL_BIAS_SIXTEENTHS: f32 = 42.0;

/// What [`caustic_pass::Caustic::level_code`] holds for `frames`: the register's bias, carried as
/// a Pulse texture's own bias is, so it follows the camera's term as theirs does. Zero for
/// frames with no chain of their own (the PS2 disc's), which have no level to choose.
fn level_code(frames: &[Arc<ModelTexture>]) -> f32 {
    let chained = frames
        .iter()
        .all(|f| matches!(f.texels, oag_mesh::mesh::Texels::Chain(_)));
    if !chained {
        return 0.0;
    }
    // Half a sixteenth above, so the shader's cut to sixteenths lands on the register's value.
    TEXLOD_CODE_OFFSET + (LEVEL_BIAS_SIXTEENTHS + 0.5) / 16.0 - PSP_TEXLOD_FRAME
}

/// Gives the circuit's flagged batches their frames, or drops them. Silent for a circuit that
/// flags none; otherwise the loader report says what was drawn, or why nothing is. `enabled` is
/// the geometry being the `.vex`'s and the player's `graphics.water` not being `off`; the title's rule
/// is read here.
pub(super) fn attach(
    loaded: &mut Loaded,
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    enabled: bool,
) {
    if loaded.track_model.caustic.draws.is_empty() {
        return;
    }
    let enabled = enabled && title.looks.track_caustic.applies(archives.layout.platform);
    if enabled {
        let found: Result<Vec<Arc<ModelTexture>>, String> = (0..FRAMES)
            .map(|i| {
                frame(archives, i)
                    .or_else(|first| embedded_frame(&loaded.track_model.textures, i).ok_or(first))
            })
            .collect();
        match found {
            Ok(frames) => {
                loaded.track_model.caustic.level_code = level_code(&frames);
                loaded.track_model.caustic.frames = frames;
            }
            Err(e) => loaded.report.push(format!(
                "caustic pass: not drawn, a frame did not load ({e})"
            )),
        }
    }
    let line = match caustic_pass::build(&loaded.track_model) {
        Some(pass) => format!(
            "caustic pass: {} batches drawn over {FRAMES} frames ({} of them blended), {} left \
             undrawn (animated nodes)",
            pass.per_frame,
            pass.per_frame - pass.blended_from,
            pass.skipped
        ),
        None if enabled => format!(
            "caustic pass: none drawn of {} flagged batches",
            loaded.track_model.caustic.draws.len()
        ),
        None => format!(
            "caustic pass: off, {} flagged batches left as the surface draws them",
            loaded.track_model.caustic.draws.len()
        ),
    };
    loaded.report.push(line);
    if loaded.track_model.caustic.frames.is_empty() {
        loaded.track_model.caustic.draws.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shader's own arithmetic (`texture_lod.wesl`, `ge_level`) over the code, at the
    /// reference camera: the register's 42 sixteenths, `log2(2 w / 256) + 2.625`.
    #[test]
    fn chained_frames_take_the_registers_bias_and_a_single_level_takes_none() {
        let chain = Arc::new(ModelTexture::chain("f".into(), 2, 2, vec![vec![0; 16]]));
        let code = level_code(&[chain]);
        let bias =
            ((code - TEXLOD_CODE_OFFSET + PSP_TEXLOD_FRAME).clamp(-8.0, 7.5) * 16.0).trunc() / 16.0;
        assert_eq!(bias, 2.625);
        let single = Arc::new(ModelTexture::rgba8("f".into(), 1, 1, vec![255; 4], None));
        assert_eq!(level_code(&[single]), 0.0);
    }
}
