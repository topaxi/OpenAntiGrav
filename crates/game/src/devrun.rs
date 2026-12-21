//! Developer switches for measuring the front end without a person at it: pre-seated
//! people, a timed button script and a once-a-second frame-time line.
//!
//! All three are off by default and none is a setting. They exist because the screens a
//! multiplayer measurement needs (WINDOW LAYOUT after the join screen) take two joined
//! pads to reach, and a measurement over ssh has no hands. Everything here is plain data;
//! the composition root (`session::devrun`) feeds it. **Chosen, not measured**: the
//! placeholder devices, the script syntax and the line's fields.

use oag_gameplay::PlayerInputs;
use oag_gameplay::input::Button;
use oag_input::lobby::Device;
use oag_input::pad::KeyboardId;
use oag_raceplay::Race;

/// The first id a placeholder keyboard seat takes. Far above any id the platform hands out
/// (a raw device index), so a real keyboard never meets a placeholder's seat.
pub const PLACEHOLDER_BASE: u32 = 0x4F41_4700;

/// The devices that seat `people` people without a real pad: seat 0 is the anonymous
/// keyboard (so the real keyboard can drive the screens), every further seat a placeholder
/// keyboard that no key ever matches.
///
/// A real pad connecting later takes the next free seat on the join screen the normal way
/// when the grid has one left; with every seat dealt it cannot, until a seat is freed.
#[must_use]
pub fn placeholder_devices(people: usize) -> Vec<Device> {
    (0..people)
        .map(|seat| {
            if seat == 0 {
                Device::Keyboard
            } else {
                Device::Keys(KeyboardId(PLACEHOLDER_BASE + seat as u32))
            }
        })
        .collect()
}

/// What a script step does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// A tap of this button: down for one frame, up on the next.
    Tap(Button),
    /// A tap from the placeholder keyboard of this seat (`cross@1`), which has no key to press.
    SeatTap(usize, Button),
    /// Destroy the GPU device, so the game meets a lost device (`lose-device`).
    LoseDevice,
    /// End the run (the window closes, the log flushes).
    Quit,
}

/// A timed script: `SECONDS:BUTTON` entries (`BUTTON@N` taps from the placeholder keyboard of seat N, which a `--preseat` seat has no key for), comma separated, e.g. `3:down,3.5:down,4:right,10:quit`.
///
/// Seconds count from the first frame the script is polled. An entry written `+SECONDS:BUTTON`
/// counts from the moment `--preseat` lands instead (from the first frame without it), so a
/// measurement does not depend on how long the boot took; the plain taps that got it through
/// the boot are dropped once it has. `quit` ends the run, so a
/// measurement under `timeout` still flushes its log.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Script {
    /// `(seconds, counted from the anchor, step, done)`, in time order within each base.
    steps: Vec<(f32, bool, Step, bool)>,
}

impl Script {
    /// Parses `text`.
    ///
    /// # Errors
    ///
    /// Names the first entry that is not `[+]SECONDS:BUTTON`, a negative time, or an unknown button.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut steps = Vec::new();
        for entry in text.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            let (at, what) = entry
                .split_once(':')
                .ok_or_else(|| format!("{entry:?} is not SECONDS:BUTTON"))?;
            let (relative, at) = at
                .trim()
                .strip_prefix('+')
                .map_or((false, at.trim()), |rest| (true, rest));
            let at: f32 = at
                .parse()
                .map_err(|_| format!("{entry:?}: {at:?} is not a number of seconds"))?;
            if !at.is_finite() || at < 0.0 {
                return Err(format!("{entry:?}: time must be zero or more"));
            }
            let what = what.trim();
            let button = |name: &str| {
                oag_core::buttons::button_from_name(name.trim())
                    .ok_or_else(|| format!("{entry:?}: {name:?} is not a button name or quit"))
            };
            let step = if what.eq_ignore_ascii_case("quit") {
                Step::Quit
            } else if what.eq_ignore_ascii_case("lose-device") {
                Step::LoseDevice
            } else if let Some((name, seat)) = what.split_once('@') {
                let seat: usize = seat
                    .trim()
                    .parse()
                    .map_err(|_| format!("{entry:?}: {seat:?} is not a seat number"))?;
                Step::SeatTap(seat, button(name)?)
            } else {
                Step::Tap(button(what)?)
            };
            steps.push((at, relative, step, false));
        }
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(Self { steps })
    }

    /// Whether the script has anything to do.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The steps now due, each handed out once: `elapsed` seconds since the first frame, and
    /// `anchored` seconds since `--preseat` landed (`None` before it has, which holds the
    /// `+` entries back).
    pub fn due(&mut self, elapsed: f32, anchored: Option<f32>) -> Vec<Step> {
        let mut out = Vec::new();
        for (at, relative, step, done) in &mut self.steps {
            // A plain tap is meant for the boot (language, logo); once `--preseat` has landed
            // it would hit the layout screen's rows instead, so it is dropped.
            if !*relative && anchored.is_some() && matches!(step, Step::Tap(_) | Step::SeatTap(..))
            {
                *done = true;
            }
            let clock = if *relative { anchored } else { Some(elapsed) };
            if !*done && clock.is_some_and(|clock| *at <= clock) {
                *done = true;
                out.push(*step);
            }
        }
        out
    }
}

/// What the once-a-second line reads, all the overlay's own figures.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading<'a> {
    /// The stage's name and, for a menu, the screen over it.
    pub stage: &'a str,
    /// The meter's frames per second.
    pub fps: f32,
    /// The meter's mean frame time, milliseconds.
    pub frame_ms: f32,
    /// The meter's 99th percentile, milliseconds.
    pub p99_ms: f32,
    /// The wall-clock CPU cost, milliseconds, when read.
    pub cpu_ms: Option<f32>,
    /// The scene's GPU cost, milliseconds, when read.
    pub gpu_ms: Option<f32>,
    /// The swapchain present cost, milliseconds, when read.
    pub present_ms: Option<f32>,
    /// The rate the loop is trying to present at.
    pub target_hz: u32,
    /// The window's inner size.
    pub window: (u32, u32),
    /// The surface (swapchain) size.
    pub surface: (u32, u32),
    /// The render extent, when a scene was drawn.
    pub render: Option<(u32, u32)>,
    /// How many CPU-governor knobs are held down (0 is full quality).
    pub governor: usize,
    /// Every separately-encoded pass's GPU time, milliseconds, by the overlay's row name, in
    /// the overlay's order: the rows `GpuCost::passes` carries, **hidden ones included**.
    pub passes: &'a [(&'static str, f32)],
    /// The step the glass and sea target is drawn at (`graphics.reflection_resolution`, the
    /// step `auto` is at), or `None` when no target is drawn.
    pub reflection: Option<&'static str>,
    /// The GPU chains timed apart from the scene pass and the labelled passes, milliseconds,
    /// each `None` until its first reading: HD/Fury's bloom, the motion blur, and the FSR 3
    /// chain at the render and at the presentation resolution (`perf::GpuCost`'s fields).
    pub chains: Chains,
}

/// See [`Reading::chains`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Chains {
    /// HD/Fury's bloom chain.
    pub post_chain_ms: Option<f32>,
    /// The motion blur chain.
    pub blur_ms: Option<f32>,
    /// The FSR 3 chain's render-resolution half.
    pub upscale_ms: Option<f32>,
    /// The FSR 3 chain's presentation-resolution half.
    pub upscale_presented_ms: Option<f32>,
}

/// The line, one `key=value` field after another so a script can split it.
#[must_use]
pub fn format_line(r: &Reading<'_>) -> String {
    let ms = |v: Option<f32>| v.map_or_else(|| "-".to_string(), |v| format!("{v:.2}"));
    let render = r
        .render
        .map_or_else(|| "-".to_string(), |(w, h)| format!("{w}x{h}"));
    format!(
        "frame-log stage={} fps={:.1} frame_ms={:.2} p99_ms={:.2} cpu_ms={} gpu_ms={} present_ms={} target_hz={} window={}x{} surface={}x{} render={} governor={} pass_ms={} reflection={} post_chain_ms={} blur_ms={} upscale_ms={} upscale_presented_ms={}",
        r.stage,
        r.fps,
        r.frame_ms,
        r.p99_ms,
        ms(r.cpu_ms),
        ms(r.gpu_ms),
        ms(r.present_ms),
        r.target_hz,
        r.window.0,
        r.window.1,
        r.surface.0,
        r.surface.1,
        render,
        r.governor,
        pass_field(r.passes),
        r.reflection.unwrap_or("-"),
        ms(r.chains.post_chain_ms),
        ms(r.chains.blur_ms),
        ms(r.chains.upscale_ms),
        ms(r.chains.upscale_presented_ms),
    )
}

/// The `pass_ms` value: `-` with no pass timed, else `name:ms` pairs joined by commas, the
/// name lowercased with `_` for a space so the field has no space to split on.
fn pass_field(passes: &[(&'static str, f32)]) -> String {
    if passes.is_empty() {
        return "-".to_string();
    }
    let rows: Vec<String> = passes
        .iter()
        .map(|(name, ms)| format!("{}:{ms:.2}", name.to_lowercase().replace(' ', "_")))
        .collect();
    rows.join(",")
}

/// The three switches a run carries.
#[derive(Debug, Clone, Default)]
pub struct Dev {
    /// `--preseat`: this many people seated and the WINDOW LAYOUT screen opened, once the
    /// menus are up. Taken when it fires.
    pub preseat: Option<usize>,
    /// `--script`.
    pub script: Script,
    /// `--frame-log` or `OAG_FRAME_LOG`.
    pub frame_log: bool,
    /// `--drive`: every frame steps the simulation exactly one tick, whatever the wall clock
    /// says, so a script counts ticks rather than milliseconds and a slow machine cannot change
    /// what it does. A window never sets it.
    pub lockstep: bool,
    /// `--drive-frame`: each lockstep frame is this fraction of a tick instead of one, so a
    /// frame lands between two steps and a drive can read what a faster display draws there.
    pub lockstep_fraction: Option<f64>,
    /// Set by `--drive` for a frame it spends waiting on something (`until`, a page
    /// transition): the menus' backdrop does not advance on it, so its picture at a script's
    /// shot depends on the ticks the script counted and not on how many a slow machine spent
    /// waiting.
    pub waiting: bool,
    /// `--hash-at-tick`, `None` without it.
    pub hash_stop: Option<hash_stop::HashStop>,
}

impl Dev {
    /// The input a session steps its race with: the devices', unless `--hash-at-tick`
    /// drives it off the command line.
    pub(crate) fn race_inputs(&mut self, race: &Race, devices: &PlayerInputs) -> PlayerInputs {
        self.hash_stop
            .as_mut()
            .map_or(*devices, |stop| stop.inputs(race))
    }

    /// Whether `--hash-at-tick` has ended the run on this race.
    pub(crate) fn hash_stop_done(&self, race: &Race) -> bool {
        self.hash_stop.as_ref().is_some_and(|stop| stop.done(race))
    }
}

pub mod hash_stop;

#[cfg(test)]
mod tests;
