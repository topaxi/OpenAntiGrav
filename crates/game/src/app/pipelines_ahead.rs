//! When the menus compile a race's recorded pipelines
//! (`oag_mesh_render::mesh_render::ahead`), and for which race
//! (`docs/architecture/load-time.md`, "A race's shaders compile while the player is in the menus").
//!
//! [`Session::tend_pipelines_ahead`] runs once a frame and compares what the player's next race
//! would ask for with what the pass under way compiles: the title's common set once its menus are
//! up with the circuit the RACE page stands on ([`Standing`]), and a confirmed circuit's own first
//! once there is one. Anything else (a race loading or on screen,
//! the launcher, another title, another device) stops the pass.

use std::sync::Arc;
use std::time::{Duration, Instant};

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
    /// The circuit the RACE page stands on, while none is confirmed.
    guess: Option<String>,
    settings: recorded::Settings,
}

/// `race.track` as the RACE page of a title stands on it in one mode.
#[derive(Clone, PartialEq)]
struct Row {
    title: &'static str,
    mode: oag_race::Mode,
    track: String,
}

/// The circuit the RACE page stands on, followed once the page has stood on it for [`SETTLED`]: a
/// title that starts a race from that page confirms no circuit anywhere, and a player running
/// through the circuits must start nothing.
#[derive(Default)]
struct Standing {
    followed: Option<Row>,
    /// What the page moved on to since, and when.
    moved: Option<(Row, Instant)>,
}

const SETTLED: Duration = Duration::from_secs(1);

impl Standing {
    /// Whether to follow the page to `row` now. The first look settles at once.
    fn follow(&mut self, row: Row, now: Instant) -> bool {
        if self.followed.as_ref() == Some(&row) {
            self.moved = None;
            return false;
        }
        let settled = match &self.moved {
            _ if self.followed.is_none() => true,
            Some((moved, since)) if *moved == row => now.duration_since(*since) >= SETTLED,
            _ => {
                self.moved = Some((row, now));
                return false;
            }
        };
        if settled {
            self.moved = None;
            self.followed = Some(row);
        }
        settled
    }
}

/// The session's pass.
pub(crate) struct PipelinesAhead {
    /// Never compile ahead ([`wanted`]).
    off: bool,
    /// The pass, what it is for, and the store of the device it compiles on.
    running: Option<(Pass, Asked, RacePipelines)>,
    /// The confirmed circuit.
    circuit: Option<String>,
    standing: Standing,
    /// The circuit [`Self::standing`] follows.
    guess: Option<String>,
}

impl PipelinesAhead {
    pub(crate) fn new(windowed: bool) -> Self {
        let setting = std::env::var("OAG_PIPELINES_AHEAD").ok();
        Self {
            off: !wanted(setting.as_deref(), windowed),
            running: None,
            circuit: None,
            standing: Standing::default(),
            guess: None,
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

    /// Whether a pass is still compiling, or about to follow the RACE page, for a `--drive`
    /// script to wait on.
    pub(crate) fn is_compiling(&self) -> bool {
        self.standing.moved.is_some()
            || self
                .running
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
        if in_menus {
            self.follow_race_page();
        }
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
                recording.for_race(
                    asked.kind,
                    asked.circuit.as_deref(),
                    asked.guess.as_deref(),
                    asked.settings.variant,
                )
            }
        };
        // On the pass's thread, once all are made. Saved here too, so a player who quits before
        // racing keeps what was compiled; and what the driver's compiler freed goes back, since
        // the menus would sit on it (`docs/architecture/memory.md`, "Shaders compiled in the
        // menus").
        let finished = {
            let device = device.clone();
            move || {
                oag_gpu::driver_cache::save(&device);
                crate::heap::release_freed();
            }
        };
        let pass = Pass::start(
            &device,
            Arc::clone(kept),
            list,
            asked.settings,
            Pass::default_threads(),
            finished,
        );
        self.pipelines_ahead.running = Some((pass, asked, Arc::clone(kept)));
    }

    /// Takes the RACE page's circuit as the guess once the page has settled on it; the first the
    /// title offers where it stands on none, as a launch does.
    fn follow_race_page(&mut self) {
        let mode = self.race_mode();
        let Some(shell) = &self.shell else { return };
        let Some((first, _)) = shell.tracks_for(mode).first() else {
            return;
        };
        let stored = &self.settings.race.track;
        let row = Row {
            title: shell.title.name,
            mode,
            track: stored.clone(),
        };
        if !self.pipelines_ahead.standing.follow(row, Instant::now()) {
            return;
        }
        let entry = shell.track(mode, stored).unwrap_or(first).entry_name();
        let guess = Some(recorded::circuit_name(&entry, self.recorded_kind(mode)));
        let ahead = &mut self.pipelines_ahead;
        if ahead.circuit != guess {
            // Confirmed for a race before this one.
            ahead.circuit = None;
        }
        ahead.guess = guess;
    }

    /// Which of the recorded pipelines the next race's settings ask for.
    fn pipeline_variant(&self, profile: &crate::settings::RenderProfile) -> recorded::Variant {
        recorded::Variant {
            water: profile.water,
            foliage_depth: self
                .sort_for_stereo(profile.clone())
                .scenery_sort
                .writes_foliage_depth(),
            own_shield: self.settings.graphics.own_shield,
        }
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
            guess: match self.pipelines_ahead.circuit {
                Some(_) => None,
                None => self.pipelines_ahead.guess.clone(),
            },
            settings: recorded::Settings {
                variant: self.pipeline_variant(&profile),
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

    #[test]
    fn the_race_page_is_followed_once_it_stands_still() {
        let row = |track: &str| Row {
            title: "a",
            mode: oag_race::Mode::SingleRace,
            track: track.into(),
        };
        let begun = Instant::now();
        let at = |ms| begun + Duration::from_millis(ms);
        let mut page = Standing::default();
        assert!(page.follow(row("one"), at(0)), "the first look");
        assert!(!page.follow(row("one"), at(16)));
        assert!(!page.follow(row("two"), at(32)));
        assert!(!page.follow(row("three"), at(900)));
        assert!(!page.follow(row("three"), at(1800)), "0.9 s on it");
        assert!(page.follow(row("three"), at(1900)));
        assert!(!page.follow(row("two"), at(2000)));
        assert!(!page.follow(row("three"), at(2100)), "back where it was");
        assert!(page.moved.is_none());
    }

    /// Every title names a recording, and each holds what this build's shader can be asked for.
    #[test]
    fn every_recording_is_of_this_builds_shader() {
        for title in oag_source::title::ALL {
            let text = title.race_pipelines.expect(title.name);
            let recording = recorded::Recording::parse(text);
            assert_eq!(recording.stale, 0, "{}: record it again", title.name);
            let base = recorded::Variant::default();
            assert!(!recording.common("", base).is_empty(), "{}", title.name);
            for circuit in recording.circuits() {
                assert!(!recording.of_circuit(circuit, base).is_empty(), "{circuit}");
            }
        }
    }
}
