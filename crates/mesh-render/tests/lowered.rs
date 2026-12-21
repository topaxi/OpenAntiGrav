//! A built model as the renderer is handed it: each draw's look written into its vertices and
//! slot words (`encode::lower`), for a test that reads role, light or glow bits off them.

#![allow(dead_code)]

use oag_mesh::mesh::Model;

pub fn model(mut model: Model) -> Model {
    oag_mesh_render::mesh_render::encode::lower(&mut model);
    model
}

pub fn pair<R>((built, rest): (Model, R)) -> (Model, R) {
    (model(built), rest)
}

/// `psp2` as the tests use it, with [`psp2::build`] handing back the lowered model.
pub mod psp2 {
    pub use oag_mesh::mesh::rcs::psp2::*;

    pub fn build(
        label: &str,
        model_blob: &[u8],
        animation: Option<&Animation>,
        textures: oag_mesh::mesh::rcs::Textures<'_>,
    ) -> anyhow::Result<(oag_mesh::mesh::Model, Report)> {
        oag_mesh::mesh::rcs::psp2::build(label, model_blob, animation, textures).map(super::pair)
    }
}
