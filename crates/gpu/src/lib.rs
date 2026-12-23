//! The GPU vocabulary the renderer's crates share.
//!
//! `oag-mesh` draws the scene and `oag-post` reads it back, and neither may
//! depend on the other: the scene target's format is something the mesh
//! pipeline chooses and the bloom gate reads, and the profiler both passes
//! write timestamps into is neither's own. Those few things live here, below
//! both.
//!
//! - [`formats`] are the two offscreen target formats the scene pass and the
//!   post chain have to agree on.
//! - [`fit`] draws a picture laid out at one size into a target of another.
//! - [`perfprobe`] is the off-by-default `perf-probe` instrumentation.
//! - [`deferred_upload`] is the browser's way of spreading a scene build's big
//!   writes over frames instead of freezing the page for all of them.
//! - [`init_buffer`] is a small constant buffer created holding its contents,
//!   by mapping on native and through the queue in a browser.
//! - [`texture`] is a single-level texture born holding its pixels, and the clamped
//!   bilinear sampler a sprite is read through.
//! - [`driver_cache`] is the driver's compiled pipelines, persisted between launches.
//! - [`timing`] is whether the GPU can be asked how long it took.
//! - [`writes`] is where a frame's writes go: the queue, or a log of them a split
//!   screen replays before each view's submission.
//! - [`split_finish`] closes a frame's encoder part-way and finishes the closed part on
//!   another thread.
//! - [`reaper`] reclaims finished submissions on a thread of its own.
//! - [`skip`] is `OAG_SKIP_PASSES`, which leaves named passes out to measure them.
//! - [`test_adapter`] is which adapter a GPU test runs on (native only).

pub mod deferred_upload;
#[cfg_attr(target_arch = "wasm32", path = "driver_cache/web.rs")]
pub mod driver_cache;
pub mod fit;
pub mod formats;
pub mod init_buffer;
pub mod perfprobe;
pub mod reaper;
pub mod shader_file;
pub mod skip;
pub mod split_finish;
#[cfg(not(target_arch = "wasm32"))]
pub mod test_adapter;
pub mod texture;
pub mod timing;
pub mod writes;
