//! A whole race, frame by frame, measured: `OAG_RENDER_BENCH_RACE=<stem>`.
//!
//! [`bench`](super::bench) re-draws **one** captured tick. This drives the race
//! from the start to the player's own last crossing, one simulation tick and
//! one drawn frame at a time, and records what each frame cost, so a lap that
//! is slow in one corner shows up where a single frame would never look.
//!
//! Per frame, kept apart because they answer different questions:
//!
//! - `tick_us`: the simulation step (and the audio cue drain that rides it, on
//!   the null backend).
//! - `record_us`, `submit_us`, `cpu_us` (their sum): CPU time to encode the
//!   scene and to finish and submit the encoder.
//! - `gpu_scene_us`, `gpu_blur_us`, `gpu_bloom_us`, `gpu_us`: the GPU's own
//!   timestamps around the race pass and the two post chains, read back late
//!   without waiting, so the pipeline is not drained to take them. Empty where
//!   the device has no timestamps or a chain did not run.
//! - `frame_us`: the wall time from the previous frame's start to this one's,
//!   with no idle between frames and at most [`IN_FLIGHT`] submissions
//!   outstanding. That is the throughput a frame budget is read against.
//! - `draws`, `culled`, `triangles`: what the scene submitted.
//!
//! **The scene only, no HUD**, which is what the single-frame bench measures.
//! **One view or a split** (`--players 2 --split-cut horizontal|vertical`):
//! a split is drawn by `Scene::render_viewports`, which records and submits
//! its own command buffers, so its `record_us` is the whole call (the submit
//! is inside it, `submit_us` is empty) and the GPU columns are one timestamped
//! scene pass per view (`gpu_view<N>_us`, `gpu_scene_us` their sum). It draws
//! no motion blur or bloom chain, so those columns stay empty. A multi-window
//! race is refused by name. **3D** (`OAG_STEREO`, [`crate::stereo`]) draws both eyes by
//! `Scene::render_stereo`, which submits each eye's commands: `record_us` is the whole call,
//! the GPU columns are both eyes' sums, and `gpu_eye<N>_us` and `cpu_eye<N>_us` hold an eye
//! each. Laying the eyes into the output is not drawn. The player's
//! craft is on `--autopilot` when the caller says so; the race ends on the
//! player's own crossing (not when the AI field is done), or at the tick cap
//! (`--ticks`, [`DEFAULT_TICK_CAP`] when zero), in which case the result says
//! `finished: false`.
//!
//! Writes `<stem>.csv` (every frame) and `<stem>.json` (the summary and
//! everything needed to reproduce the run). `scripts/bench-render.py` is the
//! matrix, the lock and the comparison; `docs/tools/render-bench.md` is the
//! guide.

use anyhow::{Context, Result, bail};
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::PathBuf;
use web_time::Instant;

use super::{CaptureOptions, HeldButtons, advance_one_tick, spectrum};
use crate::benchmark::stats::{Summary, json_string, summarise};
use oag_gpu::timing::{PassTimer, Reading};
use oag_raceplay::{Race, Scene};

mod passes;
use passes::{EYE_SLOTS, Labelled};

/// The environment variable that turns the bench on: the output path without
/// its extension.
pub(super) const ENV: &str = "OAG_RENDER_BENCH_RACE";

/// Submissions allowed to be outstanding on the GPU. Two is a double-buffered
/// window: the CPU records frame N while the GPU draws frame N-1, which is what
/// a vsynced window does. **Chosen, not measured.**
const IN_FLIGHT: usize = 2;

/// The tick cap when `--ticks` is zero: thirty minutes of racing. Chosen.
const DEFAULT_TICK_CAP: u32 = 60 * 60 * 30;

/// Frames left out of the summary (not the CSV): the first drawn frames pay
/// pipeline and buffer first use. Chosen.
const WARMUP_FRAMES: usize = 60;

/// Whether the environment asks for a race bench, and where it writes.
pub(super) fn requested() -> Option<PathBuf> {
    std::env::var_os(ENV)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Everything the loop draws with, borrowed from `capture`.
pub(super) struct Rig<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub adapter: wgpu::AdapterInfo,
    pub scene: &'a mut Scene,
    pub race: &'a mut Race,
    pub view: &'a wgpu::TextureView,
    pub viewport: (f32, f32, f32, f32),
    pub camera_jitter: Option<u32>,
    pub held: &'a mut HeldButtons,
    pub audio: &'a mut oag_sound::Audio,
    pub options: &'a CaptureOptions,
    pub title: &'static str,
    /// Both eyes of a 3D race; `None` draws mono.
    pub stereo: Option<Eyes<'a>>,
}

/// A 3D bench's eyes: how they lie apart, and the right one's target.
pub(super) struct Eyes<'a> {
    pub stereo: crate::stereo::Stereo,
    pub right: &'a wgpu::TextureView,
}

/// Which timers a frame holds and what they add up to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Scene, blur and bloom of the one view.
    One,
    /// A scene pass per view.
    Split,
    /// Scene, blur and bloom of each eye, left first.
    Eyes,
}

/// One frame's numbers. `NaN` is a reading that never came.
struct Frame {
    tick: u64,
    lap: u32,
    tick_us: f64,
    record_us: f64,
    submit_us: f64,
    frame_us: f64,
    /// One entry per timer, laid out as `shape` says.
    gpu: Vec<f64>,
    shape: Shape,
    /// CPU time of each eye's recording and submission, 3D only.
    cpu_eyes: [f64; 2],
    draws: u32,
    culled: u32,
    triangles: u32,
}

impl Frame {
    fn cpu_us(&self) -> f64 {
        self.record_us
            + if self.submit_us.is_finite() {
                self.submit_us
            } else {
                0.0
            }
    }

    /// The scene passes: the one pass of a single view, the sum over a split's or both eyes'.
    fn gpu_scene_us(&self) -> f64 {
        match self.shape {
            Shape::Split => self.gpu_us(),
            Shape::One | Shape::Eyes => self.gpu_slot_us(0),
        }
    }

    /// The blur and bloom chains: a split's are untimed.
    fn gpu_chain_us(&self, slot: usize) -> f64 {
        match self.shape {
            Shape::Split => f64::NAN,
            Shape::One | Shape::Eyes => self.gpu_slot_us(slot),
        }
    }

    /// Timer `slot` of every eye, summed.
    fn gpu_slot_us(&self, slot: usize) -> f64 {
        sum(self.gpu.iter().skip(slot).step_by(EYE_SLOTS))
    }

    fn gpu_us(&self) -> f64 {
        sum(&self.gpu)
    }

    /// View `view` of a split, or eye `view` of a 3D frame.
    fn gpu_view_us(&self, view: usize) -> f64 {
        match self.shape {
            Shape::Split => self.gpu.get(view).copied().unwrap_or(f64::NAN),
            Shape::One | Shape::Eyes => sum(self.gpu.iter().skip(view * EYE_SLOTS).take(EYE_SLOTS)),
        }
    }
}

/// The readings that came, added up; `NaN` when none did.
fn sum<'a>(readings: impl IntoIterator<Item = &'a f64>) -> f64 {
    readings
        .into_iter()
        .copied()
        .filter(|v| v.is_finite())
        .reduce(|a, b| a + b)
        .unwrap_or(f64::NAN)
}

/// Runs the race to its end, draws every frame, and writes the result files.
///
/// # Errors
///
/// A split or multi-window race, or a result file that cannot be written.
pub(super) fn run(stem: &std::path::Path, rig: Rig<'_>) -> Result<()> {
    let Rig {
        device,
        queue,
        adapter,
        scene,
        race,
        view,
        viewport,
        camera_jitter,
        held,
        audio,
        options,
        title,
        stereo,
    } = rig;
    if race.windowed() {
        bail!("{ENV}: a multi-window race is not benched here, it has one window");
    }
    let split = race.view_state().viewport_count() > 1;
    let shape = match (split, &stereo) {
        (true, _) => Shape::Split,
        (false, Some(_)) => Shape::Eyes,
        (false, None) => Shape::One,
    };
    let views = match shape {
        Shape::One => 1,
        Shape::Split => race.views_drawn(),
        Shape::Eyes => 2,
    };
    let cap = if options.ticks > 0 {
        options.ticks
    } else {
        DEFAULT_TICK_CAP
    };
    let slots = if split { views } else { views * EYE_SLOTS };
    let mut timers: Vec<Option<PassTimer>> =
        (0..slots).map(|_| PassTimer::new(device, queue)).collect();
    let timed = timers.iter().all(Option::is_some);
    // A split's views may be recorded on other threads, which find nothing armed.
    let mut labelled = (!split)
        .then(|| Labelled::new(device, queue, views))
        .flatten();
    let mut gpu: Vec<Vec<f64>> = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    // `None` is a submission that never reached the driver: waiting on it waits for all work.
    let mut in_flight: VecDeque<Option<wgpu::SubmissionIndex>> = VecDeque::new();
    let load_start = crate::benchmark::load_average();
    let begun = Instant::now();
    let mut previous: Option<Instant> = None;
    let mut finished = false;
    let mut tick = 0u32;
    while tick < cap {
        if in_flight.len() >= IN_FLIGHT
            && let Some(index) = in_flight.pop_front()
        {
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: index,
                timeout: None,
            });
        }
        let start = Instant::now();
        let frame_us = previous.map_or(f64::NAN, |p| (start - p).as_secs_f64() * 1e6);
        previous = Some(start);

        advance_one_tick(race, held, audio, options, tick);
        tick += 1;
        let tick_us = start.elapsed().as_secs_f64() * 1e6;
        if race.core.sim.finished() {
            // The player's crossing ends the bench; the field running on
            // under the end-race screens is not what a lap costs.
            finished = true;
            break;
        }

        // `OAG_SKIP_PASSES=writes` drops writes only after the first frame.
        if !frames.is_empty() {
            oag_gpu::skip::arm_writes(device);
        }
        let index = frames.len() as u64;
        collect(device, &mut timers, &mut gpu);
        if let Some(labelled) = &mut labelled {
            labelled.collect(device);
        }
        gpu.push(vec![f64::NAN; slots]);
        for timer in timers.iter_mut().flatten() {
            timer.begin(index);
        }
        if scene.sync_zone_grade(race) {
            scene.rebind_zone_art(device, queue);
        }
        let spectrum = spectrum::zone_spectrum(options, audio);
        let record = Instant::now();
        let stats;
        let mut submit_us = f64::NAN;
        let mut encoder = None;
        let mut cpu_eyes = [f64::NAN; 2];
        if let Some(labelled) = &mut labelled {
            labelled.begin(0, index);
        }
        let settings = oag_raceplay::ViewSettings {
            fov: options.fov,
            cull: options.frustum_culling,
            pvs_cull: options.pvs_culling,
            anim_seconds: options.anim_seconds,
            shadows: options.shadows,
            camera_jitter,
            zone_spectrum: &spectrum,
            portal: None,
        };
        let target = oag_raceplay::Gpu {
            device,
            queue,
            view,
        };
        if split {
            // Records and submits inside the call; the empty submission below
            // only names the point the frame-in-flight window waits on.
            stats = scene.render_viewports(
                target,
                race,
                viewport,
                settings,
                oag_raceplay::WindowEffects {
                    motion_blur: options.motion_blur,
                    view_timers: &mut timers,
                    ..Default::default()
                },
            );
        } else if let Some(Eyes { stereo, right }) = &stereo {
            let (left_timers, right_timers) = timers.split_at(EYE_SLOTS);
            let mut eyes = [oag_present::perf::SceneStats::default(); 2];
            let mut eye_start = record;
            stats = scene.render_stereo(
                [
                    target,
                    oag_raceplay::Gpu {
                        view: right,
                        ..target
                    },
                ],
                race,
                viewport,
                (
                    settings,
                    [left_timers, right_timers]
                        .map(|timers| passes::effects(options.motion_blur, timers)),
                ),
                (stereo.pair, stereo.output),
                |side, drawn, _, encoding| {
                    let eye = side.index();
                    eyes[eye] = drawn;
                    if let Some(labelled) = &mut labelled {
                        labelled.end(eye, encoding.encoder);
                        if eye == 0 {
                            labelled.begin(1, index);
                        }
                    }
                    let now = Instant::now();
                    cpu_eyes[eye] = (now - eye_start).as_secs_f64() * 1e6;
                    eye_start = now;
                },
            );
            // The eyes are submitted: their brackets are copied out by a submission of their
            // own, which is also the one the frame-in-flight window waits on.
            let mut readings = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("race bench readings"),
            });
            for (timers, drawn) in timers.chunks_mut(EYE_SLOTS).zip(&eyes) {
                passes::resolve(timers, drawn, &mut readings);
            }
            encoder = Some(readings);
        } else {
            let mut frame_encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("race bench frame"),
                });
            stats = scene.render(
                oag_raceplay::Encoding {
                    gpu: target,
                    encoder: &mut frame_encoder,
                },
                race,
                viewport,
                settings,
                passes::effects(options.motion_blur, &timers),
            );
            passes::resolve(&mut timers, &stats, &mut frame_encoder);
            if let Some(labelled) = &mut labelled {
                labelled.end(0, &mut frame_encoder);
            }
            encoder = Some(frame_encoder);
        }
        let recorded = record.elapsed().as_secs_f64() * 1e6;
        if let Some(encoder) = encoder {
            let submit = Instant::now();
            in_flight.push_back(queue.submit(Some(encoder.finish())));
            submit_us = submit.elapsed().as_secs_f64() * 1e6;
        } else {
            in_flight.push_back(queue.submit(std::iter::empty()));
        }
        frames.push(Frame {
            tick: race.core.sim.world.tick,
            lap: race.core.sim.world.race[0].lap,
            tick_us,
            record_us: recorded,
            submit_us,
            frame_us,
            gpu: Vec::new(),
            shape,
            cpu_eyes,
            draws: stats.draws_submitted,
            culled: stats.draws_culled,
            triangles: stats.triangles,
        });
    }
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    // The tail of the readings, which land after the last frame is submitted.
    for _ in 0..4 {
        collect(device, &mut timers, &mut gpu);
        if let Some(labelled) = &mut labelled {
            labelled.collect(device);
        }
    }
    for (frame, readings) in frames.iter_mut().zip(&gpu) {
        frame.gpu.clone_from(readings);
    }
    let wall = begun.elapsed().as_secs_f64();
    let load_end = crate::benchmark::load_average();

    let csv = csv(&frames);
    let facts = Facts {
        title,
        adapter: &adapter,
        timestamps: timed,
        finished,
        wall,
        load_start,
        load_end,
        cap,
        views,
        shape,
        stereo: stereo.as_ref().map(|eyes| eyes.stereo),
        labelled: labelled.as_ref(),
        race,
        options,
    };
    let json = json(&frames, &facts);
    let beside = |extension: &str| {
        let mut name = stem.as_os_str().to_owned();
        name.push(".");
        name.push(extension);
        PathBuf::from(name)
    };
    let csv_path = beside("csv");
    let json_path = beside("json");
    if let Some(parent) = json_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    std::fs::write(&csv_path, csv).with_context(|| format!("writing {}", csv_path.display()))?;
    std::fs::write(&json_path, json).with_context(|| format!("writing {}", json_path.display()))?;
    println!(
        "race bench: {} frame(s) over {} tick(s), finished {finished}, state hash {:016x}, wrote {}",
        frames.len(),
        race.core.sim.world.tick,
        race.core.sim.state_hash(),
        json_path.display()
    );
    Ok(())
}

/// Files the GPU readings that have landed under the frames they name.
fn collect(device: &wgpu::Device, timers: &mut [Option<PassTimer>], gpu: &mut [Vec<f64>]) {
    for (slot, timer) in timers.iter_mut().enumerate() {
        let Some(timer) = timer else { continue };
        let mut readings: [Option<Reading>; 4] = [None; 4];
        timer.drain(device, &mut readings);
        for reading in readings.into_iter().flatten() {
            if let Some(cell) = usize::try_from(reading.frame)
                .ok()
                .and_then(|f| gpu.get_mut(f))
                .and_then(|entry| entry.get_mut(slot))
            {
                *cell = f64::from(reading.seconds) * 1e6;
            }
        }
    }
}

fn csv(frames: &[Frame]) -> String {
    let (views, name) = match frames.first().map(|f| (f.shape, f.gpu.len())) {
        Some((Shape::Split, views)) => (views, "view"),
        Some((Shape::Eyes, _)) => (2, "eye"),
        _ => (0, ""),
    };
    let mut out = String::from(
        "frame,tick,lap,tick_us,record_us,submit_us,cpu_us,frame_us,gpu_scene_us,gpu_blur_us,gpu_bloom_us,gpu_us,draws,culled,triangles",
    );
    for view in 0..views {
        let _ = write!(out, ",gpu_{name}{view}_us");
    }
    out.push('\n');
    let cell = |v: f64| {
        if v.is_finite() {
            format!("{v:.1}")
        } else {
            String::new()
        }
    };
    for (index, f) in frames.iter().enumerate() {
        let _ = write!(
            out,
            "{index},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            f.tick,
            f.lap,
            cell(f.tick_us),
            cell(f.record_us),
            cell(f.submit_us),
            cell(f.cpu_us()),
            cell(f.frame_us),
            cell(f.gpu_scene_us()),
            cell(f.gpu_chain_us(1)),
            cell(f.gpu_chain_us(2)),
            cell(f.gpu_us()),
            f.draws,
            f.culled,
            f.triangles
        );
        for view in 0..views {
            let _ = write!(out, ",{}", cell(f.gpu_view_us(view)));
        }
        out.push('\n');
    }
    out
}

struct Facts<'a> {
    title: &'static str,
    adapter: &'a wgpu::AdapterInfo,
    timestamps: bool,
    finished: bool,
    wall: f64,
    load_start: String,
    load_end: String,
    cap: u32,
    views: usize,
    shape: Shape,
    stereo: Option<crate::stereo::Stereo>,
    labelled: Option<&'a Labelled>,
    race: &'a Race,
    options: &'a CaptureOptions,
}

fn summary_line(values: impl Iterator<Item = f64>) -> String {
    let values: Vec<f64> = values.collect();
    summarise(&values)
        .as_ref()
        .map_or_else(|| "null".to_string(), Summary::json)
}

/// The metrics a summary reports: name and how to read it off a frame.
type Read = fn(&Frame) -> f64;

const METRICS: [(&str, Read); 11] = [
    ("tick_us", |f| f.tick_us),
    ("record_us", |f| f.record_us),
    ("submit_us", |f| f.submit_us),
    ("cpu_us", Frame::cpu_us),
    ("frame_us", |f| f.frame_us),
    ("gpu_scene_us", Frame::gpu_scene_us),
    ("gpu_blur_us", |f| f.gpu_chain_us(1)),
    ("gpu_bloom_us", |f| f.gpu_chain_us(2)),
    ("gpu_us", Frame::gpu_us),
    ("draws", |f| f64::from(f.draws)),
    ("triangles", |f| f64::from(f.triangles)),
];

fn json(frames: &[Frame], facts: &Facts<'_>) -> String {
    let counted = &frames[WARMUP_FRAMES.min(frames.len())..];
    let world = &facts.race.core.sim.world;
    let o = facts.options;
    let a = facts.adapter;
    let settings = [
        ("size", format!("{}x{}", o.size.0, o.size.1)),
        ("msaa", format!("{:?}", o.msaa)),
        ("shadows", format!("{:?}", o.shadows)),
        ("motion_blur", format!("{:?}", o.motion_blur)),
        (
            "motion_blur_resolution",
            o.motion_blur_resolution.name().to_string(),
        ),
        ("anisotropy", format!("{:?}", o.anisotropy)),
        ("model_detail", format!("{:?}", o.model_detail)),
        ("texture_detail", format!("{:?}", o.texture_detail)),
        ("trail_order", format!("{:?}", o.trail_order)),
        ("scenery_sort", format!("{:?}", o.scenery_sort)),
        ("trail_length", format!("{:?}", o.trail_length)),
        ("weather", format!("{:?}", o.weather)),
        ("frustum_culling", format!("{:?}", o.frustum_culling)),
        ("pvs_culling", format!("{:?}", o.pvs_culling)),
        ("camera_view", format!("{:?}", o.camera_view)),
        ("fov", format!("{:?}", o.fov)),
        ("presented", format!("{}", o.presented.is_some())),
        ("autopilot", format!("{}", o.autopilot)),
    ];
    let split_settings = [
        ("views", facts.views.to_string()),
        ("split_cut", o.cut.name().to_string()),
    ];
    let settings: Vec<(&str, String)> = settings
        .into_iter()
        .chain(
            split_settings
                .into_iter()
                .filter(|_| facts.shape == Shape::Split),
        )
        .chain(
            facts
                .stereo
                .map(|s| ("stereo", format!("A {:.6} B {:.6}", s.pair.a, s.pair.b))),
        )
        .collect();
    let mut out = String::from("{\n");
    let mut put = |key: &str, value: String| {
        let _ = writeln!(out, "  {}: {value},", json_string(key));
    };
    put("format", "1".to_string());
    put("title", json_string(facts.title));
    put("git_hash", json_string(oag_net::GIT_HASH));
    put(
        "build",
        json_string(&crate::benchmark::report::build_label()),
    );
    put(
        "adapter",
        crate::benchmark::report::adapter_json(a, facts.timestamps),
    );
    put(
        "settings",
        format!(
            "{{{}}}",
            settings
                .iter()
                .map(|(k, v)| format!("{}: {}", json_string(k), json_string(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );
    put("mode", json_string(world.mode().name()));
    put(
        "laps_target",
        world
            .laps_target()
            .map_or_else(|| "null".to_string(), |n| n.to_string()),
    );
    put("people", o.players.to_string());
    put("tick_cap", facts.cap.to_string());
    put("finished", facts.finished.to_string());
    put("final_tick", world.tick.to_string());
    put(
        "final_state_hash",
        json_string(&format!("{:016x}", facts.race.core.sim.state_hash())),
    );
    put("frames", frames.len().to_string());
    put("warmup_frames_excluded", WARMUP_FRAMES.to_string());
    put("wall_seconds", format!("{:.3}", facts.wall));
    put("load_average_start", json_string(&facts.load_start));
    put("load_average_end", json_string(&facts.load_end));
    let metrics = METRICS
        .iter()
        .map(|(name, read)| {
            format!(
                "    {}: {}",
                json_string(name),
                summary_line(counted.iter().map(read))
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let of_views: Vec<(String, String)> = (0..facts.views)
        .flat_map(|view| {
            let gpu = summary_line(counted.iter().map(|f| f.gpu_view_us(view)));
            match facts.shape {
                Shape::One => Vec::new(),
                Shape::Split => vec![(format!("gpu_view{view}_us"), gpu)],
                Shape::Eyes => vec![
                    (format!("gpu_eye{view}_us"), gpu),
                    (
                        format!("cpu_eye{view}_us"),
                        summary_line(counted.iter().map(|f| f.cpu_eyes[view])),
                    ),
                ],
            }
        })
        .collect();
    let view_metrics: String = of_views
        .iter()
        .map(|(name, line)| format!(",\n    {}: {line}", json_string(name)))
        .collect();
    put("metrics", format!("{{\n{metrics}{view_metrics}\n  }}"));
    if let Some(labelled) = facts.labelled {
        put("passes", labelled.json(WARMUP_FRAMES as u64));
    }
    let last_lap = frames.iter().map(|f| f.lap).max().unwrap_or(0);
    let laps = (1..=last_lap)
        .map(|lap| {
            let of = |read: Read| summary_line(counted.iter().filter(|f| f.lap == lap).map(read));
            format!(
                "    {{\"lap\": {lap}, \"frame_us\": {}, \"cpu_us\": {}, \"gpu_us\": {}}}",
                of(|f| f.frame_us),
                of(Frame::cpu_us),
                of(Frame::gpu_us)
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    // Last key: no trailing comma.
    let _ = write!(out, "  \"per_lap\": [\n{laps}\n  ]\n}}\n");
    out
}
