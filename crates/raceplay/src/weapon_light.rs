//! Wipeout HD's weapon point lights: the same `SpuLight_AddCandidate`
//! (`0x0040d990`, reached through the `0x006778c8` thunk) the engines submit
//! to, fed by the weapons' own draw functions.
//!
//! # The call
//!
//! `0x006778c8(v2 = position, v3 = colour, f1 = D, f2 = w)`: the candidate
//! store writes `f2` to the record's quad-1 `w` (the falloff exponent) and
//! `f1` to quad-2 `w` (the range), the colour vector's lanes to `r, g, b`
//! (`0x0040da38`-`0x0040dab0`, read in full). There is no light slot. The SPU
//! sums `max(0, 1 - |d| / D)^w * max(0, N.L) * colour` per vertex, which is
//! `oag_mesh_render::mesh_render::SpuLights` and `spu_light_sum`; the weapons only
//! add records to that list.
//!
//! # The Missile explosion (`0x00155420`, vtable slot 5; confidence 85)
//!
//! With `f = +0x17c = (1 - p)^2` over the entry's 1.0 s age `p`:
//!
//! ```text
//! position = row 3 of the matrix at this + 0xf0 + viewport * 0x40
//! D        = f * 150.0        (0x008ab258)
//! w        = f * 7.0 + 1.5    (0x008ab25c, 0x008ab260)
//! colour   = (500, 200, 50)   (0x43fa0000, 0x43480000, 0x42480000; seeded once)
//! ```
//!
//! # The Rocket (`0x00123de8`, its draw; read live)
//!
//! One light per rocket per frame while it is drawn: `D = 50.0`
//! (`0x008aa124`), `w = 1.0` (`0x008aa128`), colour `(7, 5, 1)` (seeded once
//! from `0x40e00000`, `0x40a00000`, `0x3f800000`), position the lanes of the
//! rocket's own row at `this + 0x90`. **Read live (RPCS3, Talon's Junction,
//! one volley)**: while rockets flew, the visible buffer held the player's
//! engine light `(4, 10, 40)` and three `(7, 5, 1)` records of `D = 50`,
//! `w = 1` at the three rockets' positions, which then ran off down the
//! track; a scratch file, not kept.
//!
//! **Not this**: `Rocket_Update`'s own `0x006778c8` call at `0x001246cc`
//! (`D = 100`, colour `(14, 10, 2)`, where `r15 = 2.0` from `lis r15, 0x4000`
//! at `0x00124540`). It sits in the block that allocates a `0x180`-byte object
//! after the `0x0007be58` trace. Six snapshots across the first second of
//! flight held no `D = 100` record, but polling the candidate list live
//! (`hd-blast-fill`, two volleys) finds it: one to three frames, three times a
//! shot from about 0.9 s, 12 to 25 units beside a flying rocket's path (one
//! boot), so it is a contact-style flash, not a launch light and not a steady flight light. It is
//! left unwired: what `0x0007be58` traces, and why every half second, is
//! unread.
//!
//! # The Bomb blast (`0x001512f8`, its draw; confidence 75)
//!
//! Two lights at the blast's centre three units up its axis, both
//! `w = 7 (1 - x) + 1.5` with `x` the blast's `+0x2dc`, and a scale `s` that
//! is the tunables table's `[1]` (`0x008c1aa4 + 4`, written by the update's
//! last phase):
//!
//! ```text
//! light 1: colour (500, 100 + 100 x, 50), D = 40 s
//! light 2: colour (20, 5, 0.5),           D = 100 s
//! ```
//!
//! `x` and `s` are not closed-form in the disassembly (three writers and a
//! `powf`), so they are **read off the original's own update run in the
//! emulator** (a throwaway script, not kept, stepping `0x001503d8` at
//! 60 Hz and calling `0x001512f8`; a throwaway script, not kept),
//! which every sample below reproduces to four digits:
//!
//! | age (s) | `x` | `s` |
//! | --- | --- | --- |
//! | 0 - 0.1 | 1 | 1 |
//! | 0.1 - 0.8 | `1 - (t - 0.1) / 0.7` | 1 |
//! | 0.8 - 1.5 | `((t - 0.8) / 0.7)^0.25` | 1 |
//! | 1.5 - 2.0 | `(1 - (t - 1.5) / 0.5)^2` | `x` |
//! | 2.0 - 3.0 | 0 | 0 |
//!
//! The four breakpoints and the `0.25` exponent (`0x008ab168`)
//! are the emulated run's; the closed forms are fitted to its samples.
//!
//! # Titles with their own table
//!
//! 2048 and Omega answer [`oag_title::Title::weapon_lights`], and their records come from
//! [`table`], not from the laws above.
//!
//! # What is chosen, not measured
//!
//! - **The Rocket's position** is the projectile's own position; the original
//!   reads the row at `+0x90` of the rocket's object, which this engine's
//!   `Projectile::position` stands in for.
//! - **No cap or compaction.** The original keeps eight visible records;
//!   `SpuLights` passes every record to the vertex stage.
//! - **One viewport.** The original calls once per viewport that sees the
//!   object.

use oag_core::math::Vec3;
use oag_mesh_render::mesh_render::SpuLight;
use oag_tables::weapons::Weapon;

use super::Race;
use super::missile_blast::LIFETIME_SECONDS;

const MISSILE_COLOUR: [f32; 3] = [500.0, 200.0, 50.0];
const MISSILE_RANGE: f32 = 150.0;
const MISSILE_EXPONENT_SLOPE: f32 = 7.0;
const MISSILE_EXPONENT_BASE: f32 = 1.5;

const ROCKET_COLOUR: [f32; 3] = [7.0, 5.0, 1.0];
const ROCKET_RANGE: f32 = 50.0;
const ROCKET_EXPONENT: f32 = 1.0;

const BOMB_LIGHT_ONE: [f32; 3] = [500.0, 100.0, 50.0];
const BOMB_LIGHT_TWO: [f32; 3] = [20.0, 5.0, 0.5];
const BOMB_RANGE_ONE: f32 = 40.0;
const BOMB_RANGE_TWO: f32 = 100.0;
const BOMB_UP: f32 = 3.0;
/// When [`bomb_envelope`] has nothing left.
const BOMB_HD_SECONDS: f32 = 2.0;

/// The Detonator cannon's muzzle light: `(0, 30, 40)` (the colour table at `0x00993f80`), range
/// `2.7` (`0x008c1884`), exponent `1.0` (`0x008aa080`), read statically and live (two boots).
const DETONATOR_FLASH_COLOUR: [f32; 3] = [0.0, 30.0, 40.0];
const DETONATOR_FLASH_RANGE: f32 = 2.7;
/// The light a Detonator round carries in flight: `(0, 0.003, 0.03)` (`0x00993fa0`), range `70`
/// (`0x008c188c`), exponent `1.0` (`0x008c1890`).
const DETONATOR_BOLT_COLOUR: [f32; 3] = [0.0, 0.003, 0.03];
const DETONATOR_BOLT_RANGE: f32 = 70.0;
const DETONATOR_EXPONENT: f32 = 1.0;
/// The light on the Detonator EMP's wave: `EMP_DrawLights` (`0x0013b300`) submits the `vec4` at
/// `0x00994490`, read `(0, 5, 10)` live on RPCS3, range `50` and exponent `1` (`0x008c1a50`,
/// `0x008c1a54`), at the wave's centre (`detonator-emp.md`, "What HD draws for a fired EMP").
const DETONATOR_EMP_COLOUR: [f32; 3] = [0.0, 5.0, 10.0];
const DETONATOR_EMP_RANGE: f32 = 50.0;

fn record(position: Vec3, colour: [f32; 3], range: f32, exponent: f32) -> SpuLight {
    SpuLight {
        position: [position.x, position.y, position.z, exponent],
        colour: [colour[0], colour[1], colour[2], range],
    }
}

/// The Missile explosion's light at age `age` seconds, or `None` once the
/// entry is spent.
pub(crate) fn missile_record(position: Vec3, age: f32) -> Option<SpuLight> {
    let p = age / LIFETIME_SECONDS;
    if !(0.0..1.0).contains(&p) {
        return None;
    }
    let f = (1.0 - p) * (1.0 - p);
    Some(record(
        position,
        MISSILE_COLOUR,
        f * MISSILE_RANGE,
        f * MISSILE_EXPONENT_SLOPE + MISSILE_EXPONENT_BASE,
    ))
}

/// The Bomb blast's `(x, s)` at `age` seconds; see the module doc's table.
pub(crate) fn bomb_envelope(age: f32) -> (f32, f32) {
    if age < 0.1 {
        (1.0, 1.0)
    } else if age < 0.8 {
        (1.0 - (age - 0.1) / 0.7, 1.0)
    } else if age < 1.5 {
        (((age - 0.8) / 0.7).powf(0.25), 1.0)
    } else if age < 2.0 {
        let x = (1.0 - (age - 1.5) / 0.5).powi(2);
        (x, x)
    } else {
        (0.0, 0.0)
    }
}

/// The Bomb blast's two lights at `age`.
pub(crate) fn bomb_records(position: Vec3, up: Vec3, age: f32) -> [SpuLight; 2] {
    let (x, s) = bomb_envelope(age);
    let at = position + up * BOMB_UP;
    let w = 7.0 * (1.0 - x) + 1.5;
    let one = [
        BOMB_LIGHT_ONE[0],
        BOMB_LIGHT_ONE[1] + 100.0 * x,
        BOMB_LIGHT_ONE[2],
    ];
    [
        record(at, one, BOMB_RANGE_ONE * s, w),
        record(at, BOMB_LIGHT_TWO, BOMB_RANGE_TWO * s, w),
    ]
}

/// The light at a Detonator cannon's muzzle, for each round younger than the flash window.
pub(crate) fn detonator_flash_record(position: Vec3) -> SpuLight {
    record(
        position,
        DETONATOR_FLASH_COLOUR,
        DETONATOR_FLASH_RANGE,
        DETONATOR_EXPONENT,
    )
}

/// The light on a Detonator round in flight.
pub(crate) fn detonator_bolt_record(position: Vec3) -> SpuLight {
    record(
        position,
        DETONATOR_BOLT_COLOUR,
        DETONATOR_BOLT_RANGE,
        DETONATOR_EXPONENT,
    )
}

/// The light on the Detonator EMP's wave.
pub(crate) fn detonator_emp_record(position: Vec3) -> SpuLight {
    record(
        position,
        DETONATOR_EMP_COLOUR,
        DETONATOR_EMP_RANGE,
        DETONATOR_EXPONENT,
    )
}

/// The light `Plasma_Launch` submits once (`0x0011fae8`), at the bolt: colour `(2.2, 1.6,
/// 2.2)`, range `24`, exponent `1` (`plasma.md`, "The effects and their triggers").
pub(crate) fn plasma_launch_record(position: Vec3) -> SpuLight {
    record(position, [2.2, 1.6, 2.2], 24.0, 1.0)
}

/// The light a Plasma's ball carries on every drawn frame, charging and flying (`0x001216cc`):
/// colour `(0.6, 0.3, 0.6)`, range `15`, exponent `1` (`plasma.md`, "A third light rides the
/// bolt").
pub(crate) fn plasma_ball_record(position: Vec3) -> SpuLight {
    record(position, [0.6, 0.3, 0.6], 15.0, 1.0)
}

/// The light every laid Mine carries on every tick of its life (`0x001401f8`): colour
/// `(2, 2, 0.4)`, range `10`, exponent `1`
/// (`docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md`, "The light").
pub(crate) fn mine_record(position: Vec3) -> SpuLight {
    record(position, [2.0, 2.0, 0.4], 10.0, 1.0)
}

/// A flying Rocket's light.
pub(crate) fn rocket_record(position: Vec3) -> SpuLight {
    record(position, ROCKET_COLOUR, ROCKET_RANGE, ROCKET_EXPONENT)
}

impl Race {
    /// Switches the weapons' point lights on or off; a verification aid
    /// (`--no-weapon-lights`). On by default.
    pub fn set_weapon_lights(&mut self, on: bool) {
        self.view.hd_weapon_lights = on;
    }

    /// Every SPU vertex light the **track** takes this frame: the engines',
    /// then the weapons'. Empty where no authored trail is drawn and on a circuit that
    /// switches the lights off.
    #[must_use]
    pub fn hd_spu_lights(&self) -> Vec<SpuLight> {
        self.spu_lights_with(self.hd_engine_lights())
    }

    /// Every SPU vertex light the **craft** takes: the engines' whatever the
    /// circuit's switch says (`hd_craft_engine_lights`), then the weapons',
    /// which the switch still gates.
    #[must_use]
    pub fn hd_craft_spu_lights(&self) -> Vec<SpuLight> {
        self.spu_lights_with(self.hd_craft_engine_lights())
    }

    fn spu_lights_with(&self, mut lights: Vec<SpuLight>) -> Vec<SpuLight> {
        if !self.weapon_lights_on() {
            return lights;
        }
        lights.extend(match self.view.weapon_lights {
            Some(table) => self.table_weapon_lights(table),
            None => self.hd_weapon_lights(),
        });
        lights
    }

    /// Whether any weapon light reaches the frame.
    fn weapon_lights_on(&self) -> bool {
        self.view.hd_trail_active && self.view.spu_vertex_lights && self.view.hd_weapon_lights
    }

    fn hd_weapon_lights(&self) -> Vec<SpuLight> {
        let missiles = self.hd_missile_blast_lights();
        let rockets = self
            .core
            .sim
            .world
            .projectiles
            .slots
            .iter()
            .enumerate()
            .filter(|(_, projectile)| projectile.kind == Some(Weapon::Rocket))
            .map(|(slot, projectile)| {
                rocket_record(self.projectile_position_between(slot, projectile))
            });
        let slots = self.core.sim.world.projectiles.slots.iter().enumerate();
        let balls = slots
            .filter(|(_, projectile)| projectile.kind == Some(Weapon::Plasma))
            .map(|(slot, projectile)| plasma_ball_record(self.plasma_ball_at(slot, projectile)));
        let slots = self.core.sim.world.projectiles.slots.iter();
        let mines = slots
            .filter(|projectile| projectile.kind == Some(Weapon::Mine))
            .map(|projectile| mine_record(projectile.position));
        let bombs = self
            .view
            .hd_bomb_blasts
            .iter()
            .flatten()
            .flat_map(|blast| bomb_records(blast.position, blast.up, blast.age));
        let launches = self
            .view
            .plasma_launch
            .left_at
            .iter()
            .map(|&at| plasma_launch_record(at));
        missiles
            .chain(rockets)
            .chain(balls)
            .chain(mines)
            .chain(bombs)
            .chain(launches)
            .collect()
    }
}

pub(crate) mod table;

#[cfg(test)]
mod tests;
