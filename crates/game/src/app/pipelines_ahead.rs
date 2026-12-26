//! When the menus compile a race's recorded pipelines
//! (`oag_mesh_render::mesh_render::ahead`), and for which race
//! (`docs/architecture/load-time.md`, "A race's shaders compile while the player is in the menus").
//!
//! [`Session::tend_pipelines_ahead`] runs once a frame and compares what the player's next race
//! would ask for with what the pass under way compiles: the title's common set once its menus are
//! up, then what else the circuit the RACE page stands on asks for, and a confirmed circuit's own
//! once there is one. Anything else (a race loading or on screen,
//! the launcher, another title, another device) stops the pass.

use std::sync::Arc;

use oag_mesh_render::mesh_render::{ahead::Pass, recorded};

use super::race_cache::RacePipelines;
use super::session::Session;
use super::stage::Stage;

/// What a pass compiles for.
#[derive(Clone, PartialEq)]
struct Asked {
    title: &'static str,
    recording: &'static str,
    kind: &'static str,
    /// The confirmed circuit ([`recorded::circuit_name`]).
    circuit: Option<String>,
    settings: recorded::Settings,
}

/// The session's pass.
pub(crate) struct PipelinesAhead {
    /// Never compile ahead ([`wanted`]).
    off: bool,
    /// The pass, what it is for, and the store of the device it compiles on.
    running: Option<(Pass, Asked, RacePipelines)>,
    circuit: Option<String>,
}

impl PipelinesAhead {
    pub(crate) fn new(windowed: bool) -> Self {
        let setting = std::env::var("OAG_PIPELINES_AHEAD").ok();
        Self {
            off: !wanted(setting.as_deref(), windowed),
            running: None,
            circuit: None,
        }
    }

    /// The circuit file the next race is on, once the player has confirmed it.
    pub(crate) fn choose(&mut self, entry: Option<&str>, kind: &'static str) {
        self.circuit = entry.map(|entry| recorded::circuit_name(entry, kind));
    }

    /// Begins no further pipeline; what is done stays in the store, and a race takes on what is
    /// not begun.
    pub(crate) fn stop(&mut self) {
        self.running = None;
    }

    /// Whether a pass is still compiling, for a `--drive` script to wait on.
    pub(crate) fn is_compiling(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|(pass, ..)| !pass.is_done())
    }
}

/// The mark `scripts/record-race-pipelines.py` files a race under behind its circuit's name. The
/// modes without one ask for the same pipelines as a Single Race.
fn kind(ps2: bool, mode: oag_race::Mode) -> &'static str {
    use oag_race::Mode;
    match (ps2, mode) {
        (false, Mode::Zone) => "#zone",
        (true, Mode::Zone) => "#ps2#zone",
        (false, Mode::ZoneBattle) => "#zone_battle",
        (true, Mode::ZoneBattle) => "#ps2#zone_battle",
        (false, Mode::Detonator) => "#detonator",
        (true, Mode::Detonator) => "#ps2#detonator",
        (false, _) => "",
        (true, _) => "#ps2",
    }
}

/// Whether the menus compile ahead: a windowed session does, a window-less `--drive` run only when
/// `OAG_PIPELINES_AHEAD=1` asks, and `OAG_PIPELINES_AHEAD=0` leaves every pipeline to the race's
/// own load.
fn wanted(setting: Option<&str>, windowed: bool) -> bool {
    match setting {
        Some("0") => false,
        Some("1") => true,
        _ => windowed,
    }
}

impl Session {
    /// How a recording files the menus' next race.
    pub(crate) fn recorded_kind(&self, mode: oag_race::Mode) -> &'static str {
        let ps2 = self
            .shell
            .as_ref()
            .is_some_and(|shell| shell.platform == oag_disc::Platform::Ps2);
        kind(ps2, mode)
    }

    /// Starts, keeps or stops the pass for what is on screen.
    pub(crate) fn tend_pipelines_ahead(&mut self) {
        if self.pipelines_ahead.off {
            return;
        }
        let in_menus = matches!(
            self.stack.top(),
            Stage::Frontend(_) | Stage::Menu(_) | Stage::Screen(_)
        ) && self.stack.paused_race().is_none();
        let asked = in_menus.then(|| self.pipelines_wanted()).flatten();
        let Some(asked) = asked else {
            self.pipelines_ahead.stop();
            return;
        };
        let kept = &self.gpu.race_pipelines;
        if self
            .pipelines_ahead
            .running
            .as_ref()
            .is_some_and(|(_, running, store)| *running == asked && Arc::ptr_eq(store, kept))
        {
            return;
        }
        let device = self.gpu.device.clone();
        // Where the player last raced, a guess until a circuit is confirmed. Not compared above:
        // looking through the circuits starts nothing.
        let guess = self.shell.as_ref().and_then(|shell| {
            let track = shell.track(self.race_mode(), &self.settings.race.track)?;
            Some(recorded::circuit_name(&track.entry_name(), asked.kind))
        });
        let list = {
            let asked = asked.clone();
            move || {
                let recording = recorded::Recording::parse(asked.recording);
                if recording.stale > 0 {
                    log::debug!(
                        "pipelines ahead: {} recorded pipelines of {} are of another build",
                        recording.stale,
                        asked.title
                    );
                }
                recording.for_race(asked.kind, asked.circuit.as_deref(), guess.as_deref())
            }
        };
        // Saved here too: a player who quits before racing keeps what was compiled.
        let save = {
            let device = device.clone();
            move || oag_gpu::driver_cache::save(&device)
        };
        let pass = Pass::start(
            &device,
            Arc::clone(kept),
            list,
            asked.settings,
            Pass::default_threads(),
            save,
        );
        self.pipelines_ahead.running = Some((pass, asked, Arc::clone(kept)));
    }

    /// What the menus' next race would ask for, `None` before a title is known.
    fn pipelines_wanted(&self) -> Option<Asked> {
        let title = self.shell.as_ref()?.title;
        let recording = title.race_pipelines?;
        let profile = self.render_profile();
        Some(Asked {
            title: title.name,
            recording,
            kind: self.recorded_kind(self.race_mode()),
            circuit: self.pipelines_ahead.circuit.clone(),
            settings: recorded::Settings {
                format: self.gpu.output.config.format,
                samples: profile
                    .msaa
                    .within(&oag_mesh_render::mesh_render::msaa_sample_counts())
                    .samples(),
                anisotropy: self.anisotropy,
                eight_bit_scene: profile.scene_precision.is_eight_bit(),
                simplified_lighting: profile.circuit_lighting.is_simplified(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_compiles_ahead_and_a_window_less_run_only_on_request() {
        assert!(wanted(None, true));
        assert!(!wanted(None, false));
        assert!(wanted(Some("1"), false));
        assert!(!wanted(Some("0"), true));
    }

    /// Every title names a recording, and each holds what this build's shader can be asked for.
    #[test]
    fn every_recording_is_of_this_builds_shader() {
        for title in oag_source::title::ALL {
            let text = title.race_pipelines.expect(title.name);
            let recording = recorded::Recording::parse(text);
            assert_eq!(recording.stale, 0, "{}: record it again", title.name);
            assert!(!recording.common("").is_empty(), "{}", title.name);
            for circuit in recording.circuits() {
                assert!(!recording.of_circuit(circuit).is_empty(), "{circuit}");
            }
        }
    }
}
