//! The data half of the mesh pipeline: a `.vex` or `RCSMODEL` model decoded into one portable
//! vertex and index buffer, with no GPU API in sight.
//!
//! The pipeline that draws it is `oag-mesh-render`, which depends on this crate; this one
//! links no `wgpu`, so a model is built, tested and compared without a device.
//!
//! - [`mesh`] decodes a model into one portable vertex and index buffer.
//! - [`orbit`] is the viewer's orbit camera, which the pipeline frames a model with.

pub mod card;
pub mod craft_shadow;
pub mod gantry;
pub mod locators;
pub mod mesh;
pub mod orbit;
pub mod tex_anims;

/// Ends a build once the process is exiting, so closing the window on the loading screen does not
/// wait out the rest of a model or scene build for a race nobody will see
/// (`oag_thread::gpu_workers`). Called between a build's pipeline sets and per placed node; the
/// browser build never sets it.
pub fn not_exiting() -> anyhow::Result<()> {
    anyhow::ensure!(
        !oag_thread::gpu_workers::stopping(),
        "the process is exiting"
    );
    Ok(())
}
pub mod weapon_pad;
