//! `--drive`: the real session, with no window, told what to do by a script and reporting what it
//! is doing as JSON lines.
//!
//! **The same code path as the window.** [`App::open_with`] builds the same `Session` the event
//! loop would, on a device with no surface (`Gpu::headless`); this module then calls
//! `Session::frame` in a loop, one tick a frame (`Dev::lockstep`), tapping buttons through the
//! same `Controls` the keyboard reaches. A menu launch therefore goes through `launch_race`,
//! the loading stage and the race build exactly as a pad's does. Nothing here reads a picture:
//! it builds an `crate::drive::State` from the stage on screen after every frame, and the
//! script's conditions and `select` rule (`crate::drive`) decide from that.
//!
//! No list of pages is kept here. A screen is drivable by reporting its rows in [`screen`]; one
//! that reports none (a prompt, the campaign grid) shows up in the state with its `screen` kind
//! and an empty row list, and a script can wait for it and `press` through it.

use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::drive::{
    Cond, Focus, Next, Opt, Resolved, Row, Screen, Script, Select, SetChoice, State, Step,
};
use anyhow::{Context, Result, anyhow, bail};
use oag_gameplay::input::Button;
use oag_ui::menu::{Entry, Value};

/// How many moves a `drag` step makes of its distance.
const DRAG_STEPS: u32 = 8;

/// A drive script's mouse button as winit's.
fn mouse_button(button: crate::drive::script::MouseBtn) -> winit::event::MouseButton {
    match button {
        crate::drive::script::MouseBtn::Left => winit::event::MouseButton::Left,
        crate::drive::script::MouseBtn::Right => winit::event::MouseButton::Right,
        crate::drive::script::MouseBtn::Middle => winit::event::MouseButton::Middle,
    }
}

use crate::app::gpu::Gpu;
use crate::app::handler::App;
use crate::app::launcher_stage::LauncherStage;
use crate::app::menu_stage::MenuStage;
use crate::app::picker_stage::PickerStage;
use crate::app::session::Session;
use crate::app::stage::Stage;

/// The most wall-clock time one step may spend, loading screens included. **Chosen.** A Pulse PSP
/// race measured 8 s to build in a release build; ticks on a loading screen are not counted
/// against `within`, so this is what bounds a load that never ends.
const WALL: Duration = Duration::from_secs(300);

/// Nap taken on a loading screen, so it is not spun through at thousands of frames a second.
/// Its ticks are not counted against a step's `within`.
const LOADING_NAP: Duration = Duration::from_millis(2);

/// How long a frame spent *waiting* takes: one tick of real time, as in a window. Threads the
/// menus start (the custom-track check, a picker's distance worker) run on the wall clock, so a
/// wait that spun through its ticks in a millisecond would time out before they could answer.
const WAIT_FRAME: Duration = Duration::from_micros(16_667);

/// Runs `script` against a headless session.
///
/// `scripted_launcher` is `--launcher`: without it a chooser is an error, since
/// a script that expects a title's own screens would walk the chooser instead.
///
/// # Errors
///
/// The device or session will not open, a step times out, or a row a step names is not there.
/// The message carries the step, its line and the last state reported.
#[inline(never)]
pub(crate) fn run(
    app: &mut App,
    script: Script,
    scripted_launcher: bool,
    state_log: Option<&Path>,
) -> Result<()> {
    if app.launcher.is_some() && !scripted_launcher {
        bail!(
            "--drive: no disc image was chosen and the search path holds several; pass --source <image>, \
             or --launcher to script the chooser"
        );
    }
    let size = app.settings.display.window_size;
    let gpu = Gpu::headless(
        winit::dpi::PhysicalSize::new(size.width, size.height),
        &app.settings.graphics.renderer,
    )?;
    let session = app
        .open_with(gpu)?
        .context("nothing to drive: the run has no source and no race")?;
    let out: Box<dyn Write> = match state_log {
        Some(path) => Box::new(std::io::BufWriter::new(
            std::fs::File::create(path)
                .with_context(|| format!("--state-log {}", path.display()))?,
        )),
        None => Box::new(std::io::stderr()),
    };
    let mut driver = Driver {
        session: *session,
        out,
        last: State::default(),
        down: None,
        spent: 0,
        started: Instant::now(),
    };
    driver.observe()?;
    for (number, (line, step)) in script.steps.iter().enumerate() {
        driver.reset_budget();
        if let Err(why) = driver.exec(step) {
            crate::records::finish_background_saves();
            oag_thread::frame::flush();
            driver.out.flush().ok();
            bail!(
                "drive: step {} (line {line}): {step}: {why}\n  last state: {}",
                number + 1,
                driver.last.to_line()
            );
        }
        if matches!(step, Step::Quit) {
            break;
        }
    }
    driver.session.keep_campaign_position();
    // A race still on screen writes its recording when its stage is dropped, which is after the
    // wait below; the window's wind-down writes it first, and so does a drive.
    driver.session.keep_replays();
    crate::records::finish_background_saves();
    oag_thread::frame::flush();
    driver.out.flush()?;
    // `--dump-audio` writes its WAV when the run ends, as a window closing does.
    driver.session.audio.finish()?;
    // Before the session and its links are dropped: a dropped link closes as one that was lost.
    super::close_network();
    Ok(())
}

struct Driver {
    session: Session,
    out: Box<dyn Write>,
    last: State,
    /// The button held down since the previous frame, released at the start of the next.
    down: Option<Button>,
    /// Ticks spent outside a loading screen on the step running.
    spent: u32,
    started: Instant,
}

impl Driver {
    fn reset_budget(&mut self) {
        self.spent = 0;
        self.started = Instant::now();
    }

    /// One frame, with `press` held through its tick. Reports the state if it changed.
    fn frame(&mut self, press: Option<Button>) -> Result<()> {
        if let Some(button) = self.down.take() {
            self.session.controls.press_button(button, false);
        }
        if let Some(button) = press {
            self.session.controls.press_button(button, true);
            self.down = Some(button);
        }
        // A window draws every frame; a drive draws the ones it is asked for, and a photo mode
        // shot of several frames is one frame drawn at a time, and one more with its HUD.
        if self.session.photo_wants_frames() {
            self.session.gpu.output.draw_next = true;
        }
        self.session.frame()?;
        if let Some(lost) = &self.session.lost {
            bail!(
                "the graphics device was lost ({:?}): {}; saved what there was to save",
                lost.reason,
                lost.message
            );
        }
        if self.session.quit {
            bail!("the game quit (the last state is below)");
        }
        self.observe()?;
        if self.last.stage == "loading" {
            std::thread::sleep(LOADING_NAP);
        }
        Ok(())
    }

    /// A frame spent waiting for something to happen: [`Self::frame`], held to real time.
    fn wait_frame(&mut self) -> Result<()> {
        self.wait_frame_for(&[])
    }

    /// [`Self::wait_frame`] for a wait on `conds`: a race whose simulation stepped in this frame
    /// answers a wait on its own state ([`waits_on_the_race_alone`](crate::drive::waits_on_the_race_alone)) with no nap, so it is not held to the
    /// wall clock tick by tick.
    fn wait_frame_for(&mut self, conds: &[Cond]) -> Result<()> {
        let began = Instant::now();
        let ticked = self.last.sim_tick;
        self.session.dev.waiting = true;
        let framed = self.frame(None);
        self.session.dev.waiting = false;
        framed?;
        let own = !conds.is_empty()
            && self.last.sim_tick.is_some_and(|now| ticked != Some(now))
            && self.last.endrace.is_none()
            && crate::drive::waits_on_the_race_alone(conds);
        if self.last.stage != "loading" && !own {
            std::thread::sleep(WAIT_FRAME.saturating_sub(began.elapsed()));
        }
        Ok(())
    }

    /// Spends a tick of the running step's budget, failing when it is gone. Time on a loading
    /// screen is bounded by the wall clock alone.
    fn spend(&mut self, within: u32) -> Result<()> {
        if self.started.elapsed() > WALL {
            bail!("timed out after {} s of wall clock", WALL.as_secs());
        }
        if self.last.stage != "loading" {
            self.spent += 1;
            if self.spent > within {
                bail!("timed out after {within} ticks");
            }
        }
        Ok(())
    }

    fn observe(&mut self) -> Result<()> {
        let state = state_of(&mut self.session);
        if !state.same_as(&self.last) || self.last.stage.is_empty() {
            writeln!(self.out, "{}", state.to_line())?;
            self.out.flush()?;
        }
        self.last = state;
        Ok(())
    }

    /// The screen that takes input, or why there is none.
    fn screen(&self) -> Result<&Screen> {
        self.last
            .screen
            .as_ref()
            .ok_or_else(|| anyhow!("no screen takes input on stage {:?}", self.last.stage))
    }

    /// The `wreck` step.
    fn wreck(&mut self, slot: usize) -> Result<()> {
        let Stage::Race(stage) = self.session.stack.top_mut() else {
            return Err(anyhow!("wreck needs a race on screen"));
        };
        if slot >= stage.race.core.sim.world.ships.len() {
            return Err(anyhow!("wreck {slot}: no such grid slot"));
        }
        stage.race.core.sim.force_destroy(slot);
        Ok(())
    }

    /// Waits out a transition, then taps `button`: held through one frame, let go on the next.
    fn tap(&mut self, button: Button, within: u32) -> Result<()> {
        self.wait_out_transition(within)?;
        self.frame(Some(button))?;
        self.frame(None)
    }

    /// Waits while the screen says it is busy with a page transition.
    fn wait_out_transition(&mut self, within: u32) -> Result<()> {
        while self.last.screen.as_ref().is_some_and(|s| s.busy) {
            self.spend(within)?;
            self.wait_frame()?;
        }
        Ok(())
    }

    fn exec(&mut self, step: &Step) -> Result<()> {
        // A screen read on a worker lands after the press that asked for it: the next step is
        // for the screen, as after a page transition.
        while self.session.screen_pending() {
            self.spend(crate::drive::script::DEFAULT_WITHIN)?;
            self.wait_frame()?;
        }
        match step {
            Step::Boot { within } => {
                // Start skips the logo and the intro; the language list confirms on Cross. A
                // title whose front end has no menus of ours (2048) goes on from there into
                // its first race, which ends the boot too.
                let mut taps = [Button::Start, Button::Cross].into_iter().cycle();
                while !matches!(self.last.stage.as_str(), "menu" | "race") {
                    self.spend(*within)?;
                    if self.last.stage == "frontend" {
                        let button = taps.next().unwrap_or(Button::Start);
                        self.tap(button, *within)?;
                    } else {
                        self.wait_frame()?;
                    }
                }
            }
            Step::Until { conds, within } => {
                while !self.last.satisfies(conds) {
                    self.spend(*within)?;
                    self.wait_frame_for(conds)?;
                }
            }
            Step::Expect { conds } => {
                if !self.last.satisfies(conds) {
                    bail!("does not hold");
                }
            }
            Step::Select { target, within } => self.select(target, *within)?,
            Step::Set {
                setting,
                value,
                within,
            } => {
                self.select(setting, *within)?;
                let mut set = SetChoice::new(setting.clone(), value.clone());
                loop {
                    match set.next(self.screen()?).map_err(|why| anyhow!(why))? {
                        Next::Done => break,
                        Next::Press(button) => {
                            self.spend(*within)?;
                            self.tap(button, *within)?;
                        }
                        Next::Wait(reason) => {
                            self.spend(*within).map_err(|e| anyhow!("{e}; {reason}"))?;
                            self.wait_frame()?;
                        }
                    }
                }
            }
            Step::Config { setting, value } => {
                let value = Value::Text(value.clone());
                self.session.apply_setting(setting, &value);
                // A page that is open shows the row's old value until it is told.
                if let Some(stage) = self.session.stack.menus_mut() {
                    stage.menu.seed(setting, &value);
                }
                self.frame(None)?;
            }
            Step::Press(buttons) => {
                for button in buttons {
                    self.tap(*button, crate::drive::script::DEFAULT_WITHIN)?;
                }
            }
            Step::SeatPress(taps) => {
                for (seat, button) in taps {
                    self.wait_out_transition(crate::drive::script::DEFAULT_WITHIN)?;
                    let keyboard =
                        oag_input::pad::KeyboardId(crate::devrun::PLACEHOLDER_BASE + seat);
                    self.session
                        .controls
                        .press_keyboard_device(keyboard, *button);
                    self.frame(None)?;
                    self.frame(None)?;
                }
            }
            Step::Hold { buttons, ticks } => {
                for button in buttons {
                    self.session.controls.press_button(*button, true);
                }
                for _ in 0..*ticks {
                    self.frame(None)?;
                }
                for button in buttons {
                    self.session.controls.press_button(*button, false);
                }
                self.frame(None)?;
            }
            Step::Pad { pad, ticks } => {
                self.session.controls.inject_pad(*pad);
                for _ in 0..*ticks {
                    self.frame(None)?;
                }
                self.session
                    .controls
                    .inject_pad(oag_input::view::ViewRaw::default());
                self.frame(None)?;
            }
            Step::Escape => {
                self.session.escape();
                self.frame(None)?;
            }
            Step::Back => {
                self.session.back();
                self.frame(None)?;
            }
            Step::Away => {
                self.session
                    .window_away(crate::app::session::lifecycle::Away::FocusLost);
                self.frame(None)?;
            }
            Step::Type(text) => {
                for c in text.chars() {
                    let key = winit::keyboard::Key::Character(c.to_string().into());
                    let typed = crate::app::typing::decide_with(&key, true, false, |c| {
                        self.session.typing_accepts(c)
                    });
                    anyhow::ensure!(
                        self.session.typed(typed),
                        "no open prompt takes the key {c:?}"
                    );
                    self.frame(None)?;
                }
            }
            Step::Key => {
                self.session.demo.key = true;
                self.frame(None)?;
            }
            Step::ShortcutPad { control, down } => {
                self.session.controls.shortcut_mut().pad(
                    oag_input::shortcut::Device::Pad(0),
                    *control,
                    *down,
                );
                self.frame(None)?;
            }
            Step::Wreck(slot) => {
                self.wreck(*slot)?;
                self.frame(None)?;
            }
            Step::Mouse { x, y } => {
                // A script's point is a window point, as a real pointer's is.
                let (x, y) = self.session.to_canvas(f64::from(*x), f64::from(*y));
                self.session.pointer.cursor_moved(x, y);
                self.frame(None)?;
            }
            Step::MouseRel { dx, dy } => {
                self.session
                    .pointer
                    .cursor_moved_by(f64::from(*dx), f64::from(*dy));
                self.frame(None)?;
            }
            Step::Click { button } => {
                let button = mouse_button(*button);
                self.session
                    .pointer
                    .button(button, winit::event::ElementState::Pressed);
                self.frame(None)?;
                self.session
                    .pointer
                    .button(button, winit::event::ElementState::Released);
                self.frame(None)?;
            }
            Step::MButton { button, down } => {
                self.session.pointer.button(
                    mouse_button(*button),
                    if *down {
                        winit::event::ElementState::Pressed
                    } else {
                        winit::event::ElementState::Released
                    },
                );
                self.frame(None)?;
            }
            Step::Wheel { m, detents } => {
                let state = match m {
                    crate::drive::script::WheelMod::Plain => {
                        winit::keyboard::ModifiersState::empty()
                    }
                    crate::drive::script::WheelMod::Ctrl => {
                        winit::keyboard::ModifiersState::CONTROL
                    }
                    crate::drive::script::WheelMod::Shift => winit::keyboard::ModifiersState::SHIFT,
                };
                self.session.pointer.modifiers(state);
                self.session
                    .pointer
                    .wheel(winit::event::MouseScrollDelta::LineDelta(
                        0.0,
                        -(*detents as f32),
                    ));
                self.frame(None)?;
                self.session
                    .pointer
                    .modifiers(winit::keyboard::ModifiersState::empty());
            }
            Step::Drag { button, dx, dy } => {
                let button = mouse_button(*button);
                let (x, y) = self.session.pointer.cursor_at().unwrap_or((0.0, 0.0));
                self.session
                    .pointer
                    .button(button, winit::event::ElementState::Pressed);
                self.frame(None)?;
                // In steps, as a hand moves, so every tick of the drag has some travel.
                // `raw_motion` beside it: a locked cursor reports no position,
                // and only the raw deltas reach the drag then.
                let mut from = (x, y);
                for step in 1..=DRAG_STEPS {
                    let along = step as f32 / DRAG_STEPS as f32;
                    let to = (x + dx * along, y + dy * along);
                    self.session
                        .pointer
                        .cursor_moved(f64::from(to.0), f64::from(to.1));
                    self.session
                        .pointer
                        .raw_motion(f64::from(to.0 - from.0), f64::from(to.1 - from.1));
                    from = to;
                    self.frame(None)?;
                }
                self.session
                    .pointer
                    .button(button, winit::event::ElementState::Released);
                self.frame(None)?;
            }
            Step::FxRow(name) => {
                let (x, y) = self
                    .session
                    .photo_fx_row_point(name)
                    .ok_or_else(|| anyhow!("no effects row named {name:?} on screen"))?;
                self.session
                    .pointer
                    .cursor_moved(f64::from(x), f64::from(y));
                self.frame(None)?;
            }
            Step::Touch(gesture) => self.touch_gesture(*gesture)?,
            Step::Draw => {
                self.session.gpu.output.draw_next = true;
                self.frame(None)?;
            }
            Step::ClickHint(press) => {
                // A drive draws only the frames it is asked for, and the hints are read off a
                // drawn frame, as a player's click lands on what they saw.
                self.exec(&Step::Draw)?;
                let (x, y) = self.session.hint_pixel(*press).ok_or_else(|| {
                    anyhow!(
                        "no hint on screen presses {press:?} (hints: {})",
                        self.last.hints.as_deref().unwrap_or("none")
                    )
                })?;
                // Read off the canvas, so not mapped as a window point.
                self.session
                    .pointer
                    .cursor_moved(f64::from(x), f64::from(y));
                self.frame(None)?;
                self.exec(&Step::Click {
                    button: crate::drive::script::MouseBtn::Left,
                })?;
            }
            Step::Ticks(n) => {
                for _ in 0..*n {
                    self.frame(None)?;
                }
            }
            Step::Wait(ms) => {
                let until = Instant::now() + std::time::Duration::from_millis(u64::from(*ms));
                while Instant::now() < until {
                    self.wait_frame()?;
                }
            }
            Step::Frames(fraction) => {
                self.session.dev.lockstep_fraction = (*fraction < 1.0).then_some(*fraction);
            }
            Step::Screenshot(path) => self.screenshot(path)?,
            Step::Drop(path) => {
                self.session.file_dropped(path);
                self.frame(None)?;
            }
            Step::LoseDevice => {
                self.session.gpu.lose_device();
                self.frame(None)?;
            }
            Step::Medal { event, medal } => {
                let Some(shell) = self.session.shell.as_ref() else {
                    bail!("no disc is open to record a medal against");
                };
                let title = oag_records::campaign_title(shell.title, shell.platform);
                self.session
                    .records
                    .record_campaign(&title, event, Some(*medal), None);
                self.frame(None)?;
            }
            Step::Quit => {}
        }
        Ok(())
    }

    fn select(&mut self, target: &str, within: u32) -> Result<()> {
        let mut select = Select::new(target);
        loop {
            while self.last.screen.as_ref().is_some_and(|s| s.busy) {
                self.spend(within)?;
                self.wait_frame()?;
            }
            // A page that has not opened yet is waited for, not failed: `select` straight after a
            // `press cross` that opens it.
            if self.screen().is_err() {
                self.spend(within)?;
                self.wait_frame()?;
                continue;
            }
            match select.next(self.screen()?).map_err(|why| anyhow!(why))? {
                Next::Done => return Ok(()),
                Next::Press(button) => {
                    self.spend(within)?;
                    self.tap(button, within)?;
                }
                Next::Wait(reason) => {
                    self.spend(within).map_err(|e| anyhow!("{e}; {reason}"))?;
                    self.wait_frame()?;
                }
            }
        }
    }

    /// Draws the next frame into the offscreen target and writes it as a PNG.
    /// One finger event, then a frame.
    fn finger(&mut self, id: u64, phase: winit::event::TouchPhase, at: (f32, f32)) -> Result<()> {
        #[allow(deprecated)]
        let device_id = winit::event::DeviceId::dummy();
        self.session.touch(winit::event::Touch {
            device_id,
            phase,
            location: winit::dpi::PhysicalPosition::new(f64::from(at.0), f64::from(at.1)),
            force: None,
            id,
        });
        self.frame(None)
    }

    /// Plays a gesture through the touch path, a frame a step, as a hand would.
    fn touch_gesture(&mut self, gesture: crate::drive::script::Touch) -> Result<()> {
        use crate::drive::script::Touch;
        use winit::event::TouchPhase::{Ended, Moved, Started};
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        match gesture {
            Touch::Tap { x, y } => {
                self.finger(1, Started, (x, y))?;
                self.finger(1, Ended, (x, y))?;
            }
            Touch::Drag { from, to, ticks } => {
                self.finger(1, Started, from)?;
                let mut at = from;
                for step in 1..=ticks.max(1) {
                    let t = step as f32 / ticks.max(1) as f32;
                    at = (lerp(from.0, to.0, t), lerp(from.1, to.1, t));
                    self.finger(1, Moved, at)?;
                }
                self.finger(1, Ended, at)?;
            }
            Touch::Pinch { at, r0, r1, ticks } => {
                let pair = |r: f32| ((at.0 - r, at.1), (at.0 + r, at.1));
                self.two_fingers(|t| pair(lerp(r0, r1, t)), ticks)?;
            }
            Touch::Twist {
                at,
                r,
                a0,
                a1,
                ticks,
            } => {
                let pair = |a: f32| {
                    let (s, c) = a.to_radians().sin_cos();
                    ((at.0 - r * c, at.1 - r * s), (at.0 + r * c, at.1 + r * s))
                };
                self.two_fingers(|t| pair(lerp(a0, a1, t)), ticks)?;
            }
        }
        Ok(())
    }

    /// Two fingers down at `pose(0)`, moved through `pose(t)` for `t` up to 1, and lifted.
    fn two_fingers(
        &mut self,
        pose: impl Fn(f32) -> ((f32, f32), (f32, f32)),
        ticks: u32,
    ) -> Result<()> {
        use winit::event::TouchPhase::{Ended, Moved, Started};
        let (a, b) = pose(0.0);
        self.finger(1, Started, a)?;
        self.finger(2, Started, b)?;
        let mut last = (a, b);
        for step in 1..=ticks.max(1) {
            last = pose(step as f32 / ticks.max(1) as f32);
            self.finger(1, Moved, last.0)?;
            self.finger(2, Moved, last.1)?;
        }
        self.finger(1, Ended, last.0)?;
        self.finger(2, Ended, last.1)
    }

    fn screenshot(&mut self, path: &Path) -> Result<()> {
        self.session.gpu.output.draw_next = true;
        self.frame(None)?;
        let output = &self.session.gpu.output;
        let texture = output
            .offscreen()
            .context("this session has no offscreen target")?;
        let (width, height) = output.size();
        let device = &self.session.gpu.device;
        let encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("drive screenshot"),
        });
        let mut pixels = crate::capture::read_back(
            device,
            &self.session.gpu.queue,
            encoder,
            texture,
            width,
            height,
        )?;
        if matches!(
            texture.format(),
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        ) {
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let level = oag_texture::png::Level::Fast;
        match self.session.shot_pending("drive script") {
            Some(pending) => pending.write(path, width, height, &pixels, level),
            None => crate::capture::write_png(path, width, height, &pixels, level),
        }
    }
}

fn stage_name(stage: &Stage) -> &'static str {
    match stage {
        Stage::Launcher(_) => "launcher",
        Stage::Loading(_) => "loading",
        Stage::Frontend(_) => "frontend",
        Stage::Menu(_) | Stage::Screen(_) => "menu",
        Stage::Race(_) => "race",
    }
}

/// Everything the game reports after a frame.
fn state_of(session: &mut Session) -> State {
    let mut state = State {
        tick: session.clock.tick(),
        stage: if session.boot_notice_open() && matches!(session.stack.top(), Stage::Loading(_)) {
            "notice"
        } else {
            stage_name(session.stack.top())
        }
        .to_string(),
        ..State::default()
    };
    match session.stack.top() {
        Stage::Frontend(stage) => {
            state.frontend = stage.frontend.machine().current().map(str::to_string);
            state.map_event = stage
                .frontend
                .selected_event()
                .map(|event| event.name.clone());
            state.event_card = stage
                .frontend
                .event_card_page()
                .map(|page| page.to_string());
        }
        Stage::Launcher(stage) => {
            state.page = Some(
                stage
                    .launcher
                    .add_page()
                    .unwrap_or(if stage.launcher.is_cards() {
                        "launcher-cards"
                    } else {
                        "launcher-list"
                    })
                    .to_string(),
            );
            state.screen = Some(chooser_screen(stage));
        }
        Stage::Menu(_) | Stage::Screen(_) => {
            let Some(stage) = session.stack.menus() else {
                return state;
            };
            state.page = Some(stage.menu.page().id.clone());
            let tree = stage.menu.definition();
            state.root = Some(tree.pages[tree.root].id.clone());
            state.screen = Some(screen(stage, session.stack.screen()));
            state.hud_preview = session.hud_preview.report().map(str::to_string);
            let landed = session.opening_reads_landed();
            state.opening_reads = Some(if landed { "landed" } else { "reading" }.to_string());
        }
        _ => {}
    }
    // The race a launch handed the loader: from the race's own loading screen on. Before that
    // `race_options` is what the menus last wrote, which a pick still open may not have reached.
    if matches!(session.stack.top(), Stage::Race(_))
        || matches!(session.stack.top(), Stage::Loading(stage) if stage.race.is_some())
    {
        state.race = resolved(session);
    }
    state.hints = Some(
        session
            .hint_presses()
            .iter()
            .map(|press| match press {
                oag_ui::hints::Press::Button(button) => format!("{button:?}").to_ascii_lowercase(),
                oag_ui::hints::Press::Escape => "escape".to_string(),
            })
            .collect::<Vec<_>>()
            .join(","),
    )
    .filter(|names| !names.is_empty());
    state.cursor = Some(session.cursor_report().to_string());
    state.race_voices_held = Some(session.audio.held_race_voices()).filter(|held| *held > 0);
    let reading = crate::app::race_cache::is_filling()
        || session.hud_preview.is_loading()
        || session.preps.busy()
        || session.disc_data.is_reading()
        || session
            .read_ahead
            .as_ref()
            .is_some_and(oag_raceplay::Prefetch::is_reading);
    state.background_reads = if reading { "busy" } else { "idle" };
    state.pipelines_ahead = if session.pipelines_ahead.is_compiling() {
        "busy"
    } else {
        "idle"
    };
    state.loading_threads = oag_assets::load_trace::live::rows().len();
    state.speech_voices = Some(
        session
            .audio
            .output()
            .with_mixer(|mixer| mixer.voices_on(oag_audio::Bus::Speech)),
    )
    .filter(|voices| *voices > 0);
    state.stored_team.clone_from(&session.settings.race.team);
    state.held_races = session
        .stack
        .races_under_top()
        .map(|stage| {
            let ended = if stage.race.core.sim.finished() {
                "finished"
            } else {
                "paused"
            };
            let scene = if stage.scene.is_some() {
                "scene"
            } else {
                "none"
            };
            format!("{ended}:{scene}")
        })
        .collect();
    let race = match session.stack.top() {
        Stage::Race(stage) => Some(&stage.race),
        _ => session.stack.paused_race().map(|stage| &stage.race),
    };
    state.scenery_sort = race.map(|race| race.scenery_sort().name().to_string());
    let race_scene = match session.stack.top() {
        Stage::Race(stage) => stage.scene.as_deref(),
        _ => session
            .stack
            .paused_race()
            .and_then(|stage| stage.scene.as_deref()),
    };
    if let Some((pending, missed)) = race_scene.map(oag_raceplay::Scene::foliage_state) {
        state.foliage_pending = Some(pending);
        state.foliage_missed = Some(missed);
    }
    (state.replay, state.replay_at) = session.replay_names();
    (state.replay_follow, state.replay_hud) = session.replay_view_names();
    state.save = session.save_line_text();
    state.notice = session
        .notice
        .as_ref()
        .map(|notice| notice.text().to_string())
        .or_else(|| {
            session
                .boot_notice
                .as_ref()
                .and_then(|notice| notice.head())
                .map(|notice| notice.message.clone())
        })
        .or_else(|| session.waiting_text().map(str::to_string))
        .or_else(|| {
            session
                .reconnect_seconds()
                .map(|_| "RECONNECTING".to_string())
        });
    if let Stage::Race(stage) = session.stack.top() {
        state.photo = Some(session.photo_lens_name().to_string());
        state.photo_fx = session.photo_fx_name();
        state.photo_job = session.photo_fx_name().map(|_| session.photo_job_name());
        state.race_scene = Some(stage.scene.is_some());
        state.count = stage.count_shown.clone();
        state.ghost_row = stage
            .hud
            .as_ref()
            .and_then(|hud| hud.ghost_drawn())
            .map(str::to_string);
        state.glass_target = stage
            .scene
            .as_ref()
            .and_then(|scene| scene.reflection_target_size())
            .map(|(width, height)| format!("{width}x{height}"));
        state.endrace = stage
            .endrace
            .as_ref()
            .map(|endrace| if endrace.is_photo() { "photo" } else { "other" }.to_string());
        state.endrace_headline = stage
            .endrace
            .as_ref()
            .and_then(|e| e.headline())
            .map(|headline| format!("{headline:?}").to_ascii_lowercase());
        if let Some(menu) = stage.endrace.as_ref().and_then(|e| e.menu_on_screen()) {
            let id = |option: oag_ui_screens::endrace::MenuOption| option.idstring().to_string();
            state.endrace_options = Some(menu.options().iter().copied().map(id).collect());
            state.endrace_option = menu.selected().map(id);
        }
        if let Some((options, selected)) = stage.endrace.as_ref().and_then(|e| e.pure_menu()) {
            state.endrace_options = Some(options.into_iter().map(str::to_string).collect());
            state.endrace_option = selected.map(str::to_string);
        }
        state.loyalty_reveal = stage.endrace.as_ref().and_then(|e| e.loyalty_reveal());
        if stage.endrace.as_ref().is_some_and(|e| e.shows_event_page()) {
            state.endrace_page = Some("event".to_string());
        }
        if let Some((page, tile)) = stage.endrace.as_ref().and_then(|e| e.touch_page()) {
            state.endrace_page = Some(page);
            state.endrace_options = Some(vec!["restart".to_string(), "exit".to_string()]);
            state.endrace_option = Some(tile);
        }
        state.standings = stage
            .endrace
            .as_ref()
            .and_then(|e| e.standings_shown())
            .or_else(|| stage.scoreboard.as_ref()?.standings_shown())
            .map(|shown| if shown { "shown" } else { "hidden" }.to_string());
        let names = stage.race.core.craft_names();
        state.craft_names = (!names.is_empty()).then(|| names.join(","));
        state.hash = Some(format!("{:016x}", stage.race.core.sim.state_hash()));
        state.sim_tick = Some(stage.race.core.sim.world.tick);
        state.race_seed = Some(stage.replay_header.seed.to_string());
        state.campaign_skill = stage
            .run
            .campaign_ai_skill_scale
            .map(|scale| format!("{scale:.3}"));
        state.race_difficulty = stage
            .run
            .campaign_difficulty
            .map(|difficulty| format!("{difficulty:?}"));
        state.event_medal = stage
            .campaign_2048_event
            .is_some()
            .then(|| stage.observation().campaign_medal)
            .flatten()
            .map(|medal| format!("{medal:?}"));
        state.pilot_assist = Some(stage.race.core.sim.pilot_assist_level().name().to_string());
        state.control_scheme = Some(stage.race.core.sim.control_scheme().name().to_string());
        state.camera_view = Some(format!("{:?}", stage.race.camera_view()).to_lowercase());
        state.ghost_visible = Some(stage.race.ghost_visible());
        state.recorded_events = stage.race.recorded_event_count();
        state.humans = Some(stage.race.core.sim.world.human_slots().count());
        state.hud = Some(
            if session.race_hud_hidden() {
                "off"
            } else {
                "on"
            }
            .to_string(),
        );
    }
    let progress = session
        .current_run()
        .and_then(|run| run.tournament.as_ref());
    state.tournament =
        progress.map(|progress| format!("{}/{}", progress.leg_number(), progress.leg_count()));
    state.tournament_grid = session.race_options_now().and_then(|options| {
        let order = options
            .tournament_grid
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let all = if options.tournament_grid_places_people {
            "all:"
        } else {
            ""
        };
        (!order.is_empty()).then(|| format!("{all}{order}"))
    });
    state.tournament_points = progress.map(|progress| {
        (0..oag_gameplay::MAX_SHIPS)
            .map(|slot| progress.points(slot))
            .sum()
    });
    state.demo = match session.stack.top() {
        Stage::Race(stage) if stage.demo.is_some() => Some("running".to_string()),
        Stage::Loading(_) if session.demo.loading.is_some() => Some("loading".to_string()),
        _ => None,
    };
    state.benchmark = session.benchmark_phase().map(str::to_string);
    state.race_load = match session.stack.top() {
        Stage::Loading(stage) if stage.built_race.is_some() => Some("built".to_string()),
        Stage::Loading(_) => Some("reading".to_string()),
        _ => None,
    };
    state
}

/// The race the loader was handed; its `title` once it is loaded.
fn resolved(session: &Session) -> Option<Resolved> {
    let options = session.race_options_now()?;
    let race = match session.stack.top() {
        Stage::Race(stage) => Some(&stage.race),
        _ => None,
    };
    // A 2048 campaign event's load takes its mode from the event and leaves the run's
    // options on the RACE page's: a race on screen says what it runs.
    // While that load is read the mode is not known, and the log names none.
    let mode = race.map_or(options.mode, |race| race.core.sim.world.mode());
    let unknown = matches!(session.stack.top(), Stage::Loading(stage) if stage.from_event);
    Some(Resolved {
        mods: race.map_or_else(Vec::new, |race| {
            race.core
                .sim
                .extension_reports()
                .into_iter()
                .map(|r| r.mod_id)
                .collect()
        }),
        pickup: race.and_then(|race| {
            let slot = (0..usize::from(race.core.sim.world.ship_count))
                .find(|&slot| race.core.sim.world.person_flown(slot))?;
            race.core.sim.world.ships[slot]
                .pickup
                .weapon
                .map(|weapon| weapon.as_type().to_string())
        }),
        source: options.source.clone(),
        craft_source: options.craft_source.clone(),
        title: matches!(session.stack.top(), Stage::Race(_))
            .then(|| {
                session
                    .shell
                    .as_ref()
                    .map(|shell| shell.title.name.to_string())
            })
            .flatten(),
        track: options.track.clone(),
        track_file: options
            .foreign_track
            .as_ref()
            .map(|path| path.display().to_string()),
        team: options.team.clone(),
        variant: options.hull_variant.clone(),
        seat_teams: options
            .seat_picks
            .iter()
            .map(|pick| pick.team.clone())
            .collect(),
        mode: if unknown {
            String::new()
        } else {
            mode.name().to_string()
        },
        target: race
            .filter(|_| mode == oag_race::Mode::Eliminator)
            .map(|race| race.core.sim.eliminator_target()),
        rules: (mode == oag_race::Mode::Eliminator
            && options.eliminator_rules != oag_title::eliminator::RuleSet::Native)
            .then(|| options.eliminator_rules.name().to_string()),
    })
}

/// The screen that has the tick: an overlay if one is open, else the menu page.
/// The chooser as a screen: its cards or rows, the focused one labelled by what
/// it shows, `busy` while the cards' art is still being read.
fn chooser_screen(stage: &LauncherStage) -> Screen {
    let launcher = &stage.launcher;
    let row = |index: usize, id: String, label: String| Row {
        index,
        id: Some(id),
        label,
        action: None,
        kind: "entry",
        setting: None,
        value: None,
        values: Vec::new(),
        enabled: true,
    };
    let (rows, at): (Vec<Row>, usize) = if launcher.is_cards() {
        let list = launcher.card_list();
        let rows = list
            .iter()
            .enumerate()
            .map(|(index, card)| {
                let shown = &card.variants[launcher.shown_variant(card)];
                let source = &launcher.rows()[shown.row];
                let label = format!(
                    "{}:{}",
                    source.name,
                    shown.picture.as_deref().unwrap_or("none")
                );
                row(index, card.key.clone(), label)
            })
            .collect();
        (rows, launcher.focused_card())
    } else {
        let rows = launcher
            .rows()
            .iter()
            .enumerate()
            .map(|(index, source)| row(index, source.name.clone(), source.title().to_string()))
            .collect();
        (rows, launcher.cursor())
    };
    let focus = match launcher.add_button_focus() {
        // The chooser's own button comes after its games.
        Some(label) => Some(Focus {
            index: rows.len(),
            id: Some("add".to_string()),
            label,
            setting: None,
        }),
        None => rows.get(at).map(|focused| Focus {
            index: focused.index,
            id: focused.id.clone(),
            label: focused.label.clone(),
            setting: None,
        }),
    };
    Screen {
        kind: "launcher".to_string(),
        id: "launcher".to_string(),
        focus,
        rows,
        busy: stage.reading_art(),
        ..Screen::default()
    }
}

fn screen(stage: &MenuStage, over: Option<&crate::app::screen_stage::Screen>) -> Screen {
    let overlay = |kind: &str| Screen {
        kind: kind.to_string(),
        id: kind.to_string(),
        busy: stage.change.is_some(),
        zoom: stage.zoom_direction(),
        ..Screen::default()
    };
    if let Some(prompt) = &stage.prompt {
        // The id names what the prompt is for (`rejoinrace`, `online`), so a script can tell one
        // prompt from another; a variant's fields (a player's name) are not reported.
        let purpose = format!("{:?}", prompt.purpose).to_lowercase();
        let name = purpose
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or_default();
        let reading = prompt.reading_at();
        return Screen {
            id: name.to_string(),
            title: reading.map_or_else(String::new, |(title, _)| title.to_string()),
            // A scrolled text's focus is its first line on screen.
            focus: reading.map(|(title, top)| Focus {
                index: top,
                id: Some(top.to_string()),
                label: title.to_string(),
                setting: None,
            }),
            ..overlay("prompt")
        };
    }
    if let Some(over) = over {
        return match over {
            crate::app::screen_stage::Screen::Campaign(campaign) => campaign_screen(campaign),
            crate::app::screen_stage::Screen::Picker(open) => {
                let picker = &open.picker;
                let mut screen = picker_screen(&picker.model);
                screen.title = picker.layout.title.clone();
                screen.preview = Some(picker.drawn_preview());
                screen.liveries = u32::try_from(picker.model.variants().len()).ok();
                screen.repaints = Some(picker.repaints);
                screen.partner_preview = open.partner.as_deref().map(PickerStage::drawn_preview);
                if let Some((zoom, turn)) = picker.craft_report() {
                    screen.craft_zoom = Some(zoom);
                    screen.craft_turn = Some(turn);
                }
                screen
            }
            crate::app::screen_stage::Screen::PureChain(chain) => pure_chain_screen(chain),
            crate::app::screen_stage::Screen::PureReveal(open) => Screen {
                title: open.reveal.page().to_string(),
                ..overlay("pure-reveal")
            },
            crate::app::screen_stage::Screen::Join(open) => Screen {
                busy: stage.change.is_some(),
                ..join_screen(open.screen())
            },
            crate::app::screen_stage::Screen::Lan(open) => Screen {
                busy: stage.change.is_some(),
                ..join_screen(open)
            },
            crate::app::screen_stage::Screen::WindowLayout(open) => Screen {
                busy: stage.change.is_some(),
                ..window_layout_screen(open)
            },
            crate::app::screen_stage::Screen::SeatAssign(_) => overlay("seat-assign"),
        };
    }
    page_screen(stage)
}

/// The join screen (and LAN's lobby and host list, its other shapes) and the row its cursor is
/// on, by the row's name.
fn join_screen(join: &oag_ui_screens::join::Join) -> Screen {
    let name = |row| format!("{row:?}").to_lowercase();
    let rows = join.rows();
    Screen {
        kind: "join".to_string(),
        id: "join".to_string(),
        focus: join.hover().map(|row| {
            let index = rows.iter().position(|other| *other == row);
            Focus {
                index: index.unwrap_or_default(),
                id: Some(name(row)),
                label: name(row),
                setting: None,
            }
        }),
        // A list's rows arrive from the network, so a script `select`s one and waits for it.
        rows: rows
            .iter()
            .enumerate()
            .map(|(index, row)| Row {
                index,
                id: Some(name(*row)),
                label: name(*row),
                kind: "row",
                enabled: true,
                ..Row::default()
            })
            .collect(),
        footnote: join.footnote().map(str::to_string),
        ..Screen::default()
    }
}

/// The window layout screen and the row its cursor is on, by the row's name.
fn window_layout_screen(picker: &oag_ui_screens::window_layout::Picker) -> Screen {
    let row = format!("{:?}", picker.selected()).to_lowercase();
    Screen {
        kind: "window-layout".to_string(),
        id: "window-layout".to_string(),
        focus: Some(Focus {
            index: 0,
            id: Some(row.clone()),
            label: row,
            setting: None,
        }),
        ..Screen::default()
    }
}

/// Wipeout Pure's SINGLE PLAYER chain: the screen it is on (`id`, the disc's step name) and the
/// row under the cursor.
fn pure_chain_screen(chain: &crate::app::pure_chain_stage::PureChainStage) -> Screen {
    let row = chain.choice().selected_row();
    Screen {
        kind: "pure-chain".to_string(),
        id: format!("{:?}", chain.chain().at()).to_lowercase(),
        focus: row.map(|row| Focus {
            index: row.tag,
            id: Some(row.label.clone()),
            label: row.label.clone(),
            setting: None,
        }),
        ..Screen::default()
    }
}

/// The campaign's screen: which of its levels is open, and the grid or cell under the cursor.
fn campaign_screen(campaign: &crate::app::campaign_stage::CampaignStage) -> Screen {
    let (id, index, name) = campaign.drive_focus();
    Screen {
        kind: "campaign".to_string(),
        id: id.to_string(),
        focus: Some(Focus {
            index,
            id: Some(name.clone()),
            label: name,
            setting: None,
        }),
        pulse_ms: campaign
            .selector_seconds()
            .map(|s| (s * 1000.0).round() as u32),
        ..Screen::default()
    }
}

fn picker_screen(picker: &oag_ui_screens::picker::Picker) -> Screen {
    use oag_ui_screens::picker::Kind;
    let rows: Vec<Row> = picker
        .entries()
        .iter()
        .enumerate()
        .map(|(index, entry)| Row {
            index,
            id: Some(entry.id.clone()),
            label: entry.label.clone(),
            kind: "entry",
            enabled: true,
            ..Row::default()
        })
        .collect();
    let index = picker.index();
    Screen {
        footnote: picker.unavailable().map(str::to_string),
        kind: "picker".into(),
        id: match picker.kind() {
            Kind::Track => "track-select",
            Kind::Ship => "ship-select",
        }
        .into(),
        title: String::new(),
        focus: rows.get(index).map(|row| Focus {
            index,
            id: row.id.clone(),
            label: row.label.clone(),
            setting: None,
        }),
        step: Some(if picker.entries_across() {
            ("right", "left")
        } else {
            ("down", "up")
        }),
        rows,
        busy: false,
        zoom: None,
        pulse_ms: None,
        help: picker
            .has_help()
            .then(|| if picker.help_open() { "open" } else { "closed" }),
        help_text: picker.help_text().map(str::to_string),
        craft_zoom: None,
        craft_turn: None,
        preview: None,
        partner_preview: None,
        liveries: None,
        repaints: None,
        window: picker
            .list_window()
            .map(|shown| format!("{}-{}", shown.start, shown.end.saturating_sub(1))),
    }
}

fn page_screen(stage: &MenuStage) -> Screen {
    let menu = &stage.menu;
    let page = menu.page();
    let rows: Vec<Row> = page
        .entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let (kind, setting, value, values) = match entry {
                Entry::Submenu { .. } => ("submenu", None, None, Vec::new()),
                Entry::Run { .. } => ("action", None, None, Vec::new()),
                Entry::Back { .. } => ("back", None, None, Vec::new()),
                Entry::Binding { .. } => ("binding", None, None, Vec::new()),
                Entry::Inert { .. } => ("inert", None, None, Vec::new()),
                Entry::Shortcut { setting, bound, .. } => {
                    let bound = (!bound.is_empty()).then(|| bound.clone());
                    ("shortcut", Some(setting.clone()), bound, Vec::new())
                }
                Entry::Choice {
                    setting,
                    values,
                    current,
                    ..
                } => (
                    "choice",
                    Some(setting.clone()),
                    values.get(*current).map(|choice| choice.value.clone()),
                    values
                        .iter()
                        .map(|choice| Opt {
                            value: choice.value.clone(),
                            label: choice.label.clone(),
                            unavailable: choice.unavailable.clone(),
                        })
                        .collect(),
                ),
                Entry::Toggle { setting, .. } => (
                    "toggle",
                    Some(setting.clone()),
                    entry.value().map(|v| match v {
                        Value::Flag(true) => "on".to_string(),
                        Value::Flag(false) => "off".to_string(),
                        Value::Text(text) => text,
                    }),
                    Vec::new(),
                ),
            };
            Row {
                index,
                action: match entry {
                    Entry::Run { action, .. } => Some(action.name().to_string()),
                    _ => None,
                },
                id: page.meta.get(index).and_then(|meta| meta.id.clone()),
                label: entry.label().to_string(),
                kind,
                setting,
                value,
                values,
                enabled: !menu.is_disabled(entry),
            }
        })
        .collect();
    let index = menu.selected();
    Screen {
        footnote: None,
        kind: "page".into(),
        id: page.id.clone(),
        title: page.title.clone(),
        focus: rows.get(index).map(|row| Focus {
            index,
            id: row.id.clone(),
            label: row.label.clone(),
            setting: row.setting.clone(),
        }),
        step: None,
        rows,
        busy: stage.change.is_some(),
        zoom: stage.zoom_direction(),
        pulse_ms: None,
        help: None,
        help_text: None,
        craft_zoom: None,
        craft_turn: None,
        preview: None,
        partner_preview: None,
        liveries: None,
        repaints: None,
        window: None,
    }
}
