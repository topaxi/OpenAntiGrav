//! The sky reflection map of a 2048 or Omega model.
//!
//! **2048** ships it baked: `skyParaboloid.gxt` beside the circuit's `track.rcsmodel`, 512x256, the
//! dual-paraboloid layout `paraboloidReflectionTex` is read in. Only a model with a
//! reflective window loads it ([`super::window_glass`]).
//!
//! **Omega**: the circuit's `skyCube.gnf`, which the circuit loader opens beside
//! `skycube.rcsmodel` and binds as `cubeReflectionTex`
//! (`docs/ghidra/functions/ps4-omega-eu/panel-displacement.md`, "The CPU side" and
//! "`skyCube.gnf`"). Four cubes, each one blur step past the last, become the four levels of a
//! [`crate::mesh::sky_paraboloid`] map on the scene's sky binding, which the panel-map road reads
//! at `lod = 2 * Blurrines` ([`super::panel_map`]).
//!
//! **Read at a coarse level, chosen, not measured**: cube `k` at mip `2 + k` (256 texels a face for
//! the sharp cube), which oversamples each level of the 512x256 map about twice; the original
//! samples the 1024 face at the level its derivatives pick.

use std::sync::Arc;

use crate::mesh::rcs::Textures;
use crate::mesh::sky_paraboloid;

/// The cubes `skyCube.gnf` holds, and the mip each is read at.
const CUBES: u32 = 4;
const FIRST_LEVEL: u32 = 2;

/// The map for a PS4 `skycube.rcsmodel` named `label`; `None` for any other model or a file that
/// does not read.
pub(super) fn load(label: &str, ps4: bool, textures: Textures<'_>) -> Option<Arc<Vec<u8>>> {
    let (dir, file) = label.rsplit_once(['/', '\\'])?;
    if !ps4 || !file.eq_ignore_ascii_case("skycube.rcsmodel") {
        return None;
    }
    let blob = textures(&format!("{dir}/skyCube.gnf"))?;
    let texture = oag_texture::gnf::Texture::parse(&blob).ok()?;
    let cubes = (0..CUBES)
        .map(|cube| texture.cube_faces(&blob, FIRST_LEVEL + cube, cube).ok())
        .collect::<Option<Vec<_>>>()?;
    let side = (texture.width >> FIRST_LEVEL).max(1);
    Some(Arc::new(sky_paraboloid::from_cubes(&cubes, side)))
}

/// The map 2048 ships beside a circuit's model `label`; `None` where there is none or it does not
/// read.
///
/// The programs add the map's texels as stored, without squaring them as they square their
/// pictures, and the scene binds it sRGB-decoded, so the stored texels are written back encoded.
pub(super) fn baked(label: &str, textures: Textures<'_>) -> Option<Arc<Vec<u8>>> {
    let (dir, _) = label.rsplit_once(['/', '\\'])?;
    let path = format!("{dir}/skyParaboloid.gxt");
    let blob = textures(&path)?;
    let picture = oag_texture::decode::decode_named(&path, &blob).ok()?;
    let (width, height) = (picture.width as usize, picture.height as usize);
    if (width, height)
        != (
            sky_paraboloid::SIZE.0 as usize,
            sky_paraboloid::SIZE.1 as usize,
        )
    {
        return None;
    }
    let row = width * 4;
    let mut rows: Vec<&[u8]> = picture.rgba.chunks_exact(row).collect();
    if picture.bottom_up {
        rows.reverse();
    }
    let mut map = program_rows(&rows);
    for texel in map.as_chunks_mut::<4>().0 {
        for channel in &mut texel[..3] {
            *channel = srgb_encode(*channel);
        }
    }
    Some(Arc::new(map))
}

/// The map re-ordered so the shader's row `0.5 - 0.5 * y` holds the row the window programs
/// sample: their vertical coordinate is the reflected `y` itself, repeating
/// (`docs/formats/2048-material-params.md`, "The reflective windows"). Each `y` gets one row of
/// the source, so half its vertical resolution is lost.
fn program_rows(rows: &[&[u8]]) -> Vec<u8> {
    let height = rows.len();
    let mut map = Vec::with_capacity(height * rows.first().map_or(0, |r| r.len()));
    for j in 0..height {
        let y = 1.0 - 2.0 * (j as f32 + 0.5) / height as f32;
        let at = (y.rem_euclid(1.0) * height as f32) as usize;
        map.extend_from_slice(rows[at.min(height - 1)]);
    }
    map
}

/// The sRGB byte that decodes to the linear value `stored / 255`.
fn srgb_encode(stored: u8) -> u8 {
    let linear = f32::from(stored) / 255.0;
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::program_rows;

    #[test]
    fn the_shaders_row_holds_the_row_the_program_samples() {
        let source: Vec<Vec<u8>> = (0..256)
            .map(|r| vec![u8::try_from(r).unwrap(); 4])
            .collect();
        let rows: Vec<&[u8]> = source.iter().map(Vec::as_slice).collect();
        let map = program_rows(&rows);
        let row = |j: usize| map[j * 4];
        // The shader reads `0.5 - 0.5 y`; the program samples `v = y`, repeating.
        assert_eq!(row(64), 127, "y just under +0.5 samples the middle row");
        assert_eq!(row(192), 127, "y just over -0.5 wraps to the middle row");
        assert_eq!(row(0), 255, "y just under 1 samples the last row");
    }
}
