//! Which of a circuit's mesh objects a craft's sun-occlusion map may be drawn from, in the
//! order the original draws them (2048's container).
//!
//! `Environment_Load` (`0x8102f6d0`) flags each mesh object by substrings of its shape name and
//! `FUN_8103ff9a` keeps, once per load, the objects flagged `wohdtrack` and none of
//! `weapon_pad`, `speedup_pad`, `wohdmeshreflect` or `wohdmeshrefract`, in table order. Per
//! craft, `ShipSunOcclusion_RenderForShip` (`0x8102d748`) walks that list, keeps an object whose
//! bounding sphere satisfies `|cross(centre - craft, sun)|^2 <= r^2 + 100`, and draws its
//! lightmapped submeshes in the object's own submesh order
//! (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "Which sub-meshes the pass draws").

use oag_rcs::rcsmodel::psp2::nodes::Scene;

/// One mesh object the pass may draw: its index (the [`super::DrawCall::chunk`] its submeshes
/// carry) and its authored bounding sphere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunOcclusionChunk {
    /// The mesh object's index in the model's table.
    pub chunk: u32,
    /// The sphere's centre, in the model's space.
    pub centre: [f32; 3],
    /// The sphere's radius.
    pub radius: f32,
}

/// Whether the original's sun-occlusion list keeps a mesh object of this shape name.
///
/// The name tests are case-insensitive substring matches (each byte `| 0x20` on both sides):
/// `wohdtrack` sets bit `0x1`, `weapon_pad` `0x2`, `speedup_pad` `0x4`, `wohdmeshreflect`
/// `0x10`, `wohdmeshrefract` `0x20`, and the list keeps `0x1` without any of `0x36`. The other
/// names it tests (`shellgeometry`, `wohdsecondaryfog`, the four weapon-pad kinds, `billboard`)
/// set bits the list does not test.
#[must_use]
pub fn keeps(shape: &str) -> bool {
    let name = shape.to_ascii_lowercase();
    name.contains("wohdtrack")
        && ![
            "weapon_pad",
            "speedup_pad",
            "wohdmeshreflect",
            "wohdmeshrefract",
        ]
        .iter()
        .any(|refused| name.contains(refused))
}

/// The mesh objects of `scene` the pass may draw, in table order. Empty where the scene's
/// spheres are not read (a PS4 file), so the caller falls back to its own selection.
#[must_use]
pub fn chunks(scene: &Scene) -> Vec<SunOcclusionChunk> {
    scene
        .meshes
        .iter()
        .enumerate()
        .filter(|(_, mesh)| keeps(&mesh.name))
        .filter_map(|(index, mesh)| {
            let [x, y, z, radius] = mesh.sphere?;
            Some(SunOcclusionChunk {
                chunk: u32::try_from(index).ok()?,
                centre: [x, y, z],
                radius,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_keeps_wohdtrack_shapes_and_refuses_pads_and_the_reflect_and_refract_meshes() {
        assert!(keeps("wohdtrack_000Shape1"));
        assert!(keeps("|group|WOHDTRACK_Part17_3_2_Shape3"));
        assert!(!keeps("wohdtrack_weapon_padShape"));
        assert!(!keeps("wohdtrack_speedup_pad1Shape"));
        assert!(!keeps("wohdtrack_wohdmeshreflectShape"));
        assert!(!keeps("wohdtrack_wohdmeshrefractShape"));
        assert!(!keeps("TRACK_0Shape"));
        assert!(!keeps("wohdscenery_12Shape"));
        // Bits the list does not test leave it kept.
        assert!(keeps("wohdtrack_shellgeometryShape"));
    }
}
