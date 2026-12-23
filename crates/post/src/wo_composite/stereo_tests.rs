//! Both stereo eyes are exposed as a mono picture would be, each in its own state.

use super::*;
use crate::split_fixture::{SIZE, device, frame, mean, paint, read_red};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const FRAMES: usize = 12;

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    chain: Chain,
}

impl Rig {
    fn new() -> Option<Self> {
        let (device, queue) = device()?;
        let params = Params {
            exposure_scale: 0.4,
            exposure_max: 12.0,
            exposure_speed: 0.1,
            bloom_factor: 0.2,
            bloom_gate: 0.2,
            exposure: Exposure::Adapting,
        };
        let chain = Chain::new(&device, FORMAT, SIZE, params).expect("pipelines build");
        Some(Self {
            device,
            queue,
            chain,
        })
    }

    /// One picture of a single brightness through the chain, `eye` `None` a mono run.
    fn draw(&self, level: f32, eye: Option<bool>) -> f64 {
        paint(&self.queue, self.chain.scene_texture(), |_, _| level);
        let output = frame(&self.device);
        let target = output.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let placed = ((0.0, 0.0), SIZE);
        match eye {
            Some(right) => {
                self.chain.prepare_right_eye(&self.device, &self.queue);
                self.chain.run_eye(
                    (&self.device, &self.queue),
                    &mut encoder,
                    &target,
                    (placed.0, placed.1, (1.0, 1.0)),
                    0.0,
                    right,
                );
            }
            None => self.chain.run(
                &self.device,
                &self.queue,
                &mut encoder,
                &target,
                placed.0,
                placed.1,
            ),
        }
        self.queue.submit(Some(encoder.finish()));
        mean(&read_red(&self.device, &self.queue, &output), 0..SIZE.1)
    }
}

/// A dark frame, then bright ones: the exposure moves a step a frame. Both eyes must move as a
/// mono picture does, which a state shared between them (two steps a frame) does not. A mono
/// frame between two stereo runs moves only the window's state, and the right eye must start
/// from it again.
#[test]
fn each_eye_adapts_as_the_mono_picture_does() {
    let (Some(mono), Some(stereo)) = (Rig::new(), Rig::new()) else {
        return;
    };
    mono.draw(0.25, None);
    stereo.draw(0.25, Some(false));
    stereo.draw(0.25, Some(true));
    let mut moved = Vec::new();
    for frame in 0..FRAMES {
        if frame == FRAMES / 2 {
            for _ in 0..3 {
                mono.draw(1.0, None);
                stereo.draw(1.0, None);
            }
        }
        let want = mono.draw(1.0, None);
        let left = stereo.draw(1.0, Some(false));
        let right = stereo.draw(1.0, Some(true));
        assert_eq!((left, right), (want, want), "frame {frame}");
        moved.push(want);
    }
    let (first, last) = (moved[0], moved[FRAMES - 1]);
    assert!(
        (first - last).abs() > 4.0,
        "the exposure moved: {first} to {last}"
    );
}
