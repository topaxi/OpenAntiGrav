//! What the bench reads beyond the scene, blur and bloom timers: every other pass by its own
//! label, and a 3D frame's two eyes apart.
//!
//! [`PASSES_ENV`] turns the labelled passes on (`bench-render.py --passes`): each render and
//! compute pass that names itself (`oag_gpu::timing::stamp`) is timed under its label and its
//! eye. Off, a pass writes no timestamp but the bracketed ones.

use oag_gpu::timing::{Half, PassReading, PassTimer};
use oag_raceplay::WindowEffects;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The environment variable that times every labelled pass.
const PASSES_ENV: &str = "OAG_RENDER_BENCH_PASSES";

/// Labelled passes one eye may hold: HD's frame takes about 60 (two or three per craft, the
/// advert cards, the glass, the chains).
const PASS_PAIRS: usize = 128;

/// The timers of one eye's bracketed work: scene pass, motion blur, HD's bloom.
pub(super) const EYE_SLOTS: usize = 3;

/// The effects a view of its own is drawn with, bracketed by `timers` (scene, blur, bloom).
pub(super) fn effects<'a>(
    motion_blur: oag_display::display::MotionBlur,
    timers: &'a [Option<PassTimer>],
) -> WindowEffects<'a> {
    let [scene, blur, bloom] = timers else {
        unreachable!("three timers for one view");
    };
    WindowEffects {
        motion_blur,
        timestamps: scene.as_ref().and_then(PassTimer::writes),
        blur_timestamps: blur.as_ref().and_then(|t| {
            Some(oag_post::motion_blur::ChainTimestamps {
                begin: Some(t.half_writes(Half::Begin)?),
                end: Some(t.half_writes(Half::End)?),
            })
        }),
        hd_bloom_timestamps: bloom.as_ref().and_then(|t| {
            Some(oag_post::hd_bloom::ChainTimestamps {
                begin: t.half_writes(Half::Begin)?,
                end: t.half_writes(Half::End)?,
            })
        }),
        ..Default::default()
    }
}

/// Copies out what `drawn`'s passes wrote into `timers`. A claim the chain did not write into is
/// given back, never resolved: four of those end every reading for the run
/// ([`PassTimer::abandon`]).
pub(super) fn resolve(
    timers: &mut [Option<PassTimer>],
    drawn: &oag_present::perf::SceneStats,
    encoder: &mut wgpu::CommandEncoder,
) {
    for (timer, encoded) in
        timers
            .iter_mut()
            .zip([true, drawn.blur_encoded, drawn.hd_bloom_encoded])
    {
        if let Some(timer) = timer {
            if encoded {
                timer.resolve(encoder);
            } else {
                timer.abandon();
            }
        }
    }
}

/// The labelled passes, a ring per eye; mono uses the first.
pub(super) struct Labelled {
    rings: Vec<PassTimer>,
    /// Per eye, per frame: what each label cost, in microseconds.
    frames: Vec<BTreeMap<u64, Vec<(&'static str, f64)>>>,
    scratch: Vec<PassReading>,
}

impl Labelled {
    /// `None` unless [`PASSES_ENV`] asks and the device can be timed.
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue, eyes: usize) -> Option<Self> {
        std::env::var_os(PASSES_ENV).filter(|v| !v.is_empty())?;
        let rings = (0..eyes)
            .map(|_| PassTimer::with_passes(device, queue, PASS_PAIRS))
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            frames: vec![BTreeMap::new(); rings.len()],
            rings,
            scratch: Vec::new(),
        })
    }

    /// Times the passes recorded on this thread from here on as eye `eye` of `frame`.
    pub(super) fn begin(&mut self, eye: usize, frame: u64) {
        self.rings[eye].begin(frame);
    }

    /// Ends eye `eye`'s passes, into the encoder that holds the last of them.
    pub(super) fn end(&mut self, eye: usize, encoder: &mut wgpu::CommandEncoder) {
        self.rings[eye].resolve(encoder);
    }

    pub(super) fn collect(&mut self, device: &wgpu::Device) {
        for (ring, frames) in self.rings.iter_mut().zip(&mut self.frames) {
            ring.drain_labelled(device, &mut self.scratch);
            for reading in self.scratch.drain(..) {
                frames
                    .entry(reading.frame)
                    .or_default()
                    .push((reading.label, f64::from(reading.seconds) * 1e6));
            }
        }
    }

    /// `"passes"`: per label, per eye, the mean over the measured frames past `warmup` (a frame
    /// that did not run the pass counts as nothing) and in how many of them it ran.
    pub(super) fn json(&self, warmup: u64) -> String {
        let mut labels: BTreeMap<&str, Vec<(f64, usize)>> = BTreeMap::new();
        let mut measured = Vec::new();
        for (eye, frames) in self.frames.iter().enumerate() {
            measured.push(frames.range(warmup..).count());
            for (label, us) in frames.range(warmup..).flat_map(|(_, passes)| passes) {
                let eyes = labels
                    .entry(label)
                    .or_insert_with(|| vec![(0.0, 0); self.frames.len()]);
                eyes[eye].0 += us;
                eyes[eye].1 += 1;
            }
        }
        let mut out = String::from("{");
        for (at, (label, eyes)) in labels.iter().enumerate() {
            let cells: Vec<String> = eyes
                .iter()
                .zip(&measured)
                .map(|((sum, ran), frames)| {
                    let mean = sum / (*frames).max(1) as f64;
                    format!("{{\"mean_us\": {mean:.2}, \"ran\": {ran}, \"frames\": {frames}}}")
                })
                .collect();
            let comma = if at == 0 { "" } else { "," };
            let _ = write!(out, "{comma}\n    \"{label}\": [{}]", cells.join(", "));
        }
        out.push_str("\n  }");
        out
    }
}
