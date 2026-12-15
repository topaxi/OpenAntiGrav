//! Validates the PS2 mesh decoder against every `.vex` file on the PS2 disc.
//!
//! **`#[ignore]`d, needs a disc image** (`just test-data`; ADR-0006). Skips when it
//! is absent; `OAG_REQUIRE_GAME_DATA=1` makes absence a failure.
//!
//! # What this is for
//!
//! PS2 batches do not hold an interleaved vertex array. They hold a **VIF
//! packet**: one `UNPACK` command per attribute, at a fixed VU1 address, ending
//! in an `MSCNT` that runs the microprogram. Nothing about that is guessable from
//! the batch header, so the reading is established the way the rest of `.vex`
//! was - by arithmetic that cannot come out even unless it is right:
//!
//! - The **three framing lengths close exactly**: the region header's declared
//!   size plus its own 16 bytes is the batch's payload size, the DMA tag's
//!   quadword count spans the packet, and the command walk lands exactly on the
//!   end. A wrong command length desynchronises and fails one of the three.
//! - Every decoded position falls **inside the batch's own bounding box**, with
//!   no slack at all: the box is `f32` in the same space as the positions, so a
//!   wrong attribute address or a wrong element width leaves it immediately.
//! - The **vertex counts reconcile** with the batch header: a triangle list
//!   unpacks exactly as many vertices as the header declares, and a strip
//!   unpacks two extra per chunk boundary, which is how the hardware continues a
//!   strip across a draw. The decoder additionally refuses a split strip whose
//!   non-final chunk has an odd vertex count, because concatenating the chunks
//!   is only winding-correct while they are even; this run passing is the
//!   evidence that none exists.
//! - Where normals are present they are **unit length**, which is not something
//!   an accidentally-correct address would produce.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use oag_disc::DiscImage;
use oag_vex::vex::{self, Batch};
use oag_vex::vif;

use crate::wad_walk;

/// The PS2 archives that hold models.
const PS2_ARCHIVES: [&str; 2] = ["54748/WADS2.WAD", "54748/WADSP.WAD"];

/// Fewer batches than this means the walk stopped finding models.
const MIN_BATCHES: usize = 2000;

/// Fewer vertices than this, likewise.
const MIN_VERTICES: usize = 150_000;

fn image(name: &str) -> Option<PathBuf> {
    oag_testdata::image(name)
}

#[derive(Default)]
struct Survey {
    models: usize,
    batches: usize,
    vertices: usize,
    strips: usize,
    lists: usize,
    stitched: usize,
    types: BTreeMap<u16, usize>,
    /// PSP-format batches, which the PS2 disc also carries.
    psp_batches: usize,
    attributes: BTreeSet<&'static str>,
    worst_normal_error: f32,
    /// Chunks whose `GIFtag` switches blending on, per `pass_mask & 0x0702`.
    blended_chunks: BTreeMap<u16, usize>,
    /// Chunks whose `GIFtag` leaves it off, likewise.
    opaque_chunks: BTreeMap<u16, usize>,
}

/// Reads `PRIM.ABE` off every chunk's own `GIFtag` in one mesh payload. A packet is found by its
/// framing: the vertex type and `pass_mask` again, a zero, and two lengths that agree.
fn tags(payload: &[u8], into: &mut Survey) {
    let word = |at: usize| {
        payload
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let mut at = 0;
    while let Some(quadword_count) = word(at + 16) {
        let field = |n: usize| word(at + n).expect("inside the header just read");
        let (size, vertex_type, pass_mask) = (field(0) as usize, field(4), field(8));
        let end = at + 16 + size;
        let framed = field(12) == 0
            && vertex_type >> 9 == 0
            && vex::is_vif_batch(vertex_type as u16)
            && pass_mask >> 16 == 0
            && size == (quadword_count as usize & 0xffff) * 16 + 16
            && end <= payload.len();
        if !framed {
            at += 4;
            continue;
        }
        let start = at + 24;
        for code in vif::walk(&payload[start..end]).expect("a framed packet walks") {
            let vif::Code::Unpack(unpack) = code else {
                continue;
            };
            if unpack.address != 0 {
                continue;
            }
            // `PRIM` is bits 47-57 of the tag, and `ABE` is its bit 6.
            let high = word(start + unpack.data.start + 4).expect("inside the packet");
            let blends = high >> (47 + 6 - 32) & 1 == 1;
            let counts = if blends {
                &mut into.blended_chunks
            } else {
                &mut into.opaque_chunks
            };
            *counts.entry(pass_mask as u16 & 0x0702).or_default() += 1;
        }
        at = end;
    }
}

/// Checks one batch and folds it into the survey.
fn check(label: &str, index: usize, batch: &Batch, into: &mut Survey) {
    let header_count = usize::from(batch.declared_vertex_count);
    *into.types.entry(batch.vertex_type).or_default() += 1;
    into.batches += 1;
    into.vertices += batch.vertices.len();

    let (lo, hi) = batch.bounds;
    for vertex in &batch.vertices {
        for axis in 0..3 {
            // No slack. The box and the positions are the same `f32` values in
            // the same space, so anything outside it is a decode error rather
            // than a rounding one.
            assert!(
                vertex.position[axis] >= lo[axis] && vertex.position[axis] <= hi[axis],
                "{label} entry {index}: vertex type {:#06x} axis {axis}: {} outside [{}, {}]",
                batch.vertex_type,
                vertex.position[axis],
                lo[axis],
                hi[axis]
            );
        }
        if let Some(normal) = vertex.normal {
            let length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            into.worst_normal_error = into.worst_normal_error.max((length - 1.0).abs());
        }
        if vertex.normal.is_some() {
            into.attributes.insert("normal");
        }
        if vertex.texcoord.is_some() {
            into.attributes.insert("texcoord");
        }
        if vertex.colour.is_some() {
            into.attributes.insert("colour");
        }
    }

    // The reconciliation, which is what says the chunking was read correctly.
    let decoded = batch.vertices.len();
    match batch.primitive_type {
        vex::PRIM_TRIANGLES => {
            into.lists += 1;
            assert_eq!(
                decoded, header_count,
                "{label} entry {index}: a list unpacked {decoded} vertices for a header count of \
                 {header_count}"
            );
            assert_eq!(
                decoded % 3,
                0,
                "{label} entry {index}: a triangle list of {decoded} vertices"
            );
        }
        vex::PRIM_TRIANGLE_STRIP => {
            into.strips += 1;
            let extra = decoded
                .checked_sub(header_count)
                .unwrap_or_else(|| panic!("{label} entry {index}: strip lost vertices"));
            assert_eq!(
                extra % 2,
                0,
                "{label} entry {index}: a strip split repeats two vertices per boundary, not \
                 {extra} in total"
            );
            if extra > 0 {
                into.stitched += 1;
            }
        }
        other => panic!("{label} entry {index}: unexpected primitive type {other}"),
    }
}

/// Decodes every `.vex` file in one PS2 archive.
fn survey(disc: &mut DiscImage, archive_path: &str, into: &mut Survey) {
    for (index, model) in wad_walk::blobs(disc, archive_path, wad_walk::VEX_HEAD, vex::has_magic) {
        if !vex::has_magic(&model) {
            continue;
        }
        let Ok(tree) = vex::nodes(&model) else {
            continue;
        };
        let mut had_mesh = false;

        for node in tree.iter().filter(|n| n.class_id == vex::CLASS_MESH) {
            let payload = &model[node.payload()];
            tags(payload, into);
            for list in 0..2 {
                let batches = vex::mesh_batches(payload, list).unwrap_or_else(|e| {
                    panic!("{archive_path} entry {index}: decoding batch list {list}: {e}")
                });
                for batch in &batches {
                    // The PS2 disc carries PSP-format models too, so the batch's
                    // own vertex type is what selects the decoder, not the disc.
                    if !vex::is_vif_batch(batch.vertex_type) {
                        into.psp_batches += 1;
                        continue;
                    }
                    had_mesh = true;
                    check(archive_path, index, batch, into);
                }
            }
        }
        if had_mesh {
            into.models += 1;
        }
    }
}

/// Every PS2 mesh in the game decodes, and every invariant the reading rests on
/// holds.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn every_ps2_mesh_decodes_and_stays_inside_its_bounds() {
    let Some(path) = image("pulse-ps2-eu.chd") else {
        return;
    };
    let mut disc = DiscImage::open(&path).expect("open");
    let mut found = Survey::default();
    for archive in PS2_ARCHIVES {
        survey(&mut disc, archive, &mut found);
    }

    println!(
        "{} models, {} batches ({} strips, {} of them split, {} lists), {} vertices",
        found.models, found.batches, found.strips, found.stitched, found.lists, found.vertices
    );
    println!("  vertex types: {:#06x?}", found.types);
    println!("  PSP-format batches alongside them: {}", found.psp_batches);
    println!("  attributes decoded: {:?}", found.attributes);
    println!("  worst normal length error: {}", found.worst_normal_error);

    assert!(
        found.batches >= MIN_BATCHES,
        "only {} batches; the walk stopped finding models",
        found.batches
    );
    assert!(
        found.vertices >= MIN_VERTICES,
        "only {} vertices",
        found.vertices
    );
    assert!(
        found.stitched > 0,
        "no split strip anywhere means the two-vertex stitch was never exercised"
    );
    assert!(
        found.worst_normal_error < 1e-3,
        "normals are not unit length: worst error {}",
        found.worst_normal_error
    );
    println!("  blended chunks: {:#06x?}", found.blended_chunks);
    println!("  opaque chunks: {:#06x?}", found.opaque_chunks);
    // What `Batch::blends_by_its_tag` rests on: the tag blends exactly the list-B batches.
    assert!(found.blended_chunks.keys().all(|mask| mask & 2 != 0));
    assert!(found.opaque_chunks.keys().all(|mask| mask & 0x0702 == 0));
    assert!(
        found.blended_chunks.contains_key(&2),
        "no chunk blends without a class bit, so the rule is never exercised"
    );
    assert!(
        found.types.len() > 1,
        "one vertex type is not enough to exercise the attribute table"
    );
    for &vertex_type in found.types.keys() {
        assert_eq!(
            vertex_type & vex::POSITION_BITS,
            vex::POSITION_F32,
            "vertex type {vertex_type:#06x} does not declare float positions"
        );
    }
}
