//! The adaptation a picture keeps, and the chain run over one view of a split.
//!
//! **A lane is everything the chain keeps from one frame to the next**: the 1x1 adapted
//! luminance (two textures, written by turns), which of them the next frame writes, and
//! whether the very first frame's rate-1 jump is still owed. The passes that read it
//! (adapt, gate, resolve) are bound to it. The window's own picture has one lane; a split
//! screen keeps one **per seat** (`Chain::run_view`), so a view in a dark tunnel and a view
//! in daylight each settle on their own exposure. The adaptation law is the single-view
//! one in every lane: same rate, same clamps, only the pixels that feed it are the
//! view's own. **The per-seat lane is this project's, chosen, not measured**: the original
//! has no split screen.
//!
//! Every lane shares the chain's scratch levels (the half and quarter buffers, the
//! reduction ladder): a view's chain runs to its end, in its own submission, before the
//! next view's starts, so nothing in them outlives the view that wrote it.

use std::cell::Cell;

use super::{Chain, Pass, Target};

/// Seats a split can hold (`oag_race` allows 8), and so the most lanes besides the window's.
pub const MAX_SEATS: usize = crate::seat_lanes::MAX_SEATS;

/// What a lane's passes read that is not its own: the chain's shared views and buffers.
#[derive(Debug, Clone)]
pub(super) struct LaneInputs {
    /// The scene as the resolve reads it: the 8-bit target's sRGB view, or the target.
    pub scene: wgpu::TextureView,
    /// The quarter-res scene: the resolve's feedback buffer.
    pub quarter_a: wgpu::TextureView,
    /// What the gate reads: the quarter-res scene, or the scene target itself for a reduced
    /// glow, with the constants that go with it.
    pub gate_source: wgpu::TextureView,
    pub gate_buffer: wgpu::Buffer,
    /// The gate's target and the resolve's bloom input, and its size.
    pub glow: wgpu::TextureView,
    pub glow_level: (u32, u32),
    /// The last reduction level, whose texels the adaptation averages.
    pub mean: wgpu::TextureView,
    /// The constants of every pass that reads scratch alone.
    pub still: wgpu::Buffer,
    /// The constants of the two passes that read the scene target: the first downsample's
    /// and the resolve's.
    pub scene_read: wgpu::Buffer,
    /// The scene target's size.
    pub extent: (u32, u32),
}

/// A lane's adaptation, to carry across a rebuild of the targets its passes read.
#[derive(Debug, Clone)]
pub(super) struct Adaptation {
    adapted: [Target; 2],
    current: usize,
    fresh: bool,
}

/// One picture's adaptation state and the passes bound to it.
#[derive(Debug)]
pub(super) struct Lane {
    adapted: [Target; 2],
    /// `adapt[i]` writes ping-pong texture `i`, reading the other as the previous state.
    pub adapt: [Pass; 2],
    /// `gate[i]` and `encode[i]` run after `adapt[i]` and read the state it wrote.
    pub gate: [Pass; 2],
    pub encode: [Pass; 2],
    /// Which ping-pong texture the next frame writes.
    pub current: Cell<usize>,
    /// Whether the adaptation still holds its zero-initialised value, so the next frame
    /// jumps to its own luminance instead of lerping toward it from black.
    pub fresh: Cell<bool>,
    /// Whether the last run took the jump, for [`Chain::run_again`] to take it again.
    pub jumped: Cell<bool>,
}

impl Lane {
    pub(super) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        inputs: &LaneInputs,
        kept: Option<Adaptation>,
    ) -> Self {
        let (adapted, current, fresh) = match kept {
            Some(kept) => (kept.adapted, kept.current, kept.fresh),
            None => (
                [
                    Target::state(device, "hd bloom adapted a"),
                    Target::state(device, "hd bloom adapted b"),
                ],
                0,
                true,
            ),
        };
        let pass = |label: &str,
                    source: &wgpu::TextureView,
                    state: &wgpu::TextureView,
                    bloom: &wgpu::TextureView,
                    feedback: &wgpu::TextureView,
                    buffer: &wgpu::Buffer,
                    target: &wgpu::TextureView,
                    level: (u32, u32)| Pass {
            group: super::bind_group(
                device,
                layout,
                sampler,
                label,
                [source, state, bloom, feedback],
                buffer,
            ),
            target: target.clone(),
            level,
        };
        let adapt = [
            pass(
                "hd bloom adapt a",
                &inputs.mean,
                &adapted[1].view,
                &inputs.mean,
                &inputs.mean,
                &inputs.still,
                &adapted[0].view,
                (1, 1),
            ),
            pass(
                "hd bloom adapt b",
                &inputs.mean,
                &adapted[0].view,
                &inputs.mean,
                &inputs.mean,
                &inputs.still,
                &adapted[1].view,
                (1, 1),
            ),
        ];
        let gate = [0, 1].map(|state| {
            pass(
                ["hd bloom gate a", "hd bloom gate b"][state],
                &inputs.gate_source,
                &adapted[state].view,
                &inputs.gate_source,
                &inputs.gate_source,
                &inputs.gate_buffer,
                &inputs.glow,
                inputs.glow_level,
            )
        });
        let encode = [
            pass(
                "hd encode a",
                &inputs.scene,
                &adapted[0].view,
                &inputs.glow,
                &inputs.quarter_a,
                &inputs.scene_read,
                &inputs.scene,
                inputs.extent,
            ),
            pass(
                "hd encode b",
                &inputs.scene,
                &adapted[1].view,
                &inputs.glow,
                &inputs.quarter_a,
                &inputs.scene_read,
                &inputs.scene,
                inputs.extent,
            ),
        ];
        Self {
            adapted,
            adapt,
            gate,
            encode,
            current: Cell::new(current),
            fresh: Cell::new(fresh),
            jumped: Cell::new(false),
        }
    }

    /// The adapted luma the last run wrote, read back (a blocking wait on the device):
    /// zero before the first run.
    pub(super) fn read_adapted(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> f32 {
        let written = &self.adapted[1 - self.current.get()].texture;
        let row = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hd bloom adapted readback"),
            size: u64::from(row),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            written.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(1),
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        if device.poll(wgpu::PollType::wait_indefinitely()).is_err() {
            return 0.0;
        }
        let Ok(bytes) = slice.get_mapped_range() else {
            return 0.0;
        };
        half_to_f32(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Takes `other`'s adaptation: its two states and which the next frame writes.
    pub(super) fn copy_from(&self, device: &wgpu::Device, queue: &wgpu::Queue, other: &Lane) {
        let mut encoder = device.create_command_encoder(&Default::default());
        for (from, to) in other.adapted.iter().zip(&self.adapted) {
            encoder.copy_texture_to_texture(
                from.texture.as_image_copy(),
                to.texture.as_image_copy(),
                from.texture.size(),
            );
        }
        queue.submit(Some(encoder.finish()));
        self.current.set(other.current.get());
        self.fresh.set(other.fresh.get());
    }

    /// The adaptation as it stands.
    pub(super) fn adaptation(&self) -> Adaptation {
        Adaptation {
            adapted: self.adapted.clone(),
            current: self.current.get(),
            fresh: self.fresh.get(),
        }
    }
}

/// One view of a split, as the chain runs over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The seat, whose lane keeps this view's adaptation from frame to frame.
    pub seat: usize,
    /// Whether a stereo frame's right eye draws it, which adapts apart from the left.
    pub right: bool,
    /// The view's rectangle, `x, y, width, height`: where it was drawn in the scene target
    /// and where its picture goes in the frame (the two are the same place).
    pub rect: (u32, u32, u32, u32),
    /// The whole picture the views were cut from, in pixels. The blur's tap spacing is
    /// authored against a whole frame, so it is measured against this and not against the
    /// view.
    pub area: (u32, u32),
    /// How far the glow reaches across and down against what [`Params`](super::Params)
    /// authors. **Chosen, not measured.** `(1.0, 1.0)` for a whole picture.
    pub reach: (f32, f32),
    /// Whether this is the first view of the frame, which clears the whole frame to opaque
    /// black before it resolves (the gap between views, and any stale frame under it); every
    /// later view loads what the ones before it resolved.
    pub first: bool,
}

impl Chain {
    /// Runs the chain over one view of a split: its own half-size ladder, its own
    /// adaptation (the seat's lane), its glow clamped to its rectangle, and its resolve into
    /// the same rectangle of `view`. **Call it once per view with its own encoder and its
    /// own `queue`, its writes landing ahead of that encoder and behind the last view's**:
    /// a submission each, or a log per view (`oag_gpu::writes`). The constants of two views
    /// written straight to the queue would both land before one submission's commands.
    ///
    /// Reads no zoom streak (it holds the primary craft's pulse).
    pub fn run_view(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        run: View,
        // The chain's opening timestamp for its first pass and closing one for its last, each
        // `None` when this view is not an end of the split's run.
        stamps: (
            Option<wgpu::RenderPassTimestampWrites<'_>>,
            Option<wgpu::RenderPassTimestampWrites<'_>>,
        ),
    ) {
        let lane = self.seats.get_or_build(run.seat, run.right, || {
            Lane::new(
                device,
                &self.layout,
                &self.sampler,
                &self.sized.inputs,
                None,
            )
        });
        let (x, y, w, h) = run.rect;
        self.run_placed(
            queue,
            encoder,
            view,
            &lane,
            super::Placement {
                source: (x, y),
                dest: (x as f32, y as f32),
                viewport: (w, h),
                reference: run.area,
                reach: run.reach,
                load: if run.first {
                    wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                } else {
                    wgpu::LoadOp::Load
                },
                zoom: false,
            },
            stamps,
        );
    }

    /// How many seats hold an adaptation of their own right now.
    #[must_use]
    pub fn seat_lanes(&self) -> usize {
        self.seats.built()
    }

    /// Forgets every seat's adaptation, for the first whole-picture frame after a split: a
    /// seat that comes back later settles from its own first frame again instead of from
    /// the luminance it had before the gap.
    pub fn retire_seats(&self) {
        self.seats.clear();
    }

    /// Forgets every adaptation, the window's included: the next frame settles on its own
    /// luminance, as a chain's first frame does. For a scene that starts another race over.
    pub fn settle_again(&self) {
        self.sized.window.fresh.set(true);
        if let Some(lane) = self.right_eye.borrow().as_ref() {
            lane.fresh.set(true);
        }
        self.retire_seats();
    }

    /// Forgets one seat's adaptation: a seat that was not drawn as a split view last frame
    /// settles from its own first frame again, whatever the other seats do.
    pub fn retire_seat(&self, seat: usize) {
        self.seats.retire(seat);
    }

    /// How many seat lanes have been built so far, a lane forgotten and built again counting
    /// twice: what shows a lane kept from frame to frame, where [`Self::seat_lanes`] reads the
    /// same for a lane kept and a lane rebuilt every frame.
    #[must_use]
    pub fn seat_lane_builds(&self) -> u64 {
        self.seats.builds()
    }
}

/// An IEEE half's bits as an `f32` (the adapted state is [`oag_gpu::formats::SCENE_FORMAT`]).
fn half_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x3ff);
    sign * match exponent {
        0 => mantissa * 2f32.powi(-24),
        31 => f32::INFINITY,
        _ => (1.0 + mantissa / 1024.0) * 2f32.powi(exponent - 15),
    }
}

#[cfg(test)]
mod half_tests {
    #[test]
    fn halves_read_as_their_values() {
        assert_eq!(super::half_to_f32(0x3c00), 1.0);
        assert_eq!(super::half_to_f32(0x0000), 0.0);
        assert_eq!(super::half_to_f32(0xc000), -2.0);
        assert!((super::half_to_f32(0x236e) - 0.01451).abs() < 1e-5);
    }
}
