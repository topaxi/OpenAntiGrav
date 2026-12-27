//! A `.vex` batch the original draws with fog disabled carries the mark the shader reads.
//!
//! **`#[ignore]`d and never run in CI.** It needs a Pure disc image in `data/images`. Run it
//! with `just test-data`.
//!
//! Sebenco Climb's searchlight beams author `header_flags` `0x01`, which the original answers
//! with `sceGuDisable(GU_FOG)` (`docs/ghidra/functions/psp-pure-usa/underwater-fog.md`, "A batch
//! with no fog"). Fogged, their additive white-to-black ramp saturates to a solid bar. Remove
//! the mark in `build_class` and the check fails.

use oag_mesh::mesh::{self, NO_FOG_MARK, batch_placements};
use oag_vex::vex;

#[test]
#[ignore = "needs a Pure disc image in data/images"]
fn the_searchlights_vertices_are_marked_as_drawn_without_fog() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let mut archive =
        oag_assets::Archive::open(&format!("{}:PSP_GAME/USRDIR/Data.wad", image.display()))
            .expect("opening the archive");
    let name = r"Data\Environments\10_Sebenco_Climb\track.vex";
    let data = archive.read_name(name).expect("the .vex reads");
    let model = mesh::build_with_textures(name, &data, None).expect("builds");
    let placements = batch_placements(&data, |c| c.mesh).expect("placements");

    let nodes = vex::nodes(&data).expect("nodes");
    let class = vex::classes_of(&data)
        .expect("classes")
        .mesh
        .expect("mesh class");
    let mut batches = Vec::new();
    for node in nodes.iter().filter(|n| n.class_id == class) {
        let payload = &data[node.payload()];
        for list in [0u8, 1] {
            for batch in vex::mesh_batches(payload, list).expect("batches") {
                batches.push((
                    node.name
                        .as_deref()
                        .is_some_and(|n| n.starts_with("Srchlight")),
                    batch.takes_no_fog(),
                ));
            }
        }
    }
    assert_eq!(batches.len(), placements.len(), "the same walk");

    let mut beams = 0usize;
    for ((searchlight, no_fog), placement) in batches.iter().zip(&placements) {
        for vertex in
            &model.vertices[placement.vertices.start as usize..placement.vertices.end as usize]
        {
            let marked = vertex.lightmap_texcoord[0] == NO_FOG_MARK;
            assert_eq!(marked, *no_fog, "the mark follows the batch's own header");
        }
        if *searchlight {
            assert!(*no_fog, "a searchlight beam authors no fog");
            beams += 1;
        }
    }
    assert_eq!(beams, 2, "two searchlights stand on Sebenco Climb");
}
