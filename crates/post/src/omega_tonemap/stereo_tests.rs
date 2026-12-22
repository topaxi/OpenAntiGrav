//! Both stereo eyes adapt as a mono picture would, each in its own state.

use super::tests::params;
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
        let chain = Chain::new(&device, FORMAT, SIZE, params()).expect("pipelines build");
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
        match eye {
            Some(right) => self.chain.run_eye(
                &self.device,
                &self.queue,
                &mut encoder,
                &target,
                ((0.0, 0.0), SIZE),
                None,
                right,
            ),
            None => self.chain.run(
                &self.device,
                &self.queue,
                &mut encoder,
                &target,
                (0.0, 0.0),
                SIZE,
                None,
            ),
        }
        self.queue.submit(Some(encoder.finish()));
        mean(&read_red(&self.device, &self.queue, &output), 0..SIZE.1)
    }
}

/// A dark frame, then bright ones: the adaptation moves a step a frame. Both eyes must move as
/// a mono picture does, which a state shared between them (two steps a frame) does not.
#[test]
fn each_eye_adapts_as_the_mono_picture_does() {
    let (Some(mono), Some(stereo)) = (Rig::new(), Rig::new()) else {
        return;
    };
    mono.draw(0.25, None);
    stereo.draw(0.25, None);
    stereo
        .chain
        .prepare_right_eye(&stereo.device, &stereo.queue);
    let mut moved = Vec::new();
    for _ in 0..FRAMES {
        let want = mono.draw(1.0, None);
        stereo
            .chain
            .prepare_right_eye(&stereo.device, &stereo.queue);
        let left = stereo.draw(1.0, Some(false));
        let right = stereo.draw(1.0, Some(true));
        assert!((left - want).abs() < 0.6, "left {left}, mono {want}");
        assert!((right - want).abs() < 0.6, "right {right}, mono {want}");
        moved.push(want);
    }
    assert!(
        (moved[0] - moved[FRAMES - 1]).abs() > 4.0,
        "the scene does not adapt, so the claim is empty: {moved:?}"
    );
}
