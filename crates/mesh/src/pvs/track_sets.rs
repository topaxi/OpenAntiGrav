//! A track's visibility sets read straight from its `.vex`, for a program that keeps no
//! decoded [`Model`](crate::mesh::Model): a console port at load, and the 3DS converter.

use oag_vex::pvs::TrackPvs;
use oag_vex::{track, vex};

use super::{SectionPadding, SwapConflicts, VisibleSet};

/// The authored sets, the padding along the spline and the swap pairs of one track.
#[derive(Debug, Clone)]
pub struct TrackSets {
    pvs: TrackPvs,
    padding: SectionPadding,
    swaps: SwapConflicts,
    /// Each spline point's lifted position and section.
    spline: Vec<([f32; 3], u8)>,
}

impl TrackSets {
    /// `None` where the file declares no sections or has no spline, which culls nothing.
    ///
    /// # Errors
    ///
    /// A file whose tree, sections, spline or mesh batches do not decode.
    pub fn load(data: &[u8]) -> Result<Option<Self>, String> {
        let nodes = vex::nodes(data).map_err(|e| e.to_string())?;
        let pvs = TrackPvs::from_nodes(data, &nodes).map_err(|e| e.to_string())?;
        if pvs.is_empty() {
            return Ok(None);
        }
        let Some(node) = track::find_node(data, &nodes) else {
            return Ok(None);
        };
        let ai = track::parse(&data[node.payload()]).map_err(|e| e.to_string())?;
        let classes = vex::classes_of(data).map_err(|e| e.to_string())?;
        let governing =
            oag_vex::pvs::governing_sections(data, &nodes).map_err(|e| e.to_string())?;
        let anchors = vex::anim_anchors(data, &nodes);
        let mut failed = None;
        let geometry = nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| Some(node.class_id) == classes.mesh)
            .filter_map(|(i, node)| {
                let section = governing[i].filter(|&id| pvs.declares(id))?;
                Some((section, anchors[i].local, &data[node.payload()]))
            })
            .flat_map(|(section, matrix, payload)| {
                let mut positions = Vec::new();
                for list in [0u8, 1] {
                    match vex::mesh_batches(payload, list) {
                        Ok(batches) => positions.extend(batches.into_iter().flat_map(|batch| {
                            batch
                                .vertices
                                .into_iter()
                                .map(|v| (section, vex::transform_point(&matrix, v.position)))
                        })),
                        Err(error) => failed = Some(error.to_string()),
                    }
                }
                positions
            });
        let swaps = SwapConflicts::find(&pvs, geometry);
        if let Some(error) = failed {
            return Err(error);
        }
        let spline = (ai.paths.iter())
            .flat_map(|path| &path.points)
            .map(|p| (p.lifted_pos(), p.section_id))
            .collect();
        Ok(Some(Self {
            padding: SectionPadding::from_track(&ai),
            pvs,
            swaps,
            spline,
        }))
    }

    /// The authored sets themselves, for [`VisibleSet::within_view`].
    #[must_use]
    pub fn pvs(&self) -> &TrackPvs {
        &self.pvs
    }

    #[must_use]
    pub fn swaps(&self) -> &SwapConflicts {
        &self.swaps
    }

    /// What may be drawn with the craft in `craft` and the camera in `camera`.
    #[must_use]
    pub fn around(&self, craft: u8, camera: u8) -> VisibleSet {
        VisibleSet::around(&self.pvs, &self.padding, &self.swaps, craft, camera)
    }

    /// What may be drawn with the camera placed by `section` alone: that section's own row,
    /// with no padding and no second viewpoint, as the original masks a camera that stands on
    /// an authored station or flies the grid.
    #[must_use]
    pub fn exact(&self, section: u8) -> VisibleSet {
        VisibleSet::around(
            &self.pvs,
            &SectionPadding::default(),
            &self.swaps,
            section,
            section,
        )
    }

    /// The mask of the spline point nearest `at`, with the camera there too: what a
    /// converter stores along its path.
    #[must_use]
    pub fn path_mask(&self, at: [f32; 3]) -> u64 {
        let distance =
            |p: &[f32; 3]| (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2);
        let section = (self.spline.iter())
            .min_by(|a, b| distance(&a.0).total_cmp(&distance(&b.0)))
            .map_or(super::UNPLACED, |point| point.1);
        self.around(section, section).mask()
    }
}
