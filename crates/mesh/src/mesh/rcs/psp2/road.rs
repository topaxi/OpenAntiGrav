//! Which shapes are road surface, for the Zone recolour and the Zone stage's Track fog.

/// Whether a mesh object's Maya shape name says it is track surface: `wohdtrackShape`,
/// `TRACK_0Shape`, `TRACK_Shape`, any shape with `track` in its name.
///
/// **Chosen, not measured.** HD authors "this chunk is track surface" as a bit of
/// the chunk's render-block record (`oag_rcs::rcsmodel::Mesh::is_track`), which a
/// Zone race reads to publish the `Track` colour group and `zoneModeTrack<n>`
/// instead of the `Scene` ones. 2048's and Omega's container has no such record
/// that has been read (the mesh object's `+0x0a` flags are `0x0101`/`0x0201` on
/// the road and on everything else alike), so the shape name stands in for it
/// where an HD-lineage circuit borrows HD's Zone recolour
/// (`docs/rendering/hd-zone-recolour.md`, "On 2048's container").
#[must_use]
pub fn is_track_shape(name: &str) -> bool {
    name.to_ascii_lowercase().contains("track")
}

/// Which shapes take the road's role (`slots::ZONE_TRACK`). A `trackZone` model, the one
/// that carries `fc01_dummy`, namespaces its shapes: `tracksurface:` and `zone_tracksurface:`
/// are the road, while `trackpart*:` (hills, buildings, barriers) contains "track" and is
/// scenery, which takes the stage's Environment fog
/// (`docs/rendering/2048-zone-frame.md`, "The road and the scenery take two fogs").
pub(super) fn is_road(name: &str, zone_model: bool) -> bool {
    if zone_model {
        name.split_once(':')
            .is_some_and(|(space, _)| space.ends_with("tracksurface"))
    } else {
        is_track_shape(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_models_road_is_its_tracksurface_namespace_alone() {
        for road in [
            "tracksurface:wohdtrack_drivable_Shape",
            "zone_tracksurface:polySurfaceShape1",
        ] {
            assert!(is_road(road, true), "{road}");
        }
        for scenery in [
            "trackpart:LandShape",
            "trackpart01:TowerShape",
            "zone_racification:RacificationShape",
            "zone_trackpart02:polySurfaceShape",
        ] {
            assert!(!is_road(scenery, true), "{scenery}");
        }
        // Outside a Zone model the HD-lineage name rule stands.
        assert!(is_road("trackpart:LandShape", false));
    }
}
