//! What `quick.txt` presses for a test run, in the words of the 3DS's test files: `fire`
//! (SQUARE on the even ticks), `fire-held`, `hold` (thrust held, no autopilot), `fire@<tick>`, `absorb@<tick>` (CIRCLE), `back` (TRIANGLE held) `arm=<slot>:<weapon>` and `give=<weapon>`
//! (the pickup slot is filled whenever it is empty) and `again=<times>` (RESTART RACE), as `oag-game --race` takes them.
//! `heavy@<tick>` raises the heaviest moment of weapon effects around the player's volley at that
//! tick (`Field::heavy`), and `wreck@<tick>` destroys the nearest craft ahead at it.

use crate::iso::Game;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use n3ds_drive::Button;
use n3ds_drive::replay::Pad;
use oag_tables::weapons::Weapon;
use psp::sys;

use crate::report::{self, Report};

/// Whether a person drives this run: no `quick.txt` presses for it.
pub fn attended() -> bool {
    std::fs::metadata("quick.txt").is_err()
}

/// Whether `quick.txt` drives this run's races, which then all draw the same seed.
pub fn fixed_luck() -> bool {
    let script = Script::read();
    !races().is_empty() || crate::has_word("autopilot") || script.drives() || script.again > 0
}

/// The circuits of the `race=<circuit folder>` words, in their order: a run nobody attends.
/// Each is an eight-craft Single Race (or `mode=`'s) on the autopilot that draws everything on every lap and
/// ends by itself.
pub fn races() -> Vec<String> {
    let text = std::fs::read_to_string("quick.txt").unwrap_or_default();
    text.split_whitespace()
        .filter_map(|word| word.strip_prefix("race=").map(Into::into))
        .collect()
}

/// `mode=<name>` in `quick.txt`: the mode of its `race=` races, a Single Race without it.
pub fn mode() -> oag_race::Mode {
    let text = std::fs::read_to_string("quick.txt").unwrap_or_default();
    text.split_whitespace()
        .find_map(|word| {
            word.strip_prefix("mode=")
                .and_then(oag_race::Mode::from_name)
        })
        .unwrap_or(oag_race::Mode::SingleRace)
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

/// The first of `games` whose file name holds the `image=` part; the card's file system may
/// give the name in capitals.
pub fn named(games: &[Game]) -> Option<&Game> {
    let part = image()?.to_ascii_lowercase();
    games
        .iter()
        .find(|game| game.name().to_ascii_lowercase().contains(&part))
}

/// `launcher` in `quick.txt`: the chooser is shown and picks its `image=` card by itself.
pub fn launcher() -> bool {
    crate::has_word("launcher")
}

#[derive(Default)]
pub struct Script {
    every_other: bool,
    /// SQUARE down on every tick, which is what fires a Cannon.
    held_fire: bool,
    back: bool,
    /// CROSS down on every tick, and no autopilot.
    pub hold: bool,
    fire: Option<u64>,
    absorb: Option<u64>,
    heavy: Option<u64>,
    wreck: Option<u64>,
    pub give: Option<Weapon>,
    /// The `arm=` words, for [`n3ds_drive::field::Field::arm`].
    pub arm: Vec<String>,
    again: u32,
}

/// The restarts `again=` has asked for since the program's start.
static RESTARTED: AtomicU32 = AtomicU32::new(0);

/// The tick at which `again=` restarts a race: after the countdown.
const RESTART_AT: u64 = 400;

impl Script {
    pub fn read() -> Self {
        let text = std::fs::read_to_string("quick.txt").unwrap_or_default();
        let mut script = Self::default();
        for word in text.split_whitespace() {
            if word == "fire" {
                script.every_other = true;
            } else if word == "fire-held" {
                script.held_fire = true;
            } else if word == "hold" {
                script.hold = true;
            } else if word == "back" {
                script.back = true;
            } else if let Some(tick) = word.strip_prefix("fire@") {
                script.fire = tick.parse().ok();
            } else if let Some(tick) = word.strip_prefix("absorb@") {
                script.absorb = tick.parse().ok();
            } else if let Some(tick) = word.strip_prefix("heavy@") {
                script.heavy = tick.parse().ok();
            } else if let Some(tick) = word.strip_prefix("wreck@") {
                script.wreck = tick.parse().ok();
            } else if let Some(times) = word.strip_prefix("again=") {
                script.again = times.parse().unwrap_or(0);
            } else if word.starts_with("arm=") {
                script.arm.push(word.into());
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
            || self.held_fire
            || self.back
            || self.hold
            || self.fire.is_some()
            || self.absorb.is_some()
            || self.give.is_some()
            || !self.arm.is_empty()
            || self.heavy.is_some()
            || self.wreck.is_some()
    }

    /// Whether `tick` is the `wreck@` tick.
    pub fn wrecks(&self, tick: u64) -> bool {
        self.wreck == Some(tick)
    }

    /// How far into the `heavy@` moment `tick` is, which starts half a second before it.
    pub fn heavy_since(&self, tick: u64) -> Option<u64> {
        (tick + 30).checked_sub(self.heavy?)
    }

    /// Whether `again=<times>` restarts the race at `tick`, as RESTART RACE does.
    pub fn restarts(&self, tick: u64) -> bool {
        tick == RESTART_AT
            && RESTARTED.load(Ordering::Relaxed) < self.again
            && RESTARTED.fetch_add(1, Ordering::Relaxed) < self.again
    }

    /// `pad` with what the script holds at `tick` added.
    pub fn press(&self, mut pad: Pad, tick: u64) -> Pad {
        if self.held_fire
            || (self.every_other && tick.is_multiple_of(2))
            || self.fire == Some(tick)
        {
            pad.held |= Button::Square.bit();
        }
        if self.hold {
            pad.held |= Button::Cross.bit();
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
