//! The pad mapping, and a recorded run: the raw input of every tick and what the desktop's
//! simulation made of it, so another machine can say the first tick and field that differ.

use oag_core::math::Vec3;

use crate::{Button, Drive, Input, InputSnapshot};

/// The circle pad's usable travel from its centre, and the dead centre taken out of it
/// (`oag_input::pad::{deadzone, STICK_DEADZONE}`). The travel is **chosen**.
pub const PAD_TRAVEL: f32 = 150.0;
const DEADZONE: f32 = 0.1;

fn larger(a: f32, b: f32) -> f32 {
    if b.abs() > a.abs() { b } else { a }
}

fn axis(raw: i16) -> f32 {
    let value = (f32::from(raw) / PAD_TRAVEL).clamp(-1.0, 1.0);
    let magnitude = value.abs();
    if magnitude <= DEADZONE {
        return 0.0;
    }
    let scaled = (magnitude - DEADZONE) / (1.0 - DEADZONE);
    scaled.min(1.0).copysign(value)
}

/// One tick's held buttons and raw circle pad.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pad {
    /// [`Button::bit`] of everything held.
    pub held: u32,
    pub x: i16,
    pub y: i16,
}

impl Pad {
    /// The snapshot the simulation takes; `buttons` keeps the edges between ticks.
    pub fn snapshot(self, buttons: &mut Input) -> InputSnapshot {
        buttons.begin_frame(self.held);
        let axis_of = |b: Button| if buttons.is_held(b) { 1.0 } else { 0.0 };
        // The d-pad steers and pitches too, the larger of the two winning, as `oag_input`
        // merges them.
        let digital_x = axis_of(Button::Right) - axis_of(Button::Left);
        let digital_y = axis_of(Button::Up) - axis_of(Button::Down);
        InputSnapshot {
            buttons: *buttons,
            stick_x: larger(digital_x, axis(self.x)),
            stick_y: larger(digital_y, axis(self.y)),
            airbrake_left: axis_of(Button::L),
            airbrake_right: axis_of(Button::R),
        }
        .sanitised()
    }
}

pub const FIELDS: [&str; 6] = [
    "world hash",
    "position",
    "velocity",
    "orientation",
    "shield",
    "lap",
];

/// What one tick ended with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub hash: u64,
    pub position: [u32; 3],
    pub velocity: [u32; 3],
    pub orientation: [u32; 4],
    pub shield: u32,
    pub lap: u32,
}

impl State {
    pub fn of(drive: &Drive) -> Self {
        let body = &drive.world.ships[0].physics.body;
        let bits = |v: Vec3| v.to_array().map(f32::to_bits);
        Self {
            hash: drive.hash(),
            position: bits(body.position),
            velocity: bits(body.linear_velocity),
            orientation: body.orientation.to_array().map(f32::to_bits),
            shield: drive.world.ships[0].physics.shield.to_bits(),
            lap: drive.world.race[0].lap,
        }
    }

    /// The fields that differ, by the names of [`FIELDS`].
    pub fn difference(&self, other: &Self) -> Option<&'static str> {
        [
            self.hash == other.hash,
            self.position == other.position,
            self.velocity == other.velocity,
            self.orientation == other.orientation,
            self.shield == other.shield,
            self.lap == other.lap,
        ]
        .iter()
        .zip(FIELDS)
        // The fields before the hash: they say more than "the hash differs".
        .skip(1)
        .find(|(same, _)| !**same)
        .map(|(_, name)| name)
        .or((self.hash != other.hash).then_some(FIELDS[0]))
    }
}

const MAGIC: &[u8; 8] = b"OAGRPLY1";
const RECORD: usize = 4 + 2 + 2 + 8 + 4 * 12;

pub fn write(ticks: &[(Pad, State)]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for (pad, state) in ticks {
        out.extend_from_slice(&pad.held.to_le_bytes());
        out.extend_from_slice(&pad.x.to_le_bytes());
        out.extend_from_slice(&pad.y.to_le_bytes());
        out.extend_from_slice(&state.hash.to_le_bytes());
        for word in state
            .position
            .iter()
            .chain(&state.velocity)
            .chain(&state.orientation)
            .chain([&state.shield, &state.lap])
        {
            out.extend_from_slice(&word.to_le_bytes());
        }
    }
    out
}

pub fn read(data: &[u8]) -> Option<Vec<(Pad, State)>> {
    let body = data.strip_prefix(MAGIC)?;
    let (records, rest) = body.as_chunks::<RECORD>();
    if !rest.is_empty() {
        return None;
    }
    Some(
        records
            .iter()
            .map(|r| {
                let word = |at: usize| u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
                let pad = Pad {
                    held: word(0),
                    x: i16::from_le_bytes([r[4], r[5]]),
                    y: i16::from_le_bytes([r[6], r[7]]),
                };
                let words: [u32; 12] = core::array::from_fn(|i| word(16 + i * 4));
                let state = State {
                    hash: u64::from(word(8)) | u64::from(word(12)) << 32,
                    position: [words[0], words[1], words[2]],
                    velocity: [words[3], words[4], words[5]],
                    orientation: [words[6], words[7], words[8], words[9]],
                    shield: words[10],
                    lap: words[11],
                };
                (pad, state)
            })
            .collect(),
    )
}
