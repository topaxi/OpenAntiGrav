//! The right stereo eye's exposure. One [`Seat`] stepped by both eyes would adapt twice a
//! frame, and the eyes would see two exposures (ADR-0129 decision 2).

use super::*;

impl Chain {
    /// Builds the right eye's exposure, unless it is built, starting it from where the
    /// window's stands, so two equal eyes keep equal exposures. Before the first
    /// [`Self::run_eye`] for the right eye. A mono [`Self::run`] drops it.
    pub fn prepare_right_eye(&self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let mut lane = self.right_eye.borrow_mut();
        if lane.is_some() {
            return;
        }
        let new = Seat::new(device, &self.state_rw, &self.state_ro, self.params.exposure);
        new.primed.set(self.window.primed.get());
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&self.window.state, 0, &new.state, 0, STATE_SIZE);
        queue.submit(Some(encoder.finish()));
        *lane = Some(new);
    }

    /// Drops the right eye's exposure, so the next [`Self::prepare_right_eye`] copies the
    /// window's again instead of resuming from the last frame that eye ran.
    pub fn forget_right_eye(&self) {
        *self.right_eye.borrow_mut() = None;
    }

    /// [`Self::run_blurred`] for a stereo eye: the left eye adapts in the window's state, the
    /// right in the one [`Self::prepare_right_eye`] built. Call it once per eye per frame,
    /// each with its own submission. `reach` is the share of the picture's columns and rows
    /// that the eye has, so the glow reaches as far as it does in the whole picture.
    pub fn run_eye(
        &self,
        (device, queue): (&wgpu::Device, &dyn oag_gpu::writes::Writes),
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (origin, viewport, reach): ((f32, f32), (u32, u32), (f32, f32)),
        amount: f32,
        right: bool,
    ) {
        let lane = self.right_eye.borrow();
        debug_assert!(
            !right || lane.is_some(),
            "the right eye's state is prepared"
        );
        let seat = lane.as_ref().filter(|_| right).unwrap_or(&self.window);
        if amount > 0.0 {
            let placed = (origin, viewport, reach);
            self.run_blurred_seated((device, queue), encoder, view, seat, placed, amount);
        } else {
            let placed = ((0, 0), origin, viewport, reach);
            self.run_placed((device, queue), encoder, view, seat, placed, 0.0);
        }
    }
}
