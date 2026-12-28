//! The data half of the mesh pipeline: a `.vex` or `RCSMODEL` model decoded into one portable
//! vertex and index buffer, with no GPU API in sight.
//!
//! The pipeline that draws it is `oag-mesh-render`, which depends on this crate; this one
//! links no `wgpu`, so a model is built, tested and compared without a device.
//!
//! - [`mesh`] decodes a model into one portable vertex and index buffer.
//! - [`camera`] is the camera maths: free, chase, cockpit, look back, wreck, shake, projection.
//! - [`orbit`] is the viewer's orbit camera, which the pipeline frames a model with.
//! - [`pvs`] places draw calls into the track's authored visibility sections and answers which
//!   may be drawn: the first tier of the two-tier cull.
//! - [`stereo`] is the 3D eye law: the offset and image shift of each eye from the game camera.

pub mod camera;
pub mod card;
pub mod craft_shadow;
pub mod gantry;
pub mod hull_lights;
pub mod hull_points;
pub mod locators;
pub mod mesh;
pub mod orbit;
pub mod pvs;
pub mod stereo;
pub mod tex_anims;
pub mod turned_craft;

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
