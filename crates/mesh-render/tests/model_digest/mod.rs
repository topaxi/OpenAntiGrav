//! One material per draw, and the bytes a build hands the renderer pinned per model.
//!
//! `model_digests.tsv` holds `<test>::<model>\t<digest>` per model the walks build: the bytes
//! the renderer is handed, with `Model::materials` lowered to their glow-table rows and
//! `Model::looks` into the vertices (`encode::shader_bytes_digest`), so a change to what a surface lowers to turns the walk red. `OAG_DIGEST_OUT=<file>` appends the lines to
//! regenerate it; a model with no line fails rather than passing unchecked.

#![allow(dead_code)]

use oag_mesh::mesh::Model;

const GOLDEN: &str = include_str!("../model_digests.tsv");

pub fn check(label: &str, model: &Model) {
    assert_eq!(
        oag_mesh_render::mesh_render::encode::lowered(model).mixed_material_draws(),
        vec![],
        "{label}: a draw carries more than one material"
    );
    pin(label, model);
}

/// The digest alone, for a walk whose models are not all one material per draw.
pub fn pin(label: &str, model: &Model) {
    let test = std::thread::current().name().unwrap_or("?").to_string();
    let key = format!("{test}::{label}");
    let digest = format!(
        "{:016x}",
        oag_mesh_render::mesh_render::encode::shader_bytes_digest(model)
    );
    if let Some(out) = std::env::var_os("OAG_DIGEST_OUT") {
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out)
            .expect("the digest file opens");
        writeln!(file, "{key}\t{digest}").expect("digest line");
        return;
    }
    let want = GOLDEN
        .lines()
        .find_map(|line| line.strip_prefix(&key)?.strip_prefix('\t'))
        .unwrap_or_else(|| panic!("{key}: no digest in model_digests.tsv"));
    assert_eq!(
        digest, want,
        "{key}: the build hands the renderer other bytes"
    );
}
