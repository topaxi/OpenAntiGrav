//! Omega's shockwave rings: camera-facing rings that add a screen offset to the composite's
//! distortion buffer, so the picture behind them ripples and no colour is drawn
//! (`docs/ghidra/functions/ps4-omega-eu/shockwave.md`).
//!
//! They are drawn with 2048's ring mesh and its own two programs
//! ([`crate::wo_composite::rings`]). The offsets saturate at one, as the original's signed bytes
//! do. Nothing here runs on a frame with no ring.

use super::Chain;
use crate::wo_composite::Ring;
use crate::wo_composite::rings::{Draw, Mesh, Rings};
use oag_gpu::formats::DISTORTION_FORMAT;

/// One ripple ring as it is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ripple {
    /// The centre in view space.
    pub centre: [f32; 3],
    /// Negated, how far in world units nearer than itself a surface may be and still be bent.
    pub depth_bias: f32,
    /// The four circles' radii, from the innermost out.
    pub radii: [f32; 4],
    pub strength: f32,
    /// What the two middle circles carry; the innermost and the outermost have none.
    pub alpha: f32,
    /// How far out the wave has run, `0` at the innermost circle and `1` at the outermost.
    pub phase: f32,
    pub wave: f32,
    pub damping: f32,
}

impl Ripple {
    /// The mesh's record, its colour and `dist` carrying what `vs_ripple` reads there.
    #[must_use]
    pub fn ring(self) -> Ring {
        Ring {
            centre: self.centre,
            depth_bias: self.depth_bias,
            radii: self.radii,
            colour: [self.strength, self.wave, self.damping],
            alpha: self.alpha,
            dist: [self.phase, 0.0],
            ..Ring::default()
        }
    }
}

impl Chain {
    /// Builds the rings' pass for a race that can raise one; `multisampled` is whether the depth
    /// it reads is.
    pub fn attach_rings(&self, device: &wgpu::Device, raised: bool, multisampled: bool) {
        *self.rings.borrow_mut() = raised.then(|| {
            // Their exported alpha is zero, so a premultiplied blend adds them.
            Mesh::adding(
                device,
                multisampled,
                ["vs_ripple", "fs_ripple"],
                DISTORTION_FORMAT,
            )
        });
    }

    /// Adds `rings`' offsets to `target`, the frame's distortion target, over `viewport`.
    pub fn draw_rings(
        &self,
        (device, queue): (&wgpu::Device, &dyn oag_gpu::writes::Writes),
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (x, y, width, height): (f32, f32, f32, f32),
        rings: &Rings,
    ) {
        let mesh = self.rings.borrow();
        let Some(mesh) = mesh.as_ref() else {
            return;
        };
        // The programs sample no colour: the zero texture fills the mesh's slot for one.
        let groups = mesh.bind(device, &self.zero.view, &self.sampler, &rings.depth);
        mesh.draw(
            queue,
            encoder,
            Draw::onto(&groups, target, ((x, y), (width as u32, height as u32))),
            rings,
        );
    }
}

#[cfg(test)]
mod tests;
