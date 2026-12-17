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

/// Whether the original flags a mesh object as road: its name contains `wohdtrack` in any case
/// (`Environment_Load`, 2048 `0x8102f6d0`, Omega `0x015fb4c0`; bit `0x1` of the instance record).
pub(super) fn is_flagged_road(name: &str) -> bool {
    name.to_ascii_lowercase().contains("wohdtrack")
}

/// Which shapes take the road's role (`slots::ZONE_TRACK`). On a `trackZone` model, the one
/// that carries `fc01_dummy`, the original's own test: `Environment_Load` (`0x8102f5d8`) sets
/// bit `0x1` of a mesh instance whose name contains `wohdtrack` in any case, and its track pass
/// draws those with `ZoneTrack2048` (`docs/rendering/2048-zone-growing.md`, confidence 90).
pub(super) fn is_road(name: &str, zone_model: bool) -> bool {
    if zone_model {
        is_flagged_road(name)
    } else {
        is_track_shape(name)
    }
}

/// Whether a shape is a `trackZone` model's fins: quads standing on the scenery that the
/// original draws with `ZoneFin2048`, flat and unlit except where a wave's front passes
/// (`Environment_Load` sets `0x800` on `shellgeometry`,
/// `docs/rendering/2048-zone-growing.md`, "The fins"). Not drawn: their program is not ported.
pub(super) fn is_fin(name: &str) -> bool {
    name.to_ascii_lowercase().contains("shellgeometry")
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
        // Outside a Zone model the HD-lineage name rule stands.
        assert!(is_road("trackpart:LandShape", false));
    }
}
