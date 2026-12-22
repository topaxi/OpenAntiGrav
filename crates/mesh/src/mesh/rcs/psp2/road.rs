//! Which shapes are road surface, for the Zone recolour and the Zone stage's Track fog, and which
//! are fins.

use super::zone_tags;
use crate::mesh::Model;
use oag_rcs::rcsmodel::psp2;

/// Whether a mesh object's Maya shape name says it is track surface: `wohdtrackShape`,
/// `TRACK_0Shape`, `TRACK_Shape`, any shape with `track` in its name.
///
/// **Chosen, not measured.** HD authors "this chunk is track surface" as a bit of
/// the chunk's render-block record (`oag_rcs::rcsmodel::Mesh::is_track`), which a
/// Zone race reads to publish the `Track` colour group and `zoneModeTrack<n>`
/// instead of the `Scene` ones. 2048 and Omega set that bit from a narrower name,
/// `is_flagged_road`'s; an Omega circuit that borrows HD's Zone recolour still takes this
/// wider one (`docs/rendering/hd-zone-recolour.md`, "On 2048's container").
#[must_use]
pub fn is_track_shape(name: &str) -> bool {
    name.to_ascii_lowercase().contains("track")
}

/// Whether the original flags a mesh object as road: its name contains `wohdtrack` in any case
/// (`Environment_Load`, 2048 `0x8102f6d0`, Omega `0x015fb4c0`; bit `0x1` of the instance record).
pub(super) fn is_flagged_road(name: &str) -> bool {
    name.to_ascii_lowercase().contains("wohdtrack")
}

/// Which shapes take the road's role (`slots::ZONE_TRACK`). `by_flag` is the original's own
/// test: `Environment_Load` (`0x8102f5d8`) sets bit `0x1` of a mesh instance whose name contains
/// `wohdtrack` in any case, and the technique pick draws those with `ZoneTrack2048` on a
/// `trackZone` model (`docs/rendering/2048-zone-growing.md`) and with `ZoneDirectionalTrack` on
/// an HD-lineage circuit (`docs/ghidra/functions/vita-2048-eu-v104/zone-surface-light.md`).
/// The caps of Vineta K's walls are `TRACK_<n>Shape<n>`, without the prefix, and are scenery.
pub(super) fn is_road(name: &str, by_flag: bool) -> bool {
    if by_flag {
        is_flagged_road(name)
    } else {
        is_track_shape(name)
    }
}

/// Whether a shape is a `trackZone` model's fins: quads standing on the scenery that the
/// original draws with `ZoneFin2048`, additive and lifted only where a wave's front passes
/// (`Environment_Load` sets `0x800` on `shellgeometry`,
/// `docs/rendering/2048-zone-growing.md`, "The fins").
pub(super) fn is_fin(name: &str) -> bool {
    name.to_ascii_lowercase().contains("shellgeometry")
}

/// Whether a submesh belongs to a fin shape.
pub(super) fn is_fin_of(decoded: &psp2::Model, submesh: &psp2::SubMesh) -> bool {
    submesh
        .mesh
        .and_then(|m| decoded.scene.meshes.get(m))
        .is_some_and(|m| is_fin(&m.name))
}

/// A fin vertex's `texcoord2`: the dataset's lift in `x`, its height ramp in `y` offset by
/// [`zone_tags::ZONE_FIN_LANE`], which is what marks the vertex a fin to the shader.
pub(super) fn fin_texcoord2(fin: bool, submesh: &psp2::SubMesh, i: usize) -> Option<[f32; 2]> {
    let [lift, ramp, _] = *submesh.zone_dataset.get(i).filter(|_| fin)?;
    Some([lift, zone_tags::ZONE_FIN_LANE + ramp])
}

/// Moves a model's fin draws into the blended list as additive draws, which write no depth.
/// Run after the other routing, so it finds a draw by its mesh object, not its position.
pub(super) fn route_fins(decoded: &psp2::Model, model: &mut Model) {
    let draws = std::mem::take(&mut model.draws);
    for mut draw in draws {
        let fin = draw
            .chunk
            .and_then(|c| decoded.scene.meshes.get(c as usize))
            .is_some_and(|m| is_fin(&m.name));
        if fin {
            draw.blend = Some(oag_vex::vex::BlendClass::Additive);
            draw.writes_depth = false;
            model.transparent_draws.push(draw);
        } else {
            model.draws.push(draw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_models_road_is_what_the_exporter_named_wohdtrack() {
        assert!(is_road("tracksurface:wohdtrack_drivable_Shape", true));
        assert!(is_road("trackpart02:WOHDTrack_12Shape", true));
        for scenery in [
            "trackpart:LandShape",
            "tracksurface:polySurfaceShape1",
            "trackpart01:TowerShape",
            "zone_racification:RacificationShape",
            "zone_trackpart02:polySurfaceShape",
        ] {
            assert!(!is_road(scenery, true), "{scenery}");
        }
        // The wider rule takes the cap of a wall for road; the flag does not.
        assert!(!is_road("TRACK_12Shape1", true));
        // An Omega race model keeps the wider name rule.
        assert!(is_road("trackpart:LandShape", false));
    }
}
