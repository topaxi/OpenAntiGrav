//! What `quick.txt` presses for a test run, in the words of the 3DS's test files: `fire`
//! (SQUARE on the even ticks), `fire@<tick>`, `absorb@<tick>` (CIRCLE) and `give=<weapon>`
//! (the pickup slot is filled whenever it is empty), as `oag-game --race` takes them.

use n3ds_drive::Button;
use n3ds_drive::replay::Pad;
use oag_tables::weapons::Weapon;

#[derive(Default)]
pub struct Script {
    every_other: bool,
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
            } else if let Some(tick) = word.strip_prefix("fire@") {
                script.fire = tick.parse().ok();
            } else if let Some(tick) = word.strip_prefix("absorb@") {
                script.absorb = tick.parse().ok();
            } else if let Some(name) = word.strip_prefix("give=") {
                script.give = Weapon::from_type(name);
            }
        }
        script
    }

    /// `pad` with what the script holds at `tick` added.
    pub fn press(&self, mut pad: Pad, tick: u64) -> Pad {
        if (self.every_other && tick.is_multiple_of(2)) || self.fire == Some(tick) {
            pad.held |= Button::Square.bit();
        }
        if self.absorb == Some(tick) {
            pad.held |= Button::Circle.bit();
        }
        pad
    }
}
