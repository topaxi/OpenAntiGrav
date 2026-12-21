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
