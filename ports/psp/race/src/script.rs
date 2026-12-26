//! What `quick.txt` presses for a test run, in the words of the 3DS's test files: `fire`
//! (SQUARE on the even ticks), `fire@<tick>`, `absorb@<tick>` (CIRCLE), `back` (TRIANGLE held) and `give=<weapon>`
//! (the pickup slot is filled whenever it is empty), as `oag-game --race` takes them.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use n3ds_drive::Button;
use n3ds_drive::replay::Pad;
use oag_tables::weapons::Weapon;
use psp::sys;

use crate::report::{self, Report};

/// The circuits of the `race=<circuit folder>` words, in their order: a run nobody attends.
/// Each is an eight-craft Single Race on the autopilot that draws everything on every lap and
/// ends by itself.
pub fn races() -> Vec<String> {
    let text = std::fs::read_to_string("quick.txt").unwrap_or_default();
    text.split_whitespace()
        .filter_map(|word| word.strip_prefix("race=").map(Into::into))
        .collect()
}

/// Puts `quick.txt` aside once its races are over: what comes next, in this sitting or after
/// another start, is a person's, launcher and steering included.
pub fn done(report: &mut Report) {
    let folder = report::folder().unwrap_or_default();
    let (from, to) = (
        format!("{folder}quick.txt\0"),
        format!("{folder}quick-done.txt\0"),
    );
    // SAFETY: both paths end in a nul. A name that is taken is an error, so the last one goes.
    let moved = unsafe {
        sys::sceIoRemove(to.as_ptr());
        sys::sceIoRename(from.as_ptr(), to.as_ptr())
    };
    report.say(if moved >= 0 {
        "the test run is over, quick.txt is quick-done.txt now".into()
    } else {
        format!("quick.txt stays: error {moved:#x}")
    });
    report.save();
}

/// `image=` in `quick.txt`: a part of the file name of the image a run takes.
pub fn image() -> Option<String> {
    let text = std::fs::read_to_string("quick.txt").unwrap_or_default();
    text.split_whitespace()
        .find_map(|word| word.strip_prefix("image=").map(Into::into))
}

/// `launcher` in `quick.txt`: the chooser is shown and picks its `image=` card by itself.
pub fn launcher() -> bool {
    crate::has_word("launcher")
}

#[derive(Default)]
pub struct Script {
    every_other: bool,
    back: bool,
    fire: Option<u64>,
    absorb: Option<u64>,
    pub give: Option<Weapon>,
}

impl Script {
    pub fn read() -> Self {
        let text = std::fs::read_to_string("quick.txt").unwrap_or_default();
        let mut script = Self::default();
        for word in text.split_whitespace() {
            if word == "fire" {
                script.every_other = true;
            } else if word == "back" {
                script.back = true;
            } else if let Some(tick) = word.strip_prefix("fire@") {
                script.fire = tick.parse().ok();
            } else if let Some(tick) = word.strip_prefix("absorb@") {
                script.absorb = tick.parse().ok();
            } else if let Some(name) = word.strip_prefix("give=") {
                script.give = Weapon::ALL
                    .into_iter()
                    .find(|weapon| weapon.as_type().eq_ignore_ascii_case(name));
            }
        }
        script
    }

    /// Whether the file presses or hands over anything: a test's race.
    pub fn drives(&self) -> bool {
        self.every_other
            || self.back
            || self.fire.is_some()
            || self.absorb.is_some()
            || self.give.is_some()
    }

    /// `pad` with what the script holds at `tick` added.
    pub fn press(&self, mut pad: Pad, tick: u64) -> Pad {
        if (self.every_other && tick.is_multiple_of(2)) || self.fire == Some(tick) {
            pad.held |= Button::Square.bit();
        }
        if self.back {
            pad.held |= Button::Triangle.bit();
        }
        if self.absorb == Some(tick) {
            pad.held |= Button::Circle.bit();
        }
        pad
    }
}
