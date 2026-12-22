//! A stereo frame's second eye: its own scene target and its own presentation target beside the
//! first eye's, each resolved alone and only then laid into one picture
//! (`docs/rendering/stereo.md`, "Wired").
//!
//! The first eye uses the [`Framebuffer`]'s ordinary targets. [`Framebuffer::swap_eyes`] puts the
//! second eye's in their place, so every pass that reads or writes "the" scene and presentation
//! targets (the resolve, the HUD, the glow) works for either eye unchanged. The anti-aliasing and
//! spatial upscaling passes are shared: their uniforms depend on sizes alone, which the eyes
//! share, and each eye's intermediates are read before the next eye overwrites them. FSR 3.1
//! keeps a history, so the right eye has a chain of its own ([`Framebuffer::resolve_eye`]).

use oag_post::anaglyph::Anaglyph;

use super::targets::{output, target};
use super::{Framebuffer, Grade, Output, Presentation, Resolving};
use oag_display::display::{Brightness, Gamma, Reconstruction};

/// The second eye's targets, the first eye's twins.
pub(super) struct Eye {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    perceptual: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    output: Output,
    size: (u32, u32),
}

impl Framebuffer {
    /// The second eye's scene target, made or remade to match the first eye's scene and
    /// presentation targets. Call it after [`Framebuffer::resize`] and
    /// [`Framebuffer::resize_output`] in a frame, and draw the right eye into what it returns.
    ///
    /// # Errors
    ///
    /// Propagates a presentation target that would not build.
    pub fn right_eye_view(&mut self, device: &wgpu::Device) -> anyhow::Result<wgpu::TextureView> {
        let stale = self
            .right_eye
            .as_ref()
            .is_none_or(|eye| eye.size != self.allocation || eye.output.size != self.output.size);
        if stale {
            let (texture, view, perceptual, bind_group) = target(
                device,
                &self.layout,
                &self.sampler,
                &self.grade,
                self.format,
                self.allocation,
            );
            let output = output(
                device,
                &self.layout,
                &self.sampler,
                self.format,
                self.output.size,
            )?;
            self.right_eye = Some(Eye {
                texture,
                view,
                perceptual,
                bind_group,
                output,
                size: self.allocation,
            });
        }
        Ok(self.right_eye.as_ref().expect("made above").view.clone())
    }

    /// Puts the second eye's targets where the first eye's are, and the first eye's in theirs.
    /// Nothing before [`Framebuffer::right_eye_view`] has made them.
    pub fn swap_eyes(&mut self) {
        let Some(eye) = self.right_eye.as_mut() else {
            return;
        };
        std::mem::swap(&mut self.texture, &mut eye.texture);
        std::mem::swap(&mut self.view, &mut eye.view);
        std::mem::swap(&mut self.perceptual, &mut eye.perceptual);
        std::mem::swap(&mut self.bind_group, &mut eye.bind_group);
        std::mem::swap(&mut self.output, &mut eye.output);
    }

    /// One eye's resolve, encoded right after that eye is drawn and before the next is: the
    /// eyes' depth and velocity are one allocation that the next eye overwrites. `temporal` is
    /// that eye's own ([`Temporal::frames`]'s one record), and FSR 3.1 reconstructs it with the
    /// eye's own chain and history: the first eye with [`Framebuffer::fsr3`], the right with a
    /// [`fsr3::Fsr3::sibling`]. The first eye of a run of stereo frames that follows a mono one
    /// forgets the history it would inherit.
    pub fn resolve_eye(
        &mut self,
        right: bool,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        mut job: Resolving<'_>,
    ) {
        if let Some(temporal) = job.temporal.as_mut() {
            let entering = !self.temporal_eyes;
            self.temporal_eyes |= right;
            for frame in &mut temporal.frames {
                frame.reset |= entering;
            }
        }
        if !right {
            let _ = self.resolve_picture((device, queue), encoder, job, None);
            return;
        }
        // The right eye's chain goes where the first eye's is for this resolve. A shader that
        // did not build leaves no chain to give it, and the ladder below reports that once.
        if job.temporal.is_some()
            && job.presentation.reconstruction == Reconstruction::Fsr3
            && self.right_fsr3.is_none()
            && let Some(Ok(main)) = &self.fsr3
        {
            self.right_fsr3 = Some(main.sibling(device));
        }
        let mut chain = self.right_fsr3.take().map(Ok);
        std::mem::swap(&mut self.fsr3, &mut chain);
        self.swap_eyes();
        let _ = self.resolve_picture((device, queue), encoder, job, None);
        self.swap_eyes();
        std::mem::swap(&mut self.fsr3, &mut chain);
        self.right_fsr3 = chain.and_then(Result::ok);
    }

    /// The window's resolve for a stereo frame whose scene was not resolved eye by eye: each
    /// eye's scene into its own presentation target, so no anti-aliasing or upscaling filter
    /// ever sees both eyes. No temporal upscaler runs.
    pub fn resolve_eyes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        rect: (f32, f32, f32, f32),
        presentation: &Presentation,
    ) {
        let _ = self.resolve_scene(device, queue, encoder, rect, presentation, None, None);
        self.swap_eyes();
        let _ = self.resolve_scene(device, queue, encoder, rect, presentation, None, None);
        self.swap_eyes();
    }

    /// Lays the second eye's finished picture over the first's as a red and cyan anaglyph, in the
    /// presentation target. Call it after everything each eye shows has been drawn into both.
    pub fn lay_anaglyph(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        swapped: bool,
    ) {
        let Some(eye) = &self.right_eye else {
            return;
        };
        let pass = self
            .anaglyph
            .get_or_insert_with(|| Anaglyph::new(device, self.format));
        pass.lay(
            device,
            encoder,
            &eye.output.view,
            &self.output.view,
            self.output.size,
            swapped,
        );
    }

    /// [`Framebuffer::composite`] for a packed stereo output: the presentation target is drawn
    /// into `slots[0]` and the second eye's into `slots[1]`, or the same picture into both when
    /// the frame has one (`right` false), the rest of `surface` black. The screen filter does not
    /// run: one that keeps a history would mix the eyes (chosen).
    pub fn composite_packed(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        surface: &wgpu::TextureView,
        (brightness, gamma): (Brightness, Gamma),
        slots: [(f32, f32, f32, f32); 2],
        right: bool,
    ) {
        if oag_gpu::skip::skipped("composite") {
            return;
        }
        let wanted = Grade::new(brightness, gamma, false);
        let eyes = [
            Some(&mut self.output),
            self.right_eye
                .as_mut()
                .filter(|_| right)
                .map(|eye| &mut eye.output),
        ];
        for output in eyes.into_iter().flatten() {
            if wanted != output.graded {
                queue.write_buffer(&output.grade, 0, bytemuck::bytes_of(&wanted));
                output.graded = wanted;
            }
        }
        let second = self
            .right_eye
            .as_ref()
            .filter(|_| right)
            .map_or(&self.output.bind_group, |eye| &eye.output.bind_group);
        self.present_view(
            encoder,
            surface,
            slots[0],
            Some(&self.output.bind_group),
            true,
        );
        self.present_view(encoder, surface, slots[1], Some(second), false);
    }
}
