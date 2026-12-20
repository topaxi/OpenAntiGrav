//! Uploading a texture the moment it is decoded, so the CPU never holds a
//! circuit's worth of them at once.
//!
//! **The peak this removes.** The race load decodes every texture of every
//! model before the scene builds any `Drawable`, so a model kept its decoded
//! texels until its upload - Tech De Ra's peak was all 2.3 GiB of track BC7
//! blocks, 0.5 GiB of craft liveries and 0.13 GiB of sky on the CPU together,
//! with `Model::release_texels` freeing them only afterwards. With a [`Scope`]
//! open, a texture decoded by an `.rcsmodel` build goes to the GPU the moment
//! it exists and is replaced by [`Texels::Uploaded`], which holds the view and
//! no texels.
//!
//! **A thread-local scope, like [`super::pipeline_cache::Scope`].** The slot
//! itself is `mesh`'s ([`oag_mesh::mesh::texture_offer`]); this module is the
//! uploader a [`Scope`] installs in it. The decode sits behind about fifteen
//! `Textures<'_>` callbacks, none of which takes a device, and the load runs on
//! the `race-load` thread while the scene is built on `race-build`, so
//! [`super::pipeline_cache`]'s own cache - opened inside `Scene::new` - cannot
//! carry a view from one to the other. The view travels in the texture instead.
//!
//! **Open it around a load whose scene will be built from the same device**,
//! and nowhere else: a texture decoded under a scope is bound to that device and
//! has no texels to fall back on.

use oag_mesh::mesh::texture_offer::{self, TextureUploader};
use oag_mesh::mesh::{ModelTexture, Texels, UploadedTexture};

use super::texture;

/// Bytes uploaded between flushes of the queue's staging.
///
/// `Queue::write_texture` copies into a staging buffer that lives until the
/// next submit, so without a flush the bytes this exists to keep off the CPU
/// would pile up in the driver's staging instead. Chosen, not measured.
const FLUSH_EVERY: u64 = 64 * 1024 * 1024;

struct Sink {
    device: wgpu::Device,
    queue: wgpu::Queue,
    blocks: bool,
    since_flush: u64,
    stats: Stats,
}

/// What a scope has uploaded so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Textures uploaded.
    pub textures: usize,
    /// Of those, kept as the disc's own blocks.
    pub block_compressed: usize,
    /// Bytes the uploads occupy on the GPU, mip chains included.
    pub gpu_bytes: u64,
    /// Bytes of decoded texels that were never held past their upload.
    pub cpu_bytes_streamed: u64,
}

/// Opens the sink for the current thread until dropped.
///
/// **Scopes do not nest**: the sink is one thread-local slot, so a second scope
/// replaces the first and dropping either empties it.
#[derive(Debug)]
pub struct Scope {
    _private: (),
}

impl Scope {
    /// Textures decoded on this thread from now on are uploaded through
    /// `device` and `queue`.
    #[must_use]
    pub fn open(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let blocks = device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        texture_offer::install(Box::new(Sink {
            device: device.clone(),
            queue: queue.clone(),
            blocks,
            since_flush: 0,
            stats: Stats::default(),
        }));
        Self { _private: () }
    }

    /// What has gone up under this scope so far.
    #[must_use]
    pub fn stats(&self) -> Stats {
        texture_offer::inspect(|sink: &Sink| sink.stats).unwrap_or_default()
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        texture_offer::remove();
    }
}

/// The device and queue this thread's [`Scope`] uploads through, for another thread that works
/// for the same load to open a scope of its own on. `None` with no scope open here.
#[must_use]
pub fn current() -> Option<(wgpu::Device, wgpu::Queue)> {
    texture_offer::inspect(|sink: &Sink| (sink.device.clone(), sink.queue.clone()))
}

impl TextureUploader for Sink {
    fn upload(&mut self, texture: ModelTexture) -> ModelTexture {
        let cpu_bytes = texture.cpu_bytes();
        let block_compressed = matches!(texture.texels, Texels::Blocks { .. }) && self.blocks;
        // A texture no level of which fits the device is handed back as it came,
        // texels and all: the build's own upload refuses it again and the loader
        // line names it. Counted in none of the stats.
        let Some(texture::Placed {
            view,
            gpu_bytes,
            dropped_levels,
        }) = texture::upload(&self.device, &self.queue, &texture, self.blocks)
        else {
            return texture;
        };
        self.stats.textures += 1;
        self.stats.block_compressed += usize::from(block_compressed);
        self.stats.gpu_bytes += gpu_bytes;
        self.stats.cpu_bytes_streamed += cpu_bytes;
        self.since_flush += gpu_bytes;
        if self.since_flush >= FLUSH_EVERY {
            self.since_flush = 0;
            self.queue.submit(std::iter::empty());
            // A poll that does not wait: it lets the driver retire the
            // staging the submit just released.
            let _ = self.device.poll(wgpu::PollType::Poll);
        }
        ModelTexture {
            texels: Texels::Uploaded {
                handle: UploadedTexture::new(view),
                gpu_bytes,
                block_compressed,
                dropped_levels,
            },
            ..texture
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests;
