//! The GPU half of the mesh pipeline: the pipeline that draws an `oag-mesh` model, offscreen or into a
//! surface, and the headless capture.
//!
//! It owns no window and no event loop, for the reason `oag-render` does not: every entry
//! point takes a `wgpu::Device`, a `wgpu::Queue` and the target format its caller has.
//!
//! - [`mesh_render`] is the pipeline that draws a model.
//! - [`capture`] renders one frame headless and returns or writes the pixels.

pub mod capture;
pub mod mesh_render;
