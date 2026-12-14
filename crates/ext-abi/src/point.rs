//! The commands a mod weapon that flies and strikes on its own needs: `fire-mod-effect-at`
//! draws the sending mod's effect at a world point, `blast-push` posts a weapon blast's push
//! on a craft, `stun` adds to its collision stun. The flight itself is the guest's, in its
//! state blob (`docs/architecture/wasm-extensions/world-point.md`).

use crate::hud::pool_string;
use crate::{Command, Malformed, ModName, Slot};

/// A world point travels in steps of this many units: an eighth.
pub const POINT_STEP: f32 = 0.125;
/// Bits per coordinate of a packed point, two's complement.
const POINT_BITS: u32 = 21;
const POINT_MASK: u64 = (1 << POINT_BITS) - 1;
/// The largest coordinate a point may have either way, units: `(2^20 - 1) / 8`.
pub const MAX_POINT_COORD: f32 = ((1 << (POINT_BITS - 1)) - 1) as f32 * POINT_STEP;

/// `fire-mod-effect-at` commands one module may send a tick; its next is a fault. Chosen:
/// three full volleys of fifteen, one effect a rocket.
pub const MAX_POINT_EFFECTS_PER_TICK: usize = 48;

/// A `blast-push` radius travels in sixteenths of a unit in the `u16` argument.
pub const BLAST_RADIUS_STEP: f32 = 1.0 / 16.0;
/// The largest `blast-push` radius, units. Chosen: what the argument holds.
pub const MAX_BLAST_RADIUS: f32 = u16::MAX as f32 * BLAST_RADIUS_STEP;
/// The largest `blast-push` power. Chosen.
pub const MAX_BLAST_POWER: f32 = 4096.0;
/// The most collision stun one `stun` adds, seconds. Chosen.
pub const MAX_STUN_SECONDS: f32 = 2.0;

/// A point in the world, held as whole [`POINT_STEP`]s so it fits a record beside a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorldPoint {
    steps: [i32; 3],
}

/// `value` rounded to the nearest whole step, halves away from zero: integer arithmetic on
/// every machine (`f32::round` is not in `core`).
fn steps(value: f32) -> i32 {
    let scaled = value / POINT_STEP;
    if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    }
}

impl WorldPoint {
    /// The point nearest `at`, or `None` for a coordinate that is not finite or past
    /// [`MAX_POINT_COORD`].
    #[must_use]
    pub fn new(at: [f32; 3]) -> Option<Self> {
        if at
            .iter()
            .any(|c| !c.is_finite() || c.abs() > MAX_POINT_COORD)
        {
            return None;
        }
        Some(Self {
            steps: at.map(steps),
        })
    }

    /// Its coordinates, units.
    #[must_use]
    pub fn to_array(self) -> [f32; 3] {
        self.steps.map(|s| s as f32 * POINT_STEP)
    }

    /// The three coordinates in the low 63 bits, x lowest.
    const fn pack(self) -> u64 {
        let [x, y, z] = self.steps;
        (x as u64 & POINT_MASK)
            | (y as u64 & POINT_MASK) << POINT_BITS
            | (z as u64 & POINT_MASK) << (2 * POINT_BITS)
    }

    /// The point packed in `bits`; `None` with the top bit set.
    fn unpack(bits: u64) -> Option<Self> {
        if bits >> (3 * POINT_BITS) != 0 {
            return None;
        }
        let at = |shift: u32| {
            let raw = ((bits >> shift) & POINT_MASK) as u32;
            // Sign-extend the 21 bits.
            ((raw << (32 - POINT_BITS)) as i32) >> (32 - POINT_BITS)
        };
        Some(Self {
            steps: [at(0), at(POINT_BITS), at(2 * POINT_BITS)],
        })
    }
}

/// Where a `blast-push` goes off, from the struck craft's position: three signed bytes, each
/// a 127th of the blast's radius along the world's x, y and z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlastFrom(pub [i8; 3]);

impl BlastFrom {
    /// The offset nearest `offset` (world units from the craft's position) for a blast of
    /// `radius`, each byte saturating; `None` for a radius not above zero or an offset that
    /// is not finite.
    #[must_use]
    pub fn new(offset: [f32; 3], radius: f32) -> Option<Self> {
        if radius.is_nan() || radius <= 0.0 || offset.iter().any(|c| !c.is_finite()) {
            return None;
        }
        Some(Self(offset.map(|c| {
            let scaled = c / radius * 127.0;
            let scaled = scaled.clamp(-127.0, 127.0);
            if scaled >= 0.0 {
                (scaled + 0.5) as i8
            } else {
                (scaled - 0.5) as i8
            }
        })))
    }

    /// The offset in world units for a blast of `radius`.
    #[must_use]
    pub fn offset(self, radius: f32) -> [f32; 3] {
        self.0.map(|b| f32::from(b) / 127.0 * radius)
    }

    const fn word(self) -> u32 {
        let [x, y, z] = self.0;
        x as u8 as u32 | (y as u8 as u32) << 8 | (z as u8 as u32) << 16
    }

    const fn of(word: u32) -> Option<Self> {
        if word >> 24 != 0 {
            return None;
        }
        let [x, y, z, _] = word.to_le_bytes();
        Some(Self([x as i8, y as i8, z as i8]))
    }
}

/// `(arg, value, word)` of one of this module's commands.
pub(crate) fn encode(command: &Command, pool_at: u16) -> Option<(u16, u32, u32)> {
    Some(match *command {
        Command::FireModEffectAt { at, .. } => {
            let bits = at.pack();
            (pool_at, bits as u32, (bits >> 32) as u32)
        }
        Command::BlastPush {
            from,
            radius,
            power,
            ..
        } => (
            (radius / BLAST_RADIUS_STEP + 0.5) as u16,
            power.to_bits(),
            from.word(),
        ),
        Command::Stun { seconds, .. } => (0, seconds.to_bits(), 0),
        _ => return None,
    })
}

/// The command of one of this module's kinds, every check that needs no observation done:
/// a point with its top bit clear, a radius of at least one step, a power in
/// `(0, MAX_BLAST_POWER]`, an offset with its top byte clear, seconds in
/// `(0, MAX_STUN_SECONDS]`.
pub(crate) fn decode(
    kind: crate::CommandKind,
    slot: Slot,
    (arg, value, word): (u16, f32, u32),
    pool: &[u8],
) -> Result<Command, Malformed> {
    let bad = Malformed::Point {
        kind: kind.code(),
        arg,
        value,
        word,
    };
    match kind {
        crate::CommandKind::FireModEffectAt => {
            let at = WorldPoint::unpack(u64::from(value.to_bits()) | u64::from(word) << 32)
                .ok_or(bad)?;
            Ok(Command::FireModEffectAt {
                slot,
                effect: ModName::from_string(pool_string(pool, arg).ok_or(Malformed::Pool(arg))?),
                at,
            })
        }
        crate::CommandKind::BlastPush => {
            let from = BlastFrom::of(word).ok_or(bad)?;
            if arg == 0 || !(value > 0.0 && value <= MAX_BLAST_POWER) {
                return Err(bad);
            }
            Ok(Command::BlastPush {
                slot,
                from,
                radius: f32::from(arg) * BLAST_RADIUS_STEP,
                power: value,
            })
        }
        _ => {
            if !(value > 0.0 && value <= MAX_STUN_SECONDS) {
                return Err(bad);
            }
            Ok(Command::Stun {
                slot,
                seconds: value,
            })
        }
    }
}

/// One of each of this module's commands, for the layout fold and the pins.
#[cfg(test)]
pub(crate) fn samples() -> [Command; 3] {
    let slot = |index| Slot::new(index).unwrap();
    [
        Command::FireModEffectAt {
            slot: slot(2),
            effect: ModName::new("rocket").unwrap(),
            at: WorldPoint::new([-1520.375, 12.5, 98_304.0]).unwrap(),
        },
        Command::BlastPush {
            slot: slot(5),
            from: BlastFrom([-64, 0, 127]),
            radius: 37.5,
            power: 300.0,
        },
        Command::Stun {
            slot: slot(15),
            seconds: 0.7,
        },
    ]
}

/// The constants and the samples' bytes, for the layout fold.
#[cfg(test)]
pub(crate) fn layout_words() -> impl Iterator<Item = u32> {
    [
        POINT_STEP.to_bits(),
        POINT_BITS,
        MAX_POINT_COORD.to_bits(),
        MAX_POINT_EFFECTS_PER_TICK as u32,
        BLAST_RADIUS_STEP.to_bits(),
        MAX_BLAST_RADIUS.to_bits(),
        MAX_BLAST_POWER.to_bits(),
        MAX_STUN_SECONDS.to_bits(),
    ]
    .into_iter()
    .chain(
        samples()
            .into_iter()
            .flat_map(|c| c.encode_pooled(0))
            .map(u32::from),
    )
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::{COMMAND_LEN, CommandKind};

    fn round_trip(command: &Command) -> Result<Command, Malformed> {
        let mut pool = std::vec::Vec::new();
        if let Some(name) = command.pooled_name() {
            pool.push(name.len() as u8);
            pool.extend_from_slice(name.as_bytes());
        }
        Command::decode_in(&command.encode_pooled(0), &pool)
    }

    fn hex(bytes: &[u8]) -> std::string::String {
        bytes.iter().map(|b| std::format!("{b:02x}")).collect()
    }

    #[test]
    fn each_command_reads_back_as_written_and_keeps_its_bytes() {
        let pins = [
            "270200007dd09f0c00000030",
            "2805580200009643c0007f00",
            "290f00003333333f00000000",
        ];
        for (command, pin) in samples().iter().zip(pins) {
            assert_eq!(round_trip(command), Ok(*command));
            assert_eq!(hex(&command.encode_pooled(0)), pin, "{command:?}");
        }
        assert_eq!(CommandKind::FireModEffectAt.code(), 39);
        assert_eq!(CommandKind::BlastPush.code(), 40);
        assert_eq!(CommandKind::Stun.code(), 41);
    }

    #[test]
    fn a_point_keeps_eighths_and_its_sign_and_refuses_past_its_range() {
        for at in [
            [0.0, -0.125, 0.125],
            [MAX_POINT_COORD, -MAX_POINT_COORD, 4095.875],
            [-1.0e5, 2.0e-3, 77.0625],
        ] {
            let point = WorldPoint::new(at).unwrap();
            assert_eq!(WorldPoint::unpack(point.pack()), Some(point));
            for (got, want) in point.to_array().iter().zip(at) {
                assert!((got - want).abs() <= POINT_STEP / 2.0, "{at:?}");
            }
        }
        assert_eq!(WorldPoint::new([MAX_POINT_COORD + 1.0, 0.0, 0.0]), None);
        assert_eq!(WorldPoint::new([0.0, f32::NAN, 0.0]), None);
        assert_eq!(WorldPoint::unpack(1 << 63), None);
    }

    #[test]
    fn each_command_out_of_its_ranges_is_malformed() {
        let slot = Slot::new(1).unwrap();
        let record = |kind: CommandKind, arg: u16, value: f32, word: u32| {
            let mut record = [0; COMMAND_LEN];
            record[0] = kind.code();
            record[1] = 1;
            record[2..4].copy_from_slice(&arg.to_le_bytes());
            record[4..8].copy_from_slice(&value.to_bits().to_le_bytes());
            record[8..12].copy_from_slice(&word.to_le_bytes());
            record
        };
        let bad = [
            record(CommandKind::FireModEffectAt, 0, 0.0, 1 << 31),
            record(CommandKind::BlastPush, 0, 10.0, 0),
            record(CommandKind::BlastPush, 16, 0.0, 0),
            record(CommandKind::BlastPush, 16, MAX_BLAST_POWER * 2.0, 0),
            record(CommandKind::BlastPush, 16, f32::NAN, 0),
            record(CommandKind::BlastPush, 16, 10.0, 1 << 24),
            record(CommandKind::Stun, 0, 0.0, 0),
            record(CommandKind::Stun, 0, -1.0, 0),
            record(CommandKind::Stun, 0, MAX_STUN_SECONDS + 0.5, 0),
            record(CommandKind::Stun, 0, f32::INFINITY, 0),
        ];
        for record in bad {
            assert!(
                matches!(
                    Command::decode_in(&record, &[3, b'f', b'o', b'o']),
                    Err(Malformed::Point { .. })
                ),
                "{record:?}"
            );
        }
        assert_eq!(
            Command::decode_in(&record(CommandKind::Stun, 0, MAX_STUN_SECONDS, 0), &[]),
            Ok(Command::Stun {
                slot,
                seconds: MAX_STUN_SECONDS
            })
        );
    }

    #[test]
    fn a_blast_offset_is_a_share_of_its_radius() {
        let from = BlastFrom::new([-20.0, 0.0, 400.0], 40.0).unwrap();
        assert_eq!(from, BlastFrom([-64, 0, 127]));
        assert_eq!(from.offset(40.0)[0], -64.0 / 127.0 * 40.0);
        assert_eq!(BlastFrom::new([0.0; 3], 0.0), None);
    }
}
