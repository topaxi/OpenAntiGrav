//! Which of Omega's materials light a `NOVAColor` vertex, read off the material's own programs.
//!
//! Every circuit material compiles a vertex program that curves `NOVAColor`, but the emissive,
//! sign and video-screen families' pixel programs read no light at all, and there the curved
//! value is never consumed. A vertex-lit surface's pixel program takes the sun and declares
//! neither `constantAmbientColour` nor the lightmap or its Nova triple
//! (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`, "The vertex-lit permutation").

use oag_rcs::gcn::{self, Stage};
use oag_rcs::rcsmodel::psp2;

use crate::mesh::rcs::Textures;

/// Per material, whether a `NOVAColor` vertex of it is lit by that colour. On Vita every material
/// is taken (`docs/formats/2048-material-params.md`, "Vertex-lit and lightmapped combines").
pub(super) fn plan(decoded: &psp2::Model, ps4: bool, textures: Textures<'_>) -> Vec<bool> {
    decoded
        .materials
        .iter()
        .map(|material| !ps4 || textures(&material.name).is_some_and(|file| has_lit_pixel(&file)))
        .collect()
}

/// Whether a material file has the vertex-lit pixel program.
fn has_lit_pixel(file: &[u8]) -> bool {
    gcn::scan(file).iter().any(|(_, program)| {
        let Ok(program) = program else {
            return false;
        };
        let Ok(reflection) = &program.reflection else {
            return false;
        };
        program.stage == Stage::Pixel
            && program.names_constant("liveLighting0diffuse")
            && !program.names_constant("constantAmbientColour")
            && !program.names_constant("novaScaleBiasPower")
            && !reflection
                .samplers
                .iter()
                .any(|s| s.name == "lightmapSampler")
    })
}

/// Whether every picture program of a material file takes the fog and nothing else: signs,
/// billboards, emissive textures and video screens, `rgb = picture` under fog with no light
/// (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`, "The fog-only pictures"). The Zone
/// permutations and the passes that sample only the lightmap or shadow map are not pictures.
pub(super) fn reads_only_fog(file: &[u8]) -> bool {
    let mut pictures = 0;
    for (_, program) in gcn::scan(file).iter() {
        let Ok(program) = program else {
            continue;
        };
        let Ok(reflection) = &program.reflection else {
            continue;
        };
        if program.stage != Stage::Pixel
            || !reflection.constants.iter().any(|c| c.name == "fogColour")
            || reflection
                .samplers
                .iter()
                .all(|s| s.name == "lightmapSampler" || s.name == "shadowMapSampler")
            || reflection
                .constants
                .iter()
                .any(|c| c.name.starts_with("zone"))
        {
            continue;
        }
        if reflection
            .constants
            .iter()
            .any(|c| c.name != "fogColour" && c.name != "fadeResCoeffs")
        {
            return false;
        }
        pictures += 1;
    }
    pictures > 0
}
