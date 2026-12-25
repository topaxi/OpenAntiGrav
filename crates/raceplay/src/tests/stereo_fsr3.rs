//! FSR 3.1 over a stereo frame: each eye is reconstructed by a chain of its own, from its own
//! depth, velocity, jitter and history (`Framebuffer::resolve_as_eye`, `docs/rendering/stereo.md`,
//! "Wired").

use super::scene_build::test_gpu;
use super::split_blur::{SIZE, pixels};
use super::split_exposure::{Chain, scene_of};
use super::stereo_eyes::step;
use super::*;
use oag_display::display::{Brightness, Fov, Gamma, MotionBlur, Reconstruction, Shadows};
use oag_mesh::stereo::{EyePair, Side};
use oag_present::upscale::{Framebuffer, Presentation, jitter_phases};

/// The scene is drawn at half the presentation size, so the resolve magnifies.
const RENDER: u32 = SIZE / 2;
const RECT: (f32, f32, f32, f32) = (0.0, 0.0, SIZE as f32, SIZE as f32);
const HD_PAIR: EyePair = EyePair {
    a: 0.12,
    b: 0.040625,
};

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    race: Race,
    scene: Scene,
    framebuffer: Framebuffer,
}

impl Rig {
    fn new() -> Option<Self> {
        let (device, queue) = test_gpu()?;
        let mut race = race_with_a_grid();
        let scene = scene_of(&device, &queue, &race, Chain::Hd);
        for _ in 0..60 {
            race.tick(&oag_gameplay::PlayerInputs::none());
        }
        let mut framebuffer =
            Framebuffer::new(&device, wgpu::TextureFormat::Rgba8Unorm, (RENDER, RENDER))
                .expect("a framebuffer");
        framebuffer.resize_output(&device, (SIZE, SIZE));
        Some(Self {
            device,
            queue,
            race,
            scene,
            framebuffer,
        })
    }

    fn settings(&self) -> ViewSettings<'static> {
        ViewSettings {
            fov: Fov::AUTHORED,
            cull: true,
            pvs_cull: true,
            anim_seconds: None,
            shadows: Shadows::Off,
            camera_jitter: jitter_phases(
                false,
                Reconstruction::Fsr3,
                true,
                (RENDER, RENDER),
                (SIZE, SIZE),
            ),
            zone_spectrum: &[],
            portal: None,
        }
    }

    fn presentation(reconstruction: Reconstruction) -> Presentation {
        Presentation {
            reconstruction,
            sharpness: 0.2,
            brightness: Brightness::NEUTRAL,
            gamma: Gamma::NEUTRAL,
        }
    }

    /// One stereo frame, each eye resolved in its own draw when `resolved`; the eyes' outputs.
    fn stereo(
        &mut self,
        pair: EyePair,
        reconstruction: Reconstruction,
        resolved: bool,
    ) -> [Vec<u8>; 2] {
        step(&mut self.race);
        let right = self
            .framebuffer
            .right_eye_view(&self.device)
            .expect("the right eye");
        let left = self.framebuffer.view().clone();
        let presentation = Self::presentation(reconstruction);
        let settings = self.settings();
        let framebuffer = &mut self.framebuffer;
        self.scene.render_stereo(
            [&left, &right].map(|view| Gpu {
                device: &self.device,
                queue: &self.queue,
                view,
            }),
            &self.race,
            (0.0, 0.0, RENDER as f32, RENDER as f32),
            (
                settings,
                [MotionBlur::Off; 2].map(|motion_blur| WindowEffects {
                    motion_blur,
                    ..Default::default()
                }),
            ),
            (pair, oag_display::stereo::Layout::Anaglyph),
            |side, _, temporal, encoding| {
                if resolved {
                    framebuffer.resolve_as_eye(side == Side::Right, |framebuffer| {
                        let _ = framebuffer.resolve_scene(
                            encoding.gpu.device,
                            encoding.gpu.queue,
                            encoding.encoder,
                            RECT,
                            &presentation,
                            temporal,
                            None,
                        );
                    });
                }
            },
        );
        let read = |framebuffer: &Framebuffer| {
            pixels(&self.device, &self.queue, framebuffer.output_texture())
        };
        let left = read(&self.framebuffer);
        self.framebuffer.swap_eyes();
        let right = read(&self.framebuffer);
        self.framebuffer.swap_eyes();
        [left, right]
    }

    /// One mono frame of the same race, resolved by the window's own call when `resolved`.
    fn mono(&mut self, resolved: bool) -> Vec<u8> {
        step(&mut self.race);
        let view = self.framebuffer.view().clone();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.scene.render(
            Encoding {
                gpu: Gpu {
                    device: &self.device,
                    queue: &self.queue,
                    view: &view,
                },
                encoder: &mut encoder,
            },
            &self.race,
            (0.0, 0.0, RENDER as f32, RENDER as f32),
            self.settings(),
            WindowEffects::default(),
        );
        if resolved {
            let _ = self.framebuffer.resolve_scene(
                &self.device,
                &self.queue,
                &mut encoder,
                RECT,
                &Self::presentation(Reconstruction::Fsr3),
                self.scene.temporal(0),
                None,
            );
        }
        self.queue.submit(Some(encoder.finish()));
        pixels(&self.device, &self.queue, self.framebuffer.output_texture())
    }
}

/// At `3D Power` 0 the two eyes are one camera, so several frames of temporal reconstruction
/// give both the same bytes. Fails when the eyes share a chain (the right eye then reprojects
/// the left eye's frame of the same instant and ends a step ahead).
#[test]
fn at_zero_power_both_eyes_reconstruct_the_same_picture() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let zero = EyePair { a: 0.0, b: 0.0 };
    for frame in 0..6 {
        let [left, right] = rig.stereo(zero, Reconstruction::Fsr3, true);
        assert!(rig.framebuffer.temporal_upscaler_viable());
        assert!(left.iter().any(|&byte| byte != 0), "frame {frame}: drawn");
        assert!(left == right, "frame {frame}: the eyes differ");
    }
}

/// Mono frames drawn first (the game draws one while loading, and a player may switch 3D on
/// mid race) do not put the eyes' jitter out of step: at `3D Power` 0 both still show one
/// picture. Fails when only the left eye's history counts them.
#[test]
fn mono_frames_before_3d_leave_the_eyes_in_step() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for _ in 0..3 {
        rig.mono(true);
    }
    for frame in 0..4 {
        let [left, right] = rig.stereo(EyePair { a: 0.0, b: 0.0 }, Reconstruction::Fsr3, true);
        assert!(left == right, "frame {frame}: the eyes differ");
    }
}

/// The temporal path ran: what the eyes show is not the spatial ladder's picture.
#[test]
fn the_eyes_are_reconstructed_temporally() {
    let (Some(mut temporal), Some(mut spatial)) = (Rig::new(), Rig::new()) else {
        return;
    };
    let mut pictures = None;
    for _ in 0..4 {
        pictures = Some((
            temporal.stereo(HD_PAIR, Reconstruction::Fsr3, true),
            spatial.stereo(HD_PAIR, Reconstruction::Fsr1, true),
        ));
    }
    let (temporal, spatial) = pictures.expect("four frames");
    assert!(temporal[0] != spatial[0] && temporal[1] != spatial[1]);
    assert!(temporal[0] != temporal[1], "the eyes are two cameras");
}

/// Each eye's picture is what its camera gives when it is the only eye with anything to share:
/// mirroring the pair swaps the two eyes' outputs exactly, the right eye drawn second in one
/// run being drawn first in the other. Fails when the eyes share a chain or a history, and
/// when an eye is resolved from the other's depth or velocity (resolving both after both are
/// drawn gives the first eye the second's buffers, in one run only).
#[test]
fn mirroring_the_pair_swaps_the_eyes_pictures_exactly() {
    let (Some(mut straight), Some(mut mirrored)) = (Rig::new(), Rig::new()) else {
        return;
    };
    let mirror = EyePair {
        a: -HD_PAIR.a,
        b: -HD_PAIR.b,
    };
    for frame in 0..6 {
        let [left, right] = straight.stereo(HD_PAIR, Reconstruction::Fsr3, true);
        let [mirrored_left, mirrored_right] = mirrored.stereo(mirror, Reconstruction::Fsr3, true);
        assert!(left != right, "frame {frame}: the eyes are two cameras");
        assert!(
            left == mirrored_right,
            "frame {frame}: the left eye differs"
        );
        assert!(
            right == mirrored_left,
            "frame {frame}: the right eye differs"
        );
    }
}

/// Switching 3D on forgets what the mono frames left behind: the first stereo frame is the one
/// a framebuffer that never resolved them shows.
#[test]
fn switching_3d_on_drops_the_mono_history() {
    let (Some(mut used), Some(mut fresh)) = (Rig::new(), Rig::new()) else {
        return;
    };
    for _ in 0..3 {
        used.mono(true);
        fresh.mono(false);
    }
    let used = used.stereo(HD_PAIR, Reconstruction::Fsr3, true);
    let fresh = fresh.stereo(HD_PAIR, Reconstruction::Fsr3, true);
    assert!(used[0] == fresh[0], "the left eye kept the mono history");
    assert!(used[1] == fresh[1], "the right eye kept a history");
}

/// Switching 3D off forgets what the eyes left behind, and switching it on again forgets the
/// mono frames between.
#[test]
fn switching_3d_off_and_on_again_drops_the_history_each_time() {
    let (Some(mut used), Some(mut fresh)) = (Rig::new(), Rig::new()) else {
        return;
    };
    for _ in 0..3 {
        used.stereo(HD_PAIR, Reconstruction::Fsr3, true);
        fresh.stereo(HD_PAIR, Reconstruction::Fsr3, false);
    }
    assert!(
        used.mono(true) == fresh.mono(true),
        "3D off kept the eyes' history"
    );
    let used = used.stereo(HD_PAIR, Reconstruction::Fsr3, true);
    let fresh = fresh.stereo(HD_PAIR, Reconstruction::Fsr3, true);
    assert!(used[0] == fresh[0], "the left eye kept the mono history");
    assert!(used[1] == fresh[1], "the right eye kept a history");
}
