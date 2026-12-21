use std::path::Path;

use oag_mesh::mesh::GpuVertex;

use super::desc::{AttributeFormat, MESH_ATTRIBUTES, packed};

/// The description names no GPU type, so a second backend could read it. Comments are left out:
/// the ADR it cites has the backend's name in its file name.
#[test]
fn the_description_file_names_no_gpu_type() {
    let code: String = include_str!("desc.rs")
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(code.contains("pub struct Description"));
    assert!(!code.contains("wgpu"));
}

/// Every effect pipeline is made by [`super::lower`]: no other file in the crate asks the
/// device for one.
#[test]
fn only_the_lowering_creates_a_render_pipeline() {
    fn walk(dir: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("the crate's sources") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let source = std::fs::read_to_string(&path).expect("a source file");
                if source.contains(concat!(".create_render", "_pipeline(")) {
                    found.push(path.file_name().unwrap().to_string_lossy().into_owned());
                }
            }
        }
    }
    let mut found = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert_eq!(found, ["pipeline.rs"]);
}

/// The mesh shader's quads read a `GpuVertex` in place, so the packed offsets have to be the
/// struct's own.
#[test]
fn the_mesh_attributes_sit_where_the_vertex_fields_are() {
    let fields = [
        std::mem::offset_of!(GpuVertex, position),
        std::mem::offset_of!(GpuVertex, normal),
        std::mem::offset_of!(GpuVertex, colour),
        std::mem::offset_of!(GpuVertex, texcoord),
        std::mem::offset_of!(GpuVertex, lit),
    ];
    assert_eq!(
        MESH_ATTRIBUTES.map(|attribute| attribute.offset),
        fields.map(|offset| offset as u64)
    );
}

#[test]
fn packed_lays_attributes_end_to_end() {
    let attributes = packed([
        (0, AttributeFormat::Float32x2),
        (3, AttributeFormat::Float32),
        (5, AttributeFormat::Uint32x2),
    ]);
    assert_eq!(
        attributes.map(|a| (a.location, a.offset)),
        [(0, 0), (3, 8), (5, 12)]
    );
}
