//! The `perf-probe` renders of a captured frame (`bench`): the harness `capture` calls once its
//! race has run, over the scene it drew.

use super::*;

/// What the harness draws with.
pub(super) struct Probe<'a> {
    pub(super) device: &'a wgpu::Device,
    pub(super) queue: &'a wgpu::Queue,
    pub(super) adapter: wgpu::AdapterInfo,
    pub(super) scene: &'a mut Scene,
    pub(super) race: &'a Race,
    pub(super) view: &'a wgpu::TextureView,
    pub(super) viewport: (f32, f32, f32, f32),
    pub(super) options: &'a CaptureOptions,
    pub(super) camera_jitter: Option<u32>,
    pub(super) spectrum: &'a spectrum::Bands,
}

/// Benches the frame: `OAG_RENDER_BENCH` and `OAG_RENDER_GPU_BENCH`, see [`bench`].
pub(super) fn run(probe: Probe<'_>) {
    let Probe {
        device,
        queue,
        adapter,
        scene,
        race,
        view,
        viewport,
        options,
        camera_jitter,
        spectrum,
    } = probe;
    let split = race.view_state().viewport_count() > 1;
    let pacer = bench::TickPacer::from_env();
    if !split && !race.windowed() {
        bench::run(device, queue, |encoder, timestamps| {
            if pacer.starts_tick() {
                scene.forget_shadow_gathers();
            }
            scene.render(
                oag_raceplay::Encoding {
                    gpu: oag_raceplay::Gpu {
                        device,
                        queue,
                        view,
                    },
                    encoder,
                },
                race,
                viewport,
                oag_raceplay::ViewSettings {
                    fov: options.fov,
                    cull: options.frustum_culling,
                    pvs_cull: options.pvs_culling,
                    anim_seconds: options.anim_seconds,
                    shadows: options.shadows,
                    camera_jitter,
                    zone_spectrum: spectrum,
                    portal: None,
                },
                oag_raceplay::WindowEffects {
                    motion_blur: options.motion_blur,
                    timestamps: timestamps.scene,
                    blur_timestamps: timestamps.blur,
                    hd_bloom_timestamps: timestamps.bloom,
                    ..Default::default()
                },
            );
        });
    }
    // The whole frame as the window submits it, one view or many: what
    // `bench::run` leaves out (finishing and submitting the encoder).
    // A windowed race is benched window by window, each its own encoder and submission
    // as the window's frame loop makes them (the scene side of the chain: the resolve,
    // HUD and composite are the same per window whatever this lane changes).
    let windowed = race.windowed();
    let seats: Vec<usize> = (0..race.windows().len())
        .map(|window| race.window_drawn(window).len())
        .collect();
    let bench_views = if windowed {
        seats.iter().sum()
    } else {
        race.views_drawn()
    };
    bench::run_split(device, queue, &adapter, bench_views, |timers| {
        if pacer.starts_tick() {
            scene.forget_shadow_gathers();
        }
        if windowed {
            let mut rest = &mut *timers;
            // The first window that draws does the frame's shared work, the rest read it.
            let mut shared = false;
            for (window, &count) in seats.iter().enumerate() {
                let (own, tail) = rest.split_at_mut(count.min(rest.len()));
                rest = tail;
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("race bench window"),
                });
                scene.render_window(
                    oag_raceplay::Encoding {
                        gpu: oag_raceplay::Gpu {
                            device,
                            queue,
                            view,
                        },
                        encoder: &mut encoder,
                    },
                    race,
                    oag_raceplay::Placement {
                        window,
                        area: viewport,
                        shared,
                    },
                    oag_raceplay::ViewSettings {
                        fov: options.fov,
                        cull: options.frustum_culling,
                        pvs_cull: options.pvs_culling,
                        anim_seconds: options.anim_seconds,
                        shadows: options.shadows,
                        camera_jitter,
                        zone_spectrum: spectrum,
                        portal: None,
                    },
                    oag_raceplay::WindowEffects {
                        motion_blur: options.motion_blur,
                        view_timers: own,
                        ..Default::default()
                    },
                );
                shared |= count > 0;
                queue.submit(Some(encoder.finish()));
            }
            return;
        }
        if split {
            scene.render_viewports(
                oag_raceplay::Gpu {
                    device,
                    queue,
                    view,
                },
                race,
                viewport,
                oag_raceplay::ViewSettings {
                    fov: options.fov,
                    cull: options.frustum_culling,
                    pvs_cull: options.pvs_culling,
                    anim_seconds: options.anim_seconds,
                    shadows: options.shadows,
                    camera_jitter,
                    zone_spectrum: spectrum,
                    portal: None,
                },
                oag_raceplay::WindowEffects {
                    motion_blur: options.motion_blur,
                    view_timers: timers,
                    ..Default::default()
                },
            );
            return;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("race bench frame"),
        });
        let timer = timers.first_mut().and_then(Option::as_mut);
        scene.render(
            oag_raceplay::Encoding {
                gpu: oag_raceplay::Gpu {
                    device,
                    queue,
                    view,
                },
                encoder: &mut encoder,
            },
            race,
            viewport,
            oag_raceplay::ViewSettings {
                fov: options.fov,
                cull: options.frustum_culling,
                pvs_cull: options.pvs_culling,
                anim_seconds: options.anim_seconds,
                shadows: options.shadows,
                camera_jitter,
                zone_spectrum: spectrum,
                portal: None,
            },
            oag_raceplay::WindowEffects {
                motion_blur: options.motion_blur,
                timestamps: timer
                    .as_deref()
                    .and_then(oag_gpu::timing::PassTimer::writes),
                ..Default::default()
            },
        );
        if let Some(timer) = timer {
            timer.resolve(&mut encoder);
        }
        queue.submit(Some(encoder.finish()));
    });
}
