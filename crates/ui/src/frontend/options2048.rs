//! `Options_Definition.xml`: the settings hub `Home`'s own `FE_OPT_PLUS`
//! tile jumps straight into, and its four camera/audio/controls/pilot
//! sub-panels.
//!
//! # Hub versus panel
//!
//! `optionsshell->options` (`w2048::OPTIONS`) is an ordinary touch grid - four
//! `<TouchButton>`s (`Camera Button`/`Audio Button`/`Controls Button`/`Pilot
//! Button`) at `x` 95-345, each `redirect`-ing to one of the four screens
//! below, plus the tick to `save_2048_options`. That is real `<TouchButton>`
//! data, so it draws and answers to a tap through the same generic path
//! `Home`'s own tiles already use - nothing in this module touches it.
//!
//! The four sub-panels (`OptionsCamera`/`OptionsAudio`/`OptionsControls`/
//! `OptionsPilot`) are **nested inside** `options` in the XML, not siblings
//! of it - their own `Touchlist`/`TouchSlider` widgets sit at `x` 430-940,
//! the hub's own buttons stay at `x` 95-345, and neither overlaps the other.
//! None of the four carries a header or a back button of its own (contrast
//! `OptionsControlsConfig`, a true sibling page that does carry both) - so
//! `Frontend::draw_list` draws the **hub's** own widgets first, for the header and the
//! four entry buttons still visibly present, then the panel's own control on
//! top, and returns to the hub on a Circle press this build supplies:
//! `NEWGUI` authors no button for it anywhere on these four screens, the same
//! standing `newFEshell`'s own `<TouchHomeButton>` targets are on.
//! **`Home`'s own `FE_OPT_PLUS` tile jumps straight to `OptionsCamera`, never
//! to `options` itself** - read directly off `Definition.xml`, not a guess.
//!
//! # What is wired, and what is drawn inert
//!
//! **`OptionsCamera`'s `CameraP1` list** cycles
//! [`oag_display::display::CameraView`]'s three values in the file's own
//! order (`OPT_CLOSE`/`OPT_FAR`/`OPT_INT`) and **`OptionsAudio`'s two
//! `TouchSlider`s** step [`oag_sound::Volume`] - wait, this crate is
//! `oag-ui` and does not know that type; see [`Frontend::camera_choice`]/
//! [`Frontend::music_choice`]/[`Frontend::sfx_choice`], which carry a plain
//! index/percentage for the composition root to apply, the same "`None`
//! until touched" contract [`Frontend::chosen`] already sets for the
//! language picker; [`Frontend::pilot_choice`] is `OptionsPilot`'s `Pilot
//! Assist` list on the same terms. **`OptionsControls` draws its `VIEW
//! CONFIG` button**, which opens the bindings page; its `Motion Sensor` list has no axis to set here
//! and draws only under the original's controls.
//!
//! **`OptionsCamera` carries a second control, SCREEN SIZE**, below the list: the shared
//! `Safe Area Setting` slider (`oag_title::hud::SafeArea`, 80 to 100 in steps of 2). 2048's disc
//! authors no such option, so the widget is this build's, its rect **chosen** (under `CameraP1`'s
//! own, clear of its reset hint and of the screen's tick button). Up and Down move between the two, Left/Right and a click step it,
//! Square resets it to the title's default, and the composition root reads
//! [`Frontend::screen_size_choice`] every tick and applies it to the front end at once.
//!
//! **The starting index is `CameraP1`'s own authored `default="OPT_CLOSE"`
//! (index 0), which is also what [`oag_display::display::CameraView::default`]
//! now is** - a fresh Pulse profile starts on `OPT_CLOSE` too (measured
//! 2026-10-01, `camera.md`). Until then this picker started on `OPT_FAR`
//! because the type behind it did. Threading the live `Settings` into
//! `Frontend::booting` so the picker could seed itself from the session's
//! actual value needs `boot::assemble`'s own signature widened, which touches
//! every title's boot path for a value only this one reads; left as a
//! follow-up.

use oag_2048::frontend::states as w2048;
use oag_gameplay::cue::TouchCue;

use crate::pointer::{Pointer, contains};
use crate::screen::{TouchButton, TouchList, TouchSlider};

use super::touch::Launch;

use super::*;

/// `CameraP1`'s own three entries, in file order - `OptionsCamera`.
const CAMERA_ENTRIES: [&str; 3] = ["OPT_CLOSE", "OPT_FAR", "OPT_INT"];

/// `CameraP1`'s authored `default="OPT_CLOSE"`: index 0 of [`CAMERA_ENTRIES`].
const CAMERA_DEFAULT_INDEX: u8 = 0;
/// `Pilot Assist`'s own three entries - `OptionsPilot`. See [`Frontend::pilot_choice`].
const PILOT_ENTRIES: [&str; 3] = ["FE_OFF", "FE_NORMAL", "FE_SUPER"];
/// `Pilot Assist`'s authored `default="FE_NORMAL"`: index 1 of [`PILOT_ENTRIES`].
const PILOT_DEFAULT_INDEX: u8 = 1;
/// `Motion Sensor`'s own three entries - `OptionsControls`. Drawn, not wired.
const CONTROLS_ENTRIES: [&str; 3] = ["FE_CTRL_WIPEOUT", "FE_CTRL_RACER", "FE_CTRL_MOTION"];

const VOLUME_STEP: i32 = 10;
/// The page of this build's menu tree with the player's bindings, what `OptionsControls`'
/// `VIEW CONFIG` tile opens in place of the disc's `OptionsControlsConfig`: that page is a
/// picture of the Vita's own buttons (`vitacontrols`), wrong for a rebound pad or a keyboard.
const BINDINGS_PAGE: &str = "controls";
/// `OptionsAudio`'s two toggles by widget name: the sequential one, then the random one.
const ORDER_BUTTONS: [&str; 2] = ["Music Sequential", "Music Random"];
/// The row Up/Down reach below the two sliders.
const ORDER_ROW: usize = 2;

/// What the settings panels' controls hold on a fresh install, as the panels read them: the
/// list index for camera and pilot assist, a percentage for each volume.
///
/// **Supplied by the composition root** from the settings loader's own fresh file, so a
/// reset goes back to what a first run writes and the panels keep no table of defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionDefaults {
    /// `CameraP1`'s index in [`CAMERA_ENTRIES`] order.
    pub camera: u8,
    /// `Pilot Assist`'s index in [`PILOT_ENTRIES`] order.
    pub pilot: u8,
    /// `Music Volume`, `0..=100`.
    pub music: u32,
    /// `SFX Volume`, `0..=100`.
    pub sfx: u32,
    /// Whether the race playlist is shuffled.
    pub music_random: bool,
}

/// 2048's SCREEN SIZE control on `OptionsCamera`: the slider's range and where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenSize {
    range: oag_title::hud::SafeArea,
    value: u8,
    moved: bool,
}

/// Where a panel reset moves a control to.
enum PanelReset {
    ScreenSize(u8),
    Camera(u8),
    Pilot(u8),
    Music(u32),
    Sfx(u32),
    Order(bool),
}

impl Frontend {
    /// `OptionsCamera`'s own choice, once the player has moved it - `0`
    /// close, `1` far, `2` internal, `CameraP1`'s own entry order. `None`
    /// until touched.
    #[must_use]
    pub fn camera_choice(&self) -> Option<u8> {
        self.touch.camera_choice
    }

    /// `OptionsPilot`'s own choice once moved - `0` off, `1` normal, `2` super,
    /// the list's own order. `None` until touched.
    #[must_use]
    pub fn pilot_choice(&self) -> Option<u8> {
        self.touch.pilot_choice
    }

    /// `OptionsAudio`'s `Music Volume` slider, `0..=100`. `None` until moved.
    #[must_use]
    pub fn music_choice(&self) -> Option<u32> {
        self.touch.music_choice
    }

    /// `OptionsAudio`'s `SFX Volume` slider, `0..=100`. `None` until moved.
    #[must_use]
    pub fn sfx_choice(&self) -> Option<u32> {
        self.touch.sfx_choice
    }

    /// Tells `OptionsAudio`'s toggles the saved music order, `true` for random.
    pub fn set_music_order(&mut self, random: bool) {
        self.touch.music_order_saved = random;
    }

    /// The music order the player picked on `OptionsAudio`, `true` for random. `None` until
    /// touched.
    #[must_use]
    pub fn music_order_choice(&self) -> Option<bool> {
        self.touch.music_order_choice
    }

    fn music_order_held(&self) -> bool {
        self.touch
            .music_order_choice
            .unwrap_or(self.touch.music_order_saved)
    }

    fn choose_music_order(&mut self, random: bool) {
        self.touch.music_order_choice = Some(random);
        self.notes.push(format!(
            "OptionsAudio: music order {}",
            if random { "random" } else { "sequential" }
        ));
    }

    /// The two toggles' rects and ids, sequential first, as `current` authors them.
    fn order_buttons(&self, current: &str) -> Vec<(&TouchButton, [f32; 4])> {
        let Some(screen) = self.screens.by_name(current) else {
            return Vec::new();
        };
        ORDER_BUTTONS
            .iter()
            .filter_map(|name| {
                screen
                    .touch_buttons
                    .iter()
                    .find(|button| button.name.as_deref() == Some(*name))
            })
            .map(|button| (button, [button.x, button.y, button.width, button.height]))
            .collect()
    }

    /// Gives `OptionsCamera` its SCREEN SIZE control: the title's slider and the saved value
    /// (`None`: the slider's own default).
    pub fn set_screen_size(&mut self, range: oag_title::hud::SafeArea, saved: Option<u8>) {
        self.touch.screen_size = Some(ScreenSize {
            range,
            value: range.snapped(saved),
            moved: false,
        });
    }

    /// The SCREEN SIZE control's percent, once the player has moved it. `None` until touched.
    #[must_use]
    pub fn screen_size_choice(&self) -> Option<u8> {
        self.touch
            .screen_size
            .filter(|control| control.moved)
            .map(|control| control.value)
    }

    /// [`Self::screen_size_choice`] as the scale the front end is drawn at.
    #[must_use]
    pub fn screen_size_scale(&self) -> Option<f32> {
        self.touch
            .screen_size
            .filter(|control| control.moved)
            .map(|control| control.range.scale(Some(control.value)))
    }

    /// Whether SCREEN SIZE, not the camera list, is `OptionsCamera`'s focused control.
    fn screen_size_focused(&self, current: &str) -> bool {
        current == w2048::OPTIONS_CAMERA
            && self.touch.screen_size.is_some()
            && self.touch.camera_row == 1
    }

    /// SCREEN SIZE's own rect, where a tap steps it. **Chosen**, the disc authors no such widget.
    #[must_use]
    pub fn screen_size_rect(&self) -> Option<[f32; 4]> {
        self.touch.screen_size?;
        let list = self
            .screens
            .by_name(w2048::OPTIONS_CAMERA)?
            .touch_lists
            .first()?;
        Some([list.x, list.y + list.height + 38.0, list.width * 0.6, 30.0])
    }

    /// Tells the settings panels what a fresh install holds, for their reset. Until it is
    /// called a panel has nothing to reset to and offers no reset.
    pub fn set_option_defaults(&mut self, defaults: OptionDefaults) {
        self.touch.option_defaults = Some(defaults);
    }

    /// What the focused control on `current` would be reset to, when it differs from what
    /// it holds now. `OptionsControls` edits no setting and has nothing to reset.
    fn panel_reset_target(&self, current: &str) -> Option<PanelReset> {
        let defaults = self.touch.option_defaults?;
        match current {
            w2048::OPTIONS_CAMERA if self.screen_size_focused(current) => {
                let control = self.touch.screen_size?;
                let default = control.range.snapped(None);
                (control.value != default).then_some(PanelReset::ScreenSize(default))
            }
            w2048::OPTIONS_CAMERA => {
                let held = self.touch.camera_choice.unwrap_or(CAMERA_DEFAULT_INDEX);
                (held != defaults.camera).then_some(PanelReset::Camera(defaults.camera))
            }
            w2048::OPTIONS_PILOT => {
                let held = self.touch.pilot_choice.unwrap_or(PILOT_DEFAULT_INDEX);
                (held != defaults.pilot).then_some(PanelReset::Pilot(defaults.pilot))
            }
            w2048::OPTIONS_AUDIO if self.touch.audio_slider == ORDER_ROW => {
                (self.music_order_held() != defaults.music_random)
                    .then_some(PanelReset::Order(defaults.music_random))
            }
            w2048::OPTIONS_AUDIO if self.touch.audio_slider == 0 => {
                let held = self.touch.music_choice.unwrap_or(100);
                (held != defaults.music).then_some(PanelReset::Music(defaults.music))
            }
            w2048::OPTIONS_AUDIO => {
                let held = self.touch.sfx_choice.unwrap_or(100);
                (held != defaults.sfx).then_some(PanelReset::Sfx(defaults.sfx))
            }
            _ => None,
        }
    }

    /// Puts the focused control on `current` back on its default, which the composition
    /// root then applies the way it applies any other move of the control.
    fn reset_panel(&mut self, current: &str) {
        match self.panel_reset_target(current) {
            Some(PanelReset::ScreenSize(percent)) => {
                if let Some(control) = &mut self.touch.screen_size {
                    control.value = percent;
                    control.moved = true;
                }
            }
            Some(PanelReset::Camera(index)) => self.touch.camera_choice = Some(index),
            Some(PanelReset::Pilot(index)) => self.touch.pilot_choice = Some(index),
            Some(PanelReset::Music(percent)) => self.touch.music_choice = Some(percent),
            Some(PanelReset::Sfx(percent)) => self.touch.sfx_choice = Some(percent),
            Some(PanelReset::Order(random)) => self.choose_music_order(random),
            None => return,
        }
        self.touch_sound(TouchCue::Select);
        self.notes.push(format!("{current}: reset to default"));
    }

    /// The widget a panel's pointer targets are laid against: its list, else the focused slider.
    fn panel_widget_rect(&self, current: &str) -> Option<[f32; 4]> {
        if self.screen_size_focused(current) {
            return self.screen_size_rect();
        }
        if current == w2048::OPTIONS_AUDIO && self.touch.audio_slider == ORDER_ROW {
            let buttons = self.order_buttons(current);
            let (first, last) = (buttons.first()?.1, buttons.last()?.1);
            return Some([first[0], first[1], last[0] + last[2] - first[0], first[3]]);
        }
        let screen = self.screens.by_name(current)?;
        screen
            .touch_lists
            .first()
            .map(|list| [list.x, list.y, list.width, list.height])
            .or_else(|| {
                let focused = self.touch.audio_slider;
                screen
                    .touch_sliders
                    .get(focused)
                    .or_else(|| screen.touch_sliders.first())
                    .map(|slider| [slider.x, slider.y, slider.width, slider.height])
            })
    }

    /// Where the focused settings panel's reset hint sits and is hit - just under its
    /// widget - while the control is off its default; `None` otherwise. The same rect a tap
    /// is tested against, so a test or a capture finds the target where the player sees it.
    #[must_use]
    pub fn panel_reset_rect(&self) -> Option<[f32; 4]> {
        self.reset_rect_on(self.machine.current()?)
    }

    fn reset_rect_on(&self, current: &str) -> Option<[f32; 4]> {
        self.panel_reset_target(current)?;
        let [x, y, width, height] = self.panel_widget_rect(current)?;
        Some([x, y + height + 6.0, width, 28.0])
    }

    pub(super) fn update_options_panel(&mut self, input: &mut Input, current: &str) {
        if input.is_pressed(Button::Square) {
            input.consume_press(Button::Square);
            self.reset_panel(current);
        }
        let step = if input.is_pressed(Button::Right) {
            input.consume_press(Button::Right);
            1i32
        } else if input.is_pressed(Button::Left) {
            input.consume_press(Button::Left);
            -1i32
        } else {
            0
        };
        if step != 0 {
            self.step_panel(current, step);
        }
        if current == w2048::OPTIONS_CONTROLS
            && (input.is_pressed(Button::Cross) || input.is_pressed(Button::Start))
            && self.view_config(current).is_some()
        {
            input.consume_press(Button::Cross);
            input.consume_press(Button::Start);
            self.open_bindings(current);
            return;
        }
        if current == w2048::OPTIONS_CAMERA && self.touch.screen_size.is_some() {
            if input.is_pressed(Button::Down) {
                input.consume_press(Button::Down);
                self.touch.camera_row = 1;
            } else if input.is_pressed(Button::Up) {
                input.consume_press(Button::Up);
                self.touch.camera_row = 0;
            }
        }
        if current == w2048::OPTIONS_AUDIO {
            let last = if self.order_buttons(current).is_empty() {
                1
            } else {
                ORDER_ROW
            };
            if input.is_pressed(Button::Down) {
                input.consume_press(Button::Down);
                self.touch.audio_slider = (self.touch.audio_slider + 1).min(last);
            } else if input.is_pressed(Button::Up) {
                input.consume_press(Button::Up);
                self.touch.audio_slider = self.touch.audio_slider.saturating_sub(1);
            }
        }
        if self.touch.roles.take_back(input) {
            self.touch_sound(TouchCue::Select);
            self.notes.push(format!(
                "{current}: Back pressed, returning to {} - chosen, no widget names this button",
                w2048::OPTIONS
            ));
            self.machine.fire(w2048::OPTIONS);
        }
    }

    /// One step (`+1`/`-1`) on whichever control `current` owns - the shared
    /// core of the pad's Left/Right and a pointer click on the widget's own
    /// rect.
    fn step_panel(&mut self, current: &str, step: i32) {
        let before = self.panel_values();
        self.apply_panel_step(current, step);
        // The original posts on a change only: a slider at its end is silent.
        if self.panel_values() != before {
            let slider = self.screen_size_focused(current) || current == w2048::OPTIONS_AUDIO;
            self.touch_sound(if slider {
                TouchCue::Step
            } else {
                TouchCue::Change
            });
        }
    }

    /// Every value a settings panel can step.
    fn panel_values(&self) -> [Option<u32>; 7] {
        [
            Some(u32::from(self.music_order_held())),
            self.touch.screen_size.map(|c| u32::from(c.value)),
            self.touch.camera_choice.map(u32::from),
            Some(self.touch.controls_index as u32),
            self.touch.pilot_choice.map(u32::from),
            Some(self.touch.music_choice.unwrap_or(100)),
            Some(self.touch.sfx_choice.unwrap_or(100)),
        ]
    }

    fn apply_panel_step(&mut self, current: &str, step: i32) {
        match current {
            w2048::OPTIONS_CAMERA if self.screen_size_focused(current) => {
                if let Some(control) = &mut self.touch.screen_size {
                    let values: Vec<u8> = control.range.values().collect();
                    let at = values.iter().position(|v| *v == control.value).unwrap_or(0);
                    let next = (at as i32 + step).clamp(0, values.len() as i32 - 1) as usize;
                    control.value = values[next];
                    control.moved = true;
                    self.notes
                        .push(format!("OptionsCamera: SCREEN SIZE {}", control.value));
                }
            }
            w2048::OPTIONS_CAMERA => {
                let len = CAMERA_ENTRIES.len() as i32;
                let index = self.touch.camera_choice.unwrap_or(CAMERA_DEFAULT_INDEX) as i32;
                let index = (index + step).rem_euclid(len);
                self.touch.camera_choice = Some(index as u8);
                self.notes
                    .push(format!("OptionsCamera: {}", CAMERA_ENTRIES[index as usize]));
            }
            // Nothing reads the motion sensor list, so it is drawn and stepped only under the
            // original's controls.
            w2048::OPTIONS_CONTROLS if self.touch.original_controls => {
                let len = CONTROLS_ENTRIES.len() as i32;
                self.touch.controls_index =
                    (self.touch.controls_index as i32 + step).rem_euclid(len) as usize;
            }
            w2048::OPTIONS_PILOT => {
                let len = PILOT_ENTRIES.len() as i32;
                let index = self.touch.pilot_choice.unwrap_or(PILOT_DEFAULT_INDEX) as i32;
                self.touch.pilot_choice = Some((index + step).rem_euclid(len) as u8);
            }
            w2048::OPTIONS_AUDIO if self.touch.audio_slider == ORDER_ROW => {
                let random = step > 0;
                if random != self.music_order_held() {
                    self.choose_music_order(random);
                }
            }
            w2048::OPTIONS_AUDIO => {
                let current_value = if self.touch.audio_slider == 0 {
                    self.touch.music_choice.unwrap_or(100)
                } else {
                    self.touch.sfx_choice.unwrap_or(100)
                };
                let next = (current_value as i32 + step * VOLUME_STEP).clamp(0, 100) as u32;
                if self.touch.audio_slider == 0 {
                    self.touch.music_choice = Some(next);
                    self.notes
                        .push(format!("OptionsAudio: Music Volume {next}"));
                } else {
                    self.touch.sfx_choice = Some(next);
                    self.notes.push(format!("OptionsAudio: SFX Volume {next}"));
                }
            }
            _ => {}
        }
    }

    /// The pointer on a settings panel: a click inside the widget's own rect
    /// steps it forward by one, the way a d-pad Right already does, since a
    /// `Touchlist`'s per-entry rects are chosen (see `draw_touch_list`'s own
    /// doc) and a generic in-rect click is honest about not claiming to hit
    /// one entry rather than another.
    pub(super) fn options_panel_pointer(&mut self, pointer: &Pointer) -> bool {
        let Some(current) = self.machine.current().map(str::to_string) else {
            return false;
        };
        if !pointer.clicked {
            return true;
        }
        let Some(at) = pointer.at else {
            return true;
        };
        if self
            .reset_rect_on(&current)
            .is_some_and(|rect| contains(rect, at))
        {
            self.reset_panel(&current);
            return true;
        }
        if current == w2048::OPTIONS_CAMERA
            && self
                .screen_size_rect()
                .is_some_and(|rect| contains(rect, at))
        {
            self.touch.camera_row = 1;
            self.step_panel(&current, 1);
            return true;
        }
        if current == w2048::OPTIONS_CAMERA {
            self.touch.camera_row = 0;
        }
        if current == w2048::OPTIONS_AUDIO {
            self.audio_pointer(&current, at);
            return true;
        }
        if current == w2048::OPTIONS_CONTROLS {
            if self
                .view_config(&current)
                .is_some_and(|(_, rect)| contains(rect, at))
            {
                self.open_bindings(&current);
                return true;
            }
            if !self.touch.original_controls {
                return true;
            }
        }
        let widget_rect = self.screens.by_name(&current).and_then(|screen| {
            screen
                .touch_lists
                .first()
                .map(|list| [list.x, list.y, list.width, list.height])
        });
        if widget_rect.is_some_and(|rect| contains(rect, at)) {
            self.step_panel(&current, 1);
        }
        true
    }

    /// A tap or click on `OptionsAudio`: a slider takes the value under the finger, to the
    /// step the pad moves in (**chosen**), and a toggle sets the order.
    fn audio_pointer(&mut self, current: &str, at: (f32, f32)) {
        let tapped = self
            .order_buttons(current)
            .into_iter()
            .position(|(_, rect)| contains(rect, at));
        if let Some(which) = tapped {
            self.touch.audio_slider = ORDER_ROW;
            let random = which == 1;
            if random != self.music_order_held() {
                self.choose_music_order(random);
                self.touch_sound(TouchCue::Change);
            }
            return;
        }
        let Some(screen) = self.screens.by_name(current) else {
            return;
        };
        let Some((row, share)) = screen
            .touch_sliders
            .iter()
            .enumerate()
            .find_map(|(row, s)| {
                contains([s.x, s.y, s.width, s.height], at).then(|| (row, (at.0 - s.x) / s.width))
            })
        else {
            return;
        };
        self.touch.audio_slider = row;
        let held = if row == 0 {
            self.touch.music_choice
        } else {
            self.touch.sfx_choice
        }
        .unwrap_or(100);
        let steps = (share.clamp(0.0, 1.0) * 100.0 / VOLUME_STEP as f32).round() as i32;
        let delta = steps - held as i32 / VOLUME_STEP;
        if delta != 0 {
            self.step_panel(current, delta);
        }
    }

    /// `OptionsControls`' `VIEW CONFIG` button, the one that authors a redirect.
    fn view_config(&self, current: &str) -> Option<(&TouchButton, [f32; 4])> {
        self.screens
            .by_name(current)?
            .touch_buttons
            .iter()
            .find(|button| button.redirect.is_some())
            .map(|button| (button, [button.x, button.y, button.width, button.height]))
    }

    /// Leaves for the bindings page, to come back to `current` with the back stack it had.
    fn open_bindings(&mut self, current: &str) {
        self.touch_sound(TouchCue::Select);
        self.notes.push(format!(
            "{current}: VIEW CONFIG pressed, opening the {BINDINGS_PAGE} page"
        ));
        self.touch.page_return = Some((current.to_string(), self.touch.history.clone()));
        self.touch.launch = Some(Launch::Page(BINDINGS_PAGE.to_string()));
        self.machine.fire(w2048::LAUNCH_2048);
    }

    /// `options`'s own widgets, then the sub-panel's `Touchlist`/`TouchSlider`
    /// on top - see the module docs for why both draw.
    pub(super) fn draw_options_panel(&self, current: &str, out: &mut Vec<Draw>) {
        let Some(screen) = self.screens.by_name(current) else {
            return;
        };
        let cursor = self.global_colour("Orange2048");
        match current {
            w2048::OPTIONS_CAMERA => {
                if let Some(list) = screen.touch_lists.first() {
                    self.draw_touch_list(
                        list,
                        &CAMERA_ENTRIES,
                        self.touch.camera_choice.unwrap_or(CAMERA_DEFAULT_INDEX) as usize,
                        cursor,
                        out,
                    );
                }
                if let (Some(control), Some(rect)) =
                    (self.touch.screen_size, self.screen_size_rect())
                {
                    let label = self
                        .strings
                        .get_or_fallback("OAG_DISPLAY_SCREEN_SIZE", "SCREEN SIZE")
                        .to_string();
                    self.draw_touch_slider(
                        &TouchSlider {
                            name: None,
                            idstring: None,
                            x: rect[0],
                            y: rect[1],
                            width: rect[2],
                            height: rect[3],
                            min: f32::from(control.range.min_percent),
                            max: f32::from(control.range.max_percent),
                            default: f32::from(control.range.default_percent),
                        },
                        &format!("{label} {}", control.value),
                        u32::from(control.value),
                        self.touch.camera_row == 1,
                        cursor,
                        out,
                    );
                }
            }
            w2048::OPTIONS_CONTROLS => {
                if self.touch.original_controls
                    && let Some(list) = screen.touch_lists.first()
                {
                    self.draw_touch_list(
                        list,
                        &CONTROLS_ENTRIES,
                        self.touch.controls_index,
                        cursor,
                        out,
                    );
                }
                self.draw_view_config(current, cursor, out);
            }
            w2048::OPTIONS_PILOT => {
                if let Some(list) = screen.touch_lists.first() {
                    self.draw_touch_list(
                        list,
                        &PILOT_ENTRIES,
                        self.touch.pilot_choice.unwrap_or(PILOT_DEFAULT_INDEX) as usize,
                        cursor,
                        out,
                    );
                }
            }
            w2048::OPTIONS_AUDIO => {
                self.draw_order_buttons(current, cursor, out);
                for (i, slider) in screen.touch_sliders.iter().enumerate() {
                    let value = if i == 0 {
                        self.touch.music_choice.unwrap_or(100)
                    } else {
                        self.touch.sfx_choice.unwrap_or(100)
                    };
                    let label = slider
                        .idstring
                        .as_deref()
                        .map(|id| self.strings.get_or_id(id).to_string())
                        .unwrap_or_default();
                    self.draw_touch_slider(
                        slider,
                        &format!("{label} {value}%"),
                        value,
                        i == self.touch.audio_slider,
                        cursor,
                        out,
                    );
                }
            }
            _ => {}
        }
        if let Some(rect) = self.reset_rect_on(current) {
            out.push(Draw::Text {
                x: rect[0] + rect[2] * 0.5,
                y: rect[1],
                scale: 0.5,
                color: [1.0, 1.0, 1.0, 1.0],
                border: None,
                align: Align::Centre,
                text: self
                    .strings
                    .get_or_fallback("OAG_MENU_RESET_TO_DEFAULT", "RESET TO DEFAULT")
                    .to_string(),
                wrap_width: Some(rect[2]),
            });
        }
    }

    /// One `Touchlist`, its `len` entries spaced evenly across its own
    /// authored rect - **chosen, not measured**, the same standing every
    /// per-entry layout in this crate's touch screens carries: the widget
    /// authors one rect for the whole strip and no per-entry position.
    fn draw_touch_list(
        &self,
        list: &TouchList,
        entries: &[&str],
        selected: usize,
        cursor: [f32; 4],
        out: &mut Vec<Draw>,
    ) {
        let tile = self.global_colour("Blue2048");
        let count = entries.len().max(1) as f32;
        let cell_w = list.width / count;
        for (i, label) in entries.iter().enumerate() {
            let rect = if list.vertical {
                [
                    list.x,
                    list.y + (list.height / count) * i as f32,
                    list.width,
                    list.height / count,
                ]
            } else {
                [list.x + cell_w * i as f32, list.y, cell_w, list.height]
            };
            out.push(Draw::Fill {
                rect,
                color: if i == selected { cursor } else { tile },
            });
            out.push(Draw::Text {
                x: rect[0] + rect[2] * 0.5,
                y: rect[1] + rect[3] * 0.5 - 8.0,
                scale: 0.5,
                color: [1.0, 1.0, 1.0, 1.0],
                border: None,
                align: Align::Centre,
                text: self.strings.get_or_id(label).to_string(),
                wrap_width: Some(rect[2] - 4.0),
            });
        }
    }

    /// The two music order toggles: the chosen one filled, `Orange2048` while its row is the
    /// pad's (and always under the original's controls, which draw no focus), `Grey2048` while
    /// the pad is on a slider, as an unfocused slider's value is. The glyph sits at the left of
    /// the box with the label beside it (**chosen**, the widget authors one box).
    fn draw_order_buttons(&self, current: &str, cursor: [f32; 4], out: &mut Vec<Draw>) {
        let tile = self.global_colour("Blue2048");
        let held = usize::from(self.music_order_held());
        let focused = self.touch.original_controls
            || !self.touch.pad_cursor
            || self.touch.audio_slider == ORDER_ROW;
        for (which, (button, rect)) in self.order_buttons(current).into_iter().enumerate() {
            let color = if which != held {
                tile
            } else if focused {
                cursor
            } else {
                self.global_colour("Grey2048")
            };
            out.push(Draw::Fill { rect, color });
            let mut text_from = rect[0];
            if let Some(placed) = button.src.as_deref().and_then(|src| self.placed(src)) {
                let (w, h) = (placed.width as f32, placed.height as f32);
                out.push(Self::sprite_at(
                    [rect[0] + 8.0, rect[1] + (rect[3] - h) * 0.5, w, h],
                    placed,
                    self.global_colour("White2048"),
                ));
                text_from += w + 8.0;
            }
            let label = button
                .idstring
                .as_deref()
                .map(|id| self.strings.get_or_id(id).to_string())
                .unwrap_or_default();
            let width = rect[0] + rect[2] - text_from;
            out.push(Draw::Text {
                x: text_from + width * 0.5,
                y: rect[1] + rect[3] * 0.5 - 8.0,
                scale: 0.5,
                color: [1.0; 4],
                border: None,
                align: Align::Centre,
                text: label,
                wrap_width: Some(width - 4.0),
            });
        }
    }

    /// The `VIEW CONFIG` text button, `Orange2048` while the pad is on the screen.
    fn draw_view_config(&self, current: &str, cursor: [f32; 4], out: &mut Vec<Draw>) {
        let Some((button, rect)) = self.view_config(current) else {
            return;
        };
        let focused = self.touch.pad_cursor && !self.touch.original_controls;
        out.push(Draw::Fill {
            rect,
            color: if focused {
                cursor
            } else {
                self.global_colour("Blue2048")
            },
        });
        out.push(Draw::Text {
            x: rect[0] + rect[2] * 0.5,
            y: rect[1] + rect[3] * 0.5 - 8.0,
            scale: 0.5,
            color: [1.0; 4],
            border: None,
            align: Align::Centre,
            text: button
                .idstring
                .as_deref()
                .map(|id| self.strings.get_or_id(id).to_string())
                .unwrap_or_default(),
            wrap_width: Some(rect[2] - 4.0),
        });
    }

    fn draw_touch_slider(
        &self,
        slider: &TouchSlider,
        caption: &str,
        value: u32,
        focused: bool,
        cursor: [f32; 4],
        out: &mut Vec<Draw>,
    ) {
        let tile = self.global_colour("Blue2048");
        let rect = [slider.x, slider.y, slider.width, slider.height];
        out.push(Draw::Fill { rect, color: tile });
        let filled_width = if slider.max > slider.min {
            slider.width * (value as f32 - slider.min) / (slider.max - slider.min)
        } else {
            0.0
        };
        // The value is `Orange2048` on the focused slider and `Grey2048`, the palette's inactive
        // colour, on the other, so the focus reads whatever the values are.
        out.push(Draw::Fill {
            rect: [
                slider.x,
                slider.y,
                filled_width.clamp(0.0, slider.width),
                slider.height,
            ],
            color: if focused {
                cursor
            } else {
                self.global_colour("Grey2048")
            },
        });
        out.push(Draw::Text {
            x: rect[0] + rect[2] * 0.5,
            y: rect[1] + rect[3] * 0.5 - 8.0,
            scale: 0.5,
            color: [1.0, 1.0, 1.0, 1.0],
            border: None,
            align: Align::Centre,
            text: caption.to_string(),
            wrap_width: Some(rect[2] - 4.0),
        });
    }
}
