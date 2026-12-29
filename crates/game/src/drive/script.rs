//! The script grammar of `--drive` / `--drive-file`.
//!
//! Steps are separated by newlines or `;`; `#` starts a comment. Words are separated by
//! spaces and a word in double quotes may contain them (`select "LAUNCH RACE"`).
//!
//! ```text
//! boot                             tap Start and Cross through the disc's own front end until our menus are up
//! until stage=menu within 3000     wait for a state; fails with the last state after N ticks
//! expect page=race                 the state must hold right now
//! select <row>                     move focus to a row by id, setting key, label or #index
//! set race.mode=time_trial         select that row, then step its value until it reads so
//! config controls.menu_back=circle apply that setting now, from any screen, as the menu applies a changed row; only `CONFIG_SETTINGS` are taken
//! press cross down                 tap each button in turn
//! press circle@1                   tap each from the placeholder keyboard of that seat (`--preseat`; seat 0 is the keyboard, plain `press`)
//! hold select left 40              hold every button down together for this many ticks
//! rstick 1 0 30                    a pad's right stick (x y), held for this many ticks; `lstick` is the left, which flies and steers
//! pull r2 0.6 30                   a pad's trigger (`l2` or `r2`) pulled this far, for this many ticks
//! escape                           the Escape key (a race: the pause menu's way out)
//! key                              a key no button is bound to went down
//! mouse 640 360                    the mouse moved to this window pixel
//! click                            the primary mouse button went down and up
//! wheel -5                         the mouse wheel turned this many detents (positive toward the player)
//! drag 120 -40                     the primary button held down, moved this far in window pixels from where the mouse is, and let go
//! click hint <button>              click the key or button hint on screen that presses this button, or `escape` (the footer's `(O) Help`)
//! draw                             draw the next frame, so `hints` reports what it shows (a drive draws only the frames it is asked for)
//! ticks 120                        let this many ticks pass
//! frames 0.25                      from here each frame is this fraction of a tick (above 0, at most 1; 1 is a whole tick again), so a `screenshot` lands between two 60 Hz steps as a faster display draws it
//! screenshot out.png               draw the next frame offscreen into a PNG
//! drop shot.png                    a file dropped on the window (a screenshot of ours opens in the replay viewer on the main menu or in a demo)
//! lose-device                      destroy the GPU device, as a driver reset would; the run ends with its loss reported and what it could keep saved
//! quit                             end the run (reaching the end of the script does too)
//! ```
//!
//! **Chosen, not measured:** the grammar and the default timeout.

use std::path::PathBuf;

use oag_gameplay::input::Button;

/// How many ticks a waiting step is given when it names none: thirty seconds of game time.
///
/// Ticks spent on a loading screen do not count - those are bounded by the wall clock - so a
/// slow disc read cannot spend a step's budget while the game is doing exactly what it should.
pub const DEFAULT_WITHIN: u32 = 1800;

/// What `config` applies, each setting with the values it takes: the settings that act the moment
/// they are applied and need no window. Another is refused by name when the script is read, not
/// ignored with a warning: a boot-only one (`graphics.renderer`), one that waits for the next
/// race (`graphics.msaa`, `controls.scheme`, `controls.pilot_assist`) and the window's
/// (`display.window_mode`, `display.monitor`: a drive has no window) would pass a script that
/// changed nothing.
pub const CONFIG_SETTINGS: &[(&str, &[&str])] = &[
    ("controls.menu_back", &["original", "circle", "triangle"]),
    ("graphics.perf_overlay", &["off", "fps", "pacing", "dev"]),
    ("graphics.scenery_sort", &["original", "depth"]),
    ("stereo.mode", &["on", "off"]),
];

/// The state keys a running race decides by its own ticks, with no thread answering on the wall
/// clock (`endrace` only until a screen is up: its pages are built on a worker while the race
/// runs, and the waits after that are paced).
const RACE_KEYS: [&str; 7] = [
    "stage",
    "sim_tick",
    "race_seed",
    "event_medal",
    "humans",
    "endrace",
    "count",
];

/// Whether every condition of a wait reads only what the race's own ticks settle
/// ([`RACE_KEYS`]), so the wait needs no pace to the wall clock while the simulation steps.
/// An empty wait is not one.
#[must_use]
pub fn waits_on_the_race_alone(conds: &[Cond]) -> bool {
    !conds.is_empty() && conds.iter().all(|c| RACE_KEYS.contains(&c.key.as_str()))
}

/// One `key=value` (or `key!=value`, or `key>=number`) test on the reported state. See [`State::get`](crate::drive::State::get).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cond {
    /// The state key: `stage`, `page`, `screen`, `focus`, `race.track`, and the rest `State::get` names.
    pub key: String,
    /// The text it is compared with, case-insensitively.
    pub value: String,
    /// `!=` rather than `=`.
    pub negated: bool,
    /// `>=`: a held number at least `value`. A wait on a counter that a slow frame can step
    /// past (`sim_tick` in a networked race) needs this.
    pub at_least: bool,
}

impl Cond {
    fn parse(word: &str) -> Result<Self, String> {
        let (key, value, negated, at_least) = if let Some((key, value)) = word.split_once("!=") {
            (key, value, true, false)
        } else if let Some((key, value)) = word.split_once(">=") {
            (key, value, false, true)
        } else {
            let (key, value) = word
                .split_once('=')
                .ok_or_else(|| format!("{word:?} is not key=value"))?;
            (key, value, false, false)
        };
        if at_least && value.parse::<u64>().is_err() {
            return Err(format!("{word:?}: >= compares numbers"));
        }
        if !super::State::is_key(key) {
            return Err(format!(
                "{key:?} is not a state key (stage, frontend, page, screen, screen.id, title, focus, opening_reads, race.*)"
            ));
        }
        Ok(Self {
            key: key.to_string(),
            value: value.to_string(),
            negated,
            at_least,
        })
    }

    /// Whether `held` (what the state says for [`Self::key`]) satisfies this: any of them equals
    /// the value, for `!=` none does, for `>=` any is a number no smaller.
    #[must_use]
    pub fn holds(&self, held: &[String]) -> bool {
        if self.at_least {
            let floor = self.value.parse::<u64>().unwrap_or(u64::MAX);
            return held
                .iter()
                .any(|held| held.parse::<u64>().is_ok_and(|n| n >= floor));
        }
        let equal = held
            .iter()
            .any(|held| held.eq_ignore_ascii_case(&self.value));
        equal != self.negated
    }
}

impl std::fmt::Display for Cond {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}{}{}",
            self.key,
            match (self.negated, self.at_least) {
                (true, _) => "!=",
                (_, true) => ">=",
                _ => "=",
            },
            self.value
        )
    }
}

/// A gesture a drive plays through the touch path, one frame a step. Positions are window
/// pixels, angles degrees clockwise on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    /// A finger down and up at a point.
    Tap { x: f32, y: f32 },
    /// One finger from a point to another over `ticks`.
    Drag {
        from: (f32, f32),
        to: (f32, f32),
        ticks: u32,
    },
    /// Two fingers about a centre, their half-distance going from `r0` to `r1`.
    Pinch {
        at: (f32, f32),
        r0: f32,
        r1: f32,
        ticks: u32,
    },
    /// Two fingers about a centre, half-distance `r`, turning from `a0` to `a1`.
    Twist {
        at: (f32, f32),
        r: f32,
        a0: f32,
        a1: f32,
        ticks: u32,
    },
}

/// A mouse button a drive step names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
}

impl MouseBtn {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "left" => Self::Left,
            "right" => Self::Right,
            "middle" => Self::Middle,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Middle => "middle",
        }
    }
}

/// The modifier a `wheel` step holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelMod {
    Plain,
    Ctrl,
    Shift,
}

/// What a run is told to do, one entry of a [`Script`].
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Tap Start and Cross in turn while the disc's own front end (the logo, the language list)
    /// is up, until our menus open. Its screens are the disc's and carry no rows to `select`.
    Boot { within: u32 },
    /// Wait until every condition holds.
    Until { conds: Vec<Cond>, within: u32 },
    /// Every condition must hold now.
    Expect { conds: Vec<Cond> },
    /// Move focus to this row.
    Select { target: String, within: u32 },
    /// Select the row of this setting and step its value to this one.
    Set {
        setting: String,
        value: String,
        within: u32,
    },
    /// Apply a setting the way a changed menu row does (`Session::apply_setting`), without
    /// the row: from any screen, a race's pause included.
    Config { setting: String, value: String },
    /// Tap each button in turn.
    Press(Vec<Button>),
    /// Tap each button in turn from the placeholder keyboard of its seat, which has no key to
    /// press (`oag_game::devrun::placeholder_devices`, `--preseat`).
    SeatPress(Vec<(u32, Button)>),
    /// Hold every button down together for this many ticks, then let go.
    Hold { buttons: Vec<Button>, ticks: u32 },
    /// A pad that is not there for this many ticks: its sticks and triggers read as given
    /// (`rstick`, `lstick`, `pull`), beside the buttons.
    Pad {
        pad: oag_input::view::ViewRaw,
        ticks: u32,
    },
    /// The Escape key, which a button tap does not reach.
    Escape,
    /// The Android system Back (`Session::back`): escape that never quits.
    Back,
    /// The window lost focus (alt-tab, the Steam overlay).
    Away,
    /// A key no button is bound to went down: somebody is at the machine.
    Key,
    /// A pad button by its own name goes down or comes up, for the program's shortcut alone
    /// (`oag_input::shortcut`): the game does not hear it.
    ShortcutPad {
        /// Which one, as `[stereo] button` spells it after `pad:`.
        control: oag_input::music::PadControl,
        /// Pressed, or let go.
        down: bool,
    },
    /// Text typed on the keyboard into the prompt that is open.
    Type(String),
    /// The craft in this grid slot is destroyed, as `--force-wreck` does to a capture
    /// (`RaceSim::force_destroy`). On `stage=race` only.
    Wreck(usize),
    /// The mouse moved to this window pixel.
    Mouse { x: f32, y: f32 },
    /// The mouse moved this far from where it last was, in window pixels.
    MouseRel { dx: f32, dy: f32 },
    /// A mouse button went down and up; left unless named.
    Click { button: MouseBtn },
    /// A mouse button went down, or up.
    MButton { button: MouseBtn, down: bool },
    /// The wheel turned this many detents, positive toward the player, with
    /// Ctrl (zoom) or Shift (roll) held where named.
    Wheel { m: WheelMod, detents: i32 },
    /// A button held, moved this far in window pixels from the pointer, and released.
    Drag { button: MouseBtn, dx: f32, dy: f32 },
    /// The pointer moved to the centre of a named EFFECTS panel row.
    FxRow(String),
    /// The same click, on the middle of the hint on screen that depicts this button.
    ClickHint(oag_ui::hints::Press),
    /// Fingers on the screen: a tap, a drag, a pinch or a twist (`touch ...`).
    Touch(Touch),
    /// Draw the next frame.
    Draw,
    /// Let this many ticks pass.
    Ticks(u32),
    /// Let this many milliseconds of wall time pass, a frame at a time at the pace a waiting
    /// step draws: a player's dwell on a screen, which a tick count cannot be.
    Wait(u32),
    /// Each frame from here is this fraction of a tick.
    Frames(f64),
    /// Write the next frame to this PNG.
    Screenshot(PathBuf),
    /// A file dropped on the window.
    Drop(PathBuf),
    /// Destroy the GPU device, so the game meets a lost device.
    LoseDevice,
    /// Write a campaign medal into the profile as the run stands, as a finished race would, so
    /// a script can meet a gate without flying the laps behind it.
    Medal {
        /// The campaign event's stored name (`tournament/Championship/Venom`).
        event: String,
        /// The tier.
        medal: oag_records::Medal,
    },
    /// End the run.
    Quit,
}

impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let list = |conds: &[Cond]| {
            conds
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        };
        match self {
            Self::Boot { within } => write!(f, "boot within {within}"),
            Self::Until { conds, within } => write!(f, "until {} within {within}", list(conds)),
            Self::Expect { conds } => write!(f, "expect {}", list(conds)),
            Self::Select { target, within } => write!(f, "select {target:?} within {within}"),
            Self::Set {
                setting,
                value,
                within,
            } => write!(f, "set {setting}={value} within {within}"),
            Self::Config { setting, value } => write!(f, "config {setting}={value}"),
            Self::Press(buttons) => write!(f, "press {buttons:?}"),
            Self::SeatPress(taps) => write!(f, "press {taps:?} by seat"),
            Self::Hold { buttons, ticks } => write!(f, "hold {buttons:?} {ticks}"),
            Self::Pad { pad, ticks } => write!(f, "pad {pad:?} {ticks}"),
            Self::Escape => f.write_str("escape"),
            Self::Back => f.write_str("back"),
            Self::Away => f.write_str("away"),
            Self::Key => f.write_str("key"),
            Self::ShortcutPad { control, down } => write!(
                f,
                "shortcut {} {}",
                if *down { "down" } else { "up" },
                oag_input::shortcut::Control::Pad(*control).label()
            ),
            Self::Type(text) => write!(f, "type {text}"),
            Self::Wreck(slot) => write!(f, "wreck {slot}"),
            Self::Mouse { x, y } => write!(f, "mouse {x} {y}"),
            Self::MouseRel { dx, dy } => write!(f, "mouse-rel {dx} {dy}"),
            Self::Click { button } => {
                if *button == MouseBtn::Left {
                    f.write_str("click")
                } else {
                    write!(f, "click {}", button.name())
                }
            }
            Self::MButton { button, down } => {
                write!(
                    f,
                    "mbutton {} {}",
                    button.name(),
                    if *down { "down" } else { "up" }
                )
            }
            Self::Wheel { m, detents } => match m {
                WheelMod::Plain => write!(f, "wheel {detents}"),
                WheelMod::Ctrl => write!(f, "wheel ctrl {detents}"),
                WheelMod::Shift => write!(f, "wheel shift {detents}"),
            },
            Self::Drag { button, dx, dy } => {
                if *button == MouseBtn::Left {
                    write!(f, "drag {dx} {dy}")
                } else {
                    write!(f, "drag {} {dx} {dy}", button.name())
                }
            }
            Self::FxRow(name) => write!(f, "fxrow {name}"),
            Self::Touch(t) => match t {
                Touch::Tap { x, y } => write!(f, "touch tap {x} {y}"),
                Touch::Drag { from, to, ticks } => write!(
                    f,
                    "touch drag {} {} {} {} {ticks}",
                    from.0, from.1, to.0, to.1
                ),
                Touch::Pinch { at, r0, r1, ticks } => {
                    write!(f, "touch pinch {} {} {r0} {r1} {ticks}", at.0, at.1)
                }
                Touch::Twist {
                    at,
                    r,
                    a0,
                    a1,
                    ticks,
                } => {
                    write!(f, "touch twist {} {} {r} {a0} {a1} {ticks}", at.0, at.1)
                }
            },
            Self::ClickHint(press) => write!(f, "click hint {press:?}"),
            Self::Draw => f.write_str("draw"),
            Self::Ticks(n) => write!(f, "ticks {n}"),
            Self::Wait(ms) => write!(f, "wait {ms}"),
            Self::Frames(fraction) => write!(f, "frames {fraction}"),
            Self::Screenshot(path) => write!(f, "screenshot {}", path.display()),
            Self::Drop(path) => write!(f, "drop {}", path.display()),
            Self::LoseDevice => f.write_str("lose-device"),
            Self::Medal { event, medal } => write!(f, "medal {event:?} {}", medal.word()),
            Self::Quit => f.write_str("quit"),
        }
    }
}

/// A parsed script.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Script {
    /// The steps, in order, with the 1-based line they came from.
    pub steps: Vec<(usize, Step)>,
}

fn words(statement: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut started) = (false, false);
    for c in statement.chars() {
        match c {
            '"' => {
                quoted.toggle();
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    out.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if quoted {
        return Err(format!("{statement:?}: a quote is never closed"));
    }
    if started {
        out.push(word);
    }
    Ok(out)
}

/// `press circle@1 cross@1`: every word names a seat from 1 up.
fn seat_press(words: &[String]) -> Result<Step, String> {
    let taps = words
        .iter()
        .map(|word| {
            let (name, seat) = word.split_once('@').ok_or_else(|| {
                format!("{word:?} names no seat: a press is all plain or all `button@seat`")
            })?;
            let seat: u32 = seat
                .parse()
                .map_err(|_| format!("{word:?}: {seat:?} is not a seat number"))?;
            if seat == 0 {
                return Err(format!(
                    "{word:?}: seat 0 is the keyboard, press without `@`"
                ));
            }
            let button = oag_core::buttons::button_from_name(name)
                .ok_or_else(|| format!("{name:?} is not a button"))?;
            Ok((seat, button))
        })
        .collect::<Result<_, String>>()?;
    Ok(Step::SeatPress(taps))
}

/// Splits a trailing `within N` off a statement's words.
fn within(words: &mut Vec<String>) -> Result<u32, String> {
    if words.len() >= 2 && words[words.len() - 2] == "within" {
        let n = words.pop().unwrap_or_default();
        words.pop();
        return n
            .parse()
            .map_err(|_| format!("within {n:?}: not a number of ticks"));
    }
    Ok(DEFAULT_WITHIN)
}

impl Script {
    /// Parses `text`.
    ///
    /// # Errors
    ///
    /// Names the first statement that is not a step and why.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut steps = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line_no = index + 1;
            let line = line.split('#').next().unwrap_or_default();
            for statement in line.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                let step = Self::statement(statement)
                    .map_err(|why| format!("line {line_no}: {statement:?}: {why}"))?;
                steps.push((line_no, step));
            }
        }
        Ok(Self { steps })
    }

    fn statement(statement: &str) -> Result<Step, String> {
        let mut words = words(statement)?;
        if words.is_empty() {
            return Err("empty".into());
        }
        let verb = words.remove(0).to_ascii_lowercase();
        let conds = |words: &[String]| -> Result<Vec<Cond>, String> {
            if words.is_empty() {
                return Err("needs key=value".into());
            }
            words.iter().map(|w| Cond::parse(w)).collect()
        };
        Ok(match verb.as_str() {
            "boot" => {
                let within = within(&mut words)?;
                if !words.is_empty() {
                    return Err("boot takes only `within N`".into());
                }
                Step::Boot { within }
            }
            "until" => {
                let within = within(&mut words)?;
                Step::Until {
                    conds: conds(&words)?,
                    within,
                }
            }
            "expect" => Step::Expect {
                conds: conds(&words)?,
            },
            "select" => {
                let within = within(&mut words)?;
                match words.as_slice() {
                    [target] => Step::Select {
                        target: target.clone(),
                        within,
                    },
                    _ => return Err("select takes one row (quote it if it has spaces)".into()),
                }
            }
            "set" => {
                let within = within(&mut words)?;
                let [pair] = words.as_slice() else {
                    return Err("set takes one setting=value".into());
                };
                let Some((key, value)) = pair.split_once('=').filter(|(key, _)| !key.is_empty())
                else {
                    return Err(format!("{pair:?} is not setting=value"));
                };
                let (key, value) = (key.to_string(), value.to_string());
                Step::Set {
                    setting: key,
                    value,
                    within,
                }
            }
            "config" => {
                let [pair] = words.as_slice() else {
                    return Err("config takes one setting=value".into());
                };
                let Some((key, value)) = pair.split_once('=').filter(|(key, _)| !key.is_empty())
                else {
                    return Err(format!("{pair:?} is not setting=value"));
                };
                let Some((_, values)) = CONFIG_SETTINGS.iter().find(|(setting, _)| *setting == key)
                else {
                    let takes: Vec<&str> = CONFIG_SETTINGS
                        .iter()
                        .map(|(setting, _)| *setting)
                        .collect();
                    return Err(format!(
                        "config does not apply {key:?} live in a drive; it takes {}",
                        takes.join(", ")
                    ));
                };
                if !values.contains(&value) {
                    return Err(format!(
                        "config {key} takes {}, not {value:?}",
                        values.join(", ")
                    ));
                }
                Step::Config {
                    setting: key.to_string(),
                    value: value.to_string(),
                }
            }
            "press" => {
                if words.is_empty() {
                    return Err("press needs a button".into());
                }
                if words.iter().any(|w| w.contains('@')) {
                    return seat_press(&words);
                }
                let buttons = words
                    .iter()
                    .map(|w| {
                        oag_core::buttons::button_from_name(w)
                            .ok_or_else(|| format!("{w:?} is not a button"))
                    })
                    .collect::<Result<_, _>>()?;
                Step::Press(buttons)
            }
            "hold" => {
                let Some(ticks) = words.pop() else {
                    return Err("hold needs buttons and a number of ticks".into());
                };
                let ticks = ticks
                    .parse()
                    .map_err(|_| format!("{ticks:?} is not a number of ticks"))?;
                if words.is_empty() {
                    return Err("hold needs a button".into());
                }
                let buttons = words
                    .iter()
                    .map(|w| {
                        oag_core::buttons::button_from_name(w)
                            .ok_or_else(|| format!("{w:?} is not a button"))
                    })
                    .collect::<Result<_, _>>()?;
                Step::Hold { buttons, ticks }
            }
            "rstick" | "lstick" => {
                let [x, y, ticks] = words.as_slice() else {
                    return Err(format!("{verb} takes x y and a number of ticks"));
                };
                let axis = |w: &String| {
                    w.parse::<f32>()
                        .ok()
                        .filter(|v| v.abs() <= 1.0)
                        .ok_or_else(|| format!("{w:?} is not an axis from -1 to 1"))
                };
                let stick = (axis(x)?, axis(y)?);
                let mut pad = oag_input::view::ViewRaw {
                    ..oag_input::view::ViewRaw::default()
                };
                if verb == "rstick" {
                    pad.right = stick;
                } else {
                    pad.left = stick;
                }
                Step::Pad {
                    pad,
                    ticks: ticks
                        .parse()
                        .map_err(|_| format!("{ticks:?} is not a number of ticks"))?,
                }
            }
            "pull" => {
                let [which, amount, ticks] = words.as_slice() else {
                    return Err("pull takes l2 or r2, an amount and a number of ticks".into());
                };
                let amount = amount
                    .parse::<f32>()
                    .ok()
                    .filter(|v| (0.0..=1.0).contains(v))
                    .ok_or_else(|| format!("{amount:?} is not a pull from 0 to 1"))?;
                let mut pad = oag_input::view::ViewRaw {
                    ..oag_input::view::ViewRaw::default()
                };
                match which.to_ascii_lowercase().as_str() {
                    "l2" => pad.l2 = amount,
                    "r2" => pad.r2 = amount,
                    other => return Err(format!("{other:?} is not l2 or r2")),
                }
                Step::Pad {
                    pad,
                    ticks: ticks
                        .parse()
                        .map_err(|_| format!("{ticks:?} is not a number of ticks"))?,
                }
            }
            "ticks" => match words.as_slice() {
                [n] => Step::Ticks(n.parse().map_err(|_| format!("{n:?} is not a number"))?),
                _ => return Err("ticks takes one number".into()),
            },
            "wait" => match words.as_slice() {
                [ms] => Step::Wait(
                    ms.parse()
                        .map_err(|_| format!("{ms:?} is not a number of milliseconds"))?,
                ),
                _ => return Err("wait takes one number of milliseconds".into()),
            },
            "frames" => match words.as_slice() {
                [fraction] => {
                    let fraction: f64 = fraction
                        .parse()
                        .map_err(|_| format!("{fraction:?} is not a number"))?;
                    if !(fraction > 0.0 && fraction <= 1.0) {
                        return Err("frames takes a fraction above 0 and at most 1".into());
                    }
                    Step::Frames(fraction)
                }
                _ => return Err("frames takes one fraction".into()),
            },
            "screenshot" => match words.as_slice() {
                [path] => Step::Screenshot(PathBuf::from(path)),
                _ => return Err("screenshot takes one path".into()),
            },
            "drop" => match words.as_slice() {
                [path] => Step::Drop(PathBuf::from(path)),
                _ => return Err("drop takes one path".into()),
            },
            "escape" if words.is_empty() => Step::Escape,
            "back" if words.is_empty() => Step::Back,
            "away" if words.is_empty() => Step::Away,
            "key" if words.is_empty() => Step::Key,
            "shortcut" => match words.as_slice() {
                [way, name] if way == "down" || way == "up" => Step::ShortcutPad {
                    control: oag_input::music::PadControl::parse(name)?,
                    down: way == "down",
                },
                _ => return Err("shortcut takes down or up and a pad button's name".into()),
            },
            "type" => match words.as_slice() {
                [text] => Step::Type(text.to_string()),
                _ => return Err("type takes one word".into()),
            },
            "wreck" => match words.as_slice() {
                [] => Step::Wreck(0),
                [slot] => Step::Wreck(
                    slot.parse()
                        .map_err(|_| format!("{slot:?} is not a grid slot"))?,
                ),
                _ => return Err("wreck takes one grid slot at most".into()),
            },
            "draw" if words.is_empty() => Step::Draw,
            "click" => match words.as_slice() {
                [] => Step::Click {
                    button: MouseBtn::Left,
                },
                [button] if MouseBtn::parse(button).is_some() => Step::Click {
                    button: MouseBtn::parse(button).unwrap(),
                },
                [hint, name] if hint == "hint" => Step::ClickHint(if name == "escape" {
                    oag_ui::hints::Press::Escape
                } else {
                    oag_ui::hints::Press::Button(
                        oag_core::buttons::button_from_name(name)
                            .ok_or_else(|| format!("{name:?} is not a button or escape"))?,
                    )
                }),
                _ => return Err("click takes nothing, a button, or `hint <button>`".into()),
            },
            "mbutton" => match words.as_slice() {
                [button, state] => {
                    let button = MouseBtn::parse(button)
                        .ok_or_else(|| format!("{button:?} is not left, right or middle"))?;
                    let down = match state.as_str() {
                        "down" => true,
                        "up" => false,
                        _ => return Err(format!("{state:?} is not down or up")),
                    };
                    Step::MButton { button, down }
                }
                _ => return Err("mbutton takes a button and down or up".into()),
            },
            "mouse" => match words.as_slice() {
                [x, y] => Step::Mouse {
                    x: x.parse().map_err(|_| format!("{x:?} is not a pixel"))?,
                    y: y.parse().map_err(|_| format!("{y:?} is not a pixel"))?,
                },
                _ => return Err("mouse takes an x and a y".into()),
            },
            "mouse-rel" => match words.as_slice() {
                [dx, dy] => Step::MouseRel {
                    dx: dx.parse().map_err(|_| format!("{dx:?} is not a pixel"))?,
                    dy: dy.parse().map_err(|_| format!("{dy:?} is not a pixel"))?,
                },
                _ => return Err("mouse-rel takes an x and a y distance".into()),
            },
            "wheel" => match words.as_slice() {
                [n] => Step::Wheel {
                    m: WheelMod::Plain,
                    detents: n
                        .parse()
                        .map_err(|_| format!("{n:?} is not a number of detents"))?,
                },
                [m, n] => {
                    let m = match m.as_str() {
                        "ctrl" => WheelMod::Ctrl,
                        "shift" => WheelMod::Shift,
                        _ => return Err(format!("{m:?} is not ctrl or shift")),
                    };
                    Step::Wheel {
                        m,
                        detents: n
                            .parse()
                            .map_err(|_| format!("{n:?} is not a number of detents"))?,
                    }
                }
                _ => return Err("wheel takes a number of detents, with ctrl or shift".into()),
            },
            "drag" => match words.as_slice() {
                [dx, dy] => Step::Drag {
                    button: MouseBtn::Left,
                    dx: dx.parse().map_err(|_| format!("{dx:?} is not a pixel"))?,
                    dy: dy.parse().map_err(|_| format!("{dy:?} is not a pixel"))?,
                },
                [button, dx, dy] => Step::Drag {
                    button: MouseBtn::parse(button)
                        .ok_or_else(|| format!("{button:?} is not left, right or middle"))?,
                    dx: dx.parse().map_err(|_| format!("{dx:?} is not a pixel"))?,
                    dy: dy.parse().map_err(|_| format!("{dy:?} is not a pixel"))?,
                },
                _ => {
                    return Err(
                        "drag takes an x and a y distance, with a button before them".into(),
                    );
                }
            },
            "fxrow" => match words.as_slice() {
                [name] => Step::FxRow(name.clone()),
                _ => return Err("fxrow takes a row name".into()),
            },
            "touch" => Step::Touch(parse_touch(&words)?),
            "lose-device" if words.is_empty() => Step::LoseDevice,
            "medal" => match words.as_slice() {
                [event, medal] => Step::Medal {
                    event: event.clone(),
                    medal: match medal.as_str() {
                        "gold" => oag_records::Medal::Gold,
                        "silver" => oag_records::Medal::Silver,
                        "bronze" => oag_records::Medal::Bronze,
                        _ => return Err(format!("{medal:?} is not gold, silver or bronze")),
                    },
                },
                _ => return Err("medal takes an event's stored name and a tier".into()),
            },
            "quit" => Step::Quit,
            other => return Err(format!("unknown step {other:?}")),
        })
    }
}

/// `touch tap x y`, `touch drag x0 y0 x1 y1 ticks`, `touch pinch cx cy r0 r1 ticks`,
/// `touch twist cx cy r a0 a1 ticks`.
fn parse_touch(words: &[String]) -> Result<Touch, String> {
    let (kind, rest) = words
        .split_first()
        .ok_or("touch takes tap, drag, pinch or twist")?;
    let num = |s: &String| {
        s.parse::<f32>()
            .map_err(|_| format!("{s:?} is not a number"))
    };
    let count = |s: &String| {
        s.parse::<u32>()
            .map_err(|_| format!("{s:?} is not a tick count"))
    };
    Ok(match (kind.as_str(), rest) {
        ("tap", [x, y]) => Touch::Tap { x: num(x)?, y: num(y)? },
        ("drag", [x0, y0, x1, y1, t]) => Touch::Drag {
            from: (num(x0)?, num(y0)?),
            to: (num(x1)?, num(y1)?),
            ticks: count(t)?,
        },
        ("pinch", [x, y, r0, r1, t]) => Touch::Pinch {
            at: (num(x)?, num(y)?),
            r0: num(r0)?,
            r1: num(r1)?,
            ticks: count(t)?,
        },
        ("twist", [x, y, r, a0, a1, t]) => Touch::Twist {
            at: (num(x)?, num(y)?),
            r: num(r)?,
            a0: num(a0)?,
            a1: num(a1)?,
            ticks: count(t)?,
        },
        _ => return Err("touch: tap x y | drag x0 y0 x1 y1 ticks | pinch cx cy r0 r1 ticks | twist cx cy r a0 a1 ticks".into()),
    })
}
