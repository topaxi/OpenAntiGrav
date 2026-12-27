//! Where Wipeout 2048 keeps each weapon's own body model, and what draws with it.
//!
//! **The names and the root are read from 2048's own constructors**
//! (`docs/ghidra/functions/vita-2048-eu-v104/weapon-models.md`): every one
//! formats its entry through `0x8120c3b4`, which picks `Data/Weapons/` for a
//! mode below `0x17` and `Data/Weapons2048/` otherwise. 2048's own events all
//! carry a mode of `0x17` or more, so `Data\Weapons2048` is the root here. Both
//! directories ship the same names with different bytes.
//!
//! **The Cannon's numbers are HD's**, inherited, as Omega's are: only the two
//! textures' entries are read off 2048.
//!
//! **The ribbons are 2048's own** (`weapon-ribbons.md`): `FatEffectManager`'s config
//! blocks, its computed opacity ramp, and the pools 2048's modes take. A mode below
//! `0x17` takes the red pair and two ball heads instead; 2048's own events do not.
//!
//! **Absent** in 2048's own events (`None` below), because the executable builds them only
//! below mode `0x17` (`weapon-models.md`, "The bodies only an HD-lineage mode builds"): the
//! plasma bolt's head and its three shells, the bomb's blast set, the Missile's ball heads and
//! explosion model, and the LeachBeam's ball, which is an effect there instead.
//! See `docs/gameplay/weapon-lineage.md`.

use oag_title::weapon_lights::{Bomb, BombEnvelope, Light, Quake, Timed, WeaponLights};
use oag_title::weapons::{
    BlastStreak, CannonBody, CannonLook, FatLineSpec, HeadOrbit, LeachLaunch, LeachStrip,
    MissileTrail, OpacityRampSource, RocketTrail, WeaponModels,
};

/// 2048's weapon bodies and Cannon look.
pub const WEAPON_MODELS: &oag_title::weapons::WeaponModels = &oag_title::weapons::WeaponModels {
    rocket: Some(r"Data\Weapons2048\hd_Rocket.vex"),
    mine: Some(r"Data\Weapons2048\HD_Mine.vex"),
    bomb: Some(r"Data\Weapons2048\HD_Bomb.vex"),
    // A flash at the craft's `cannon_flash` locator, not a body on the round:
    // [`CANNON_LOOK`] says which.
    cannon: Some(r"Data\Weapons2048\hd_muzzleflash.vex"),
    // The bolt's constructor builds the ring, sphere and halo only below mode `0x17`; 2048's own
    // events raise `WO_PLASMA_LIGHTNING_EXPAND` alone (`weapon-models.md`, "The Plasma's
    // detonation").
    plasma_blast_hd: None,
    // `Missile`'s explosion constructor (`0x811f6e82`) loads `HD_missile_explosion` only below
    // mode `0x17`; 2048's own events keep the streaks and the light and draw no model
    // (`weapon-ribbons.md`, "The mode gates").
    missile_blast_hd: None,
    // Built below mode `0x17` only (`0x811f2e2c`, `weapon-models.md`), and not wired.
    mine_halo: None,
    // `ShipShield_Construct` (`0x81208240`) takes `Data/Weapons2048` for a mode of
    // `0x17` or more (`shield.md`). It authors `ShieldColour` alpha `0`.
    cockpit_shield: Some(r"Data\Weapons2048\vr_shield_cockpit.vex"),
    cannon_look: Some(CANNON_LOOK),
    // `rockettrail_triangle.rcsmodel` names both smoke frames; frame 2 is **inherited
    // from HD**, whose program samples it for all of a race.
    rocket_trail: Some(RocketTrail {
        texture: "Data/RibbonEffects/textures/smoke_trails_frame2_ALPHA.gxt",
        opacity_ramp: OpacityRampSource::Cubed,
    }),
    missile_trail: Some(MISSILE_TRAIL),
    // `leachbeam_triangle.rcsmodel` names these two. The strip's geometry and motion are
    // **inherited from HD**; the alpha's gain is 2048's own program's.
    leach_strip: Some(LeachStrip {
        glow: "Data/RibbonEffects/textures/hd_leechbeam.gxt",
        noise: "Data/RibbonEffects/textures/hd_waketrail_clouds.gxt",
        alpha_gain: Some(8.0),
    }),
    // Only the magstrip effect is read, and it is the `.pob` one: every 2048
    // event carries a CRC-id mode (`>= 0x17`), the side of
    // `GameMode_IsHdLineage` that plays `WO_MAGSTRIP_SPARKS` /
    // `WO_MAGSTRIP_ZONE` and builds no `MagstripWake`
    // (`docs/ghidra/functions/vita-2048-eu-v104/ships-effects.md`).
    magstrip_pob: true,
    // Ships it as `.gxt`; the eboot does not name it, so Pulse's law.
    ghost_static: Some(oag_title::weapons::GhostStatic {
        entry: r"Data\Tex\staticglow.mip",
        origin: oag_title::Origin::InheritedFrom("Wipeout Pulse"),
    }),
    // `cockpit_hit` stays `None`: no `noisematt` string in the decrypted
    // `eboot.elf`, and HD, which 2048's unmeasured rules follow via Omega, has none.
    ..WeaponModels::EMPTY
};

/// The flying Missile's ribbons in 2048's own events: the yellow stub and helix, per
/// head, and the explosion's ten streaks. `FatEffectManager`'s blocks at `0x81521d10`,
/// `0x81521d48` and `0x81521d80`; the pools and the head orbit are read off
/// `Missile.cpp` (`docs/ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md`).
pub const MISSILE_TRAIL: MissileTrail = MissileTrail {
    texture: "Data/Tex/ThickLine_Yellow.gxt",
    stub: FatLineSpec {
        width: [0.5, 0.0],
        lifetime: 0.3,
        u_per_unit: 0.2,
        chains: 1,
        capacity: 50,
        phase_step: 0.0,
        radius: 0.0,
        ramp: false,
    },
    helix: FatLineSpec {
        width: [0.08, 0.3],
        lifetime: 2.8,
        u_per_unit: 0.2,
        chains: 1,
        capacity: 350,
        phase_step: 0.06,
        radius: 0.6,
        ramp: true,
    },
    // The yellow blocks' vectors are white (`weapon-ribbons.md`, "The pool colour").
    colours: [[1.0, 1.0, 1.0]; 2],
    blast_streak: Some(BlastStreak {
        // The pool's own colour (`weapon-ribbons.md`, "The pool colour").
        colour: [1.0, 0.25, 0.1],
        texture: "Data/Tex/ThickLine_bighalo.gxt",
        line: FatLineSpec {
            width: [0.0, 2.0],
            lifetime: 1.2,
            u_per_unit: 0.2,
            chains: 1,
            capacity: 350,
            phase_step: 0.06,
            radius: 0.6,
            ramp: false,
        },
        pool: 20,
        count: 10,
    }),
    head_orbit: Some(HeadOrbit {
        radius: 2.0,
        ramp: 0.5,
        rate: 15.0,
    }),
    // Pool `+0xac`, block `0x81521e28`: widths 0.34 and 0.1, life 0.67, `u` 0.2, one chain
    // of 30 nodes, white. `LeachBeam_Update` pushes it at the ball's place at `f1 = 0.4`
    // while the ball flies (`weapon-ribbons.md`, "The LeachBeam launch element").
    leach_launch: Some(LeachLaunch {
        texture: "Data/Tex/LeachBeam.gxt",
        line: FatLineSpec {
            width: [0.34, 0.1],
            lifetime: 0.67,
            u_per_unit: 0.2,
            chains: 1,
            capacity: 30,
            phase_step: 0.0,
            radius: 0.0,
            ramp: false,
        },
        scale: 0.4,
    }),
};

/// How a Cannon round draws on 2048, over the two textures its `CannonBullet` constructor
/// names. The flash's size, stretch and window are 2048's own
/// (`docs/ghidra/functions/vita-2048-eu-v104/cannon-casings.md`); the bolt is **inherited** from
/// `oag_hd::race::CANNON_LOOK`. Duplicated rather than borrowed: a title package depends on no
/// other.
pub const CANNON_LOOK: CannonLook = CannonLook {
    bolt_texture: r"Data\Weapons2048\Textures\Cannon_bolt.gxt",
    flash_texture: r"Data\Weapons2048\Textures\Cannon_muzzle_flash.gxt",
    bolt_half_width: 0.25,
    bolt_near_fraction: 0.0,
    flash_size_range: (0.25, 1.0),
    // `0x811ddde4`, the gifted arm (`cannon-casings.md`, "The muzzle flash").
    gift_flash_size_range: Some((1.0, 2.0)),
    // Its quads bind `psys_simplegeom`, which halves the colour; unwired until a matched 2048
    // frame fixes the number under this title's square decode, and the depth write is unread
    // (`particle-render.md`, "Which program each particle draw binds").
    quad_rgb_scale: 1.0,
    quad_depth_write: true,
    bolt_u_from_rear: false,
    body: CannonBody::Muzzle {
        stretch_range: (0.7, 1.3),
    },
};

/// The vertex lights 2048's weapons raise in its own events
/// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-lights.md`).
pub const WEAPON_LIGHTS: &WeaponLights = &WeaponLights {
    rocket_flight: light([7.0, 5.0, 1.0], 28.0),
    rocket_wall: timed([50.0, 20.0, 5.0], 60.0, 0.4),
    rocket_walls: 3,
    rocket_craft: light([7.0, 5.0, 1.0], 100.0),
    missile_head: light([4.0, 0.8, 0.1], 30.0),
    missile_blast: timed([50.0, 20.0, 5.0], 80.0, 0.5),
    plasma_launch: light([2.2, 1.6, 2.2], 24.0),
    plasma_ball: light([0.6, 0.3, 0.6], 15.0),
    plasma_blast: timed([2.0, 6.0, 20.0], 100.0, 1.3),
    cannon_round: light([0.3, 0.3, 0.2], 10.0),
    cannon_muzzle: light([2.0, 2.0, 0.4], 5.0),
    muzzle_ahead: 0.5,
    leach_beam: light([0.21, 0.3, 1.0], 15.0),
    shield: light([2.0, 9.0, 10.0], 5.0),
    shield_lift: 2.0,
    quake: Quake {
        high: light([30.0, 6.0, 0.1], 100.0),
        lift: 10.0,
        trailing: light([700.0, 50.0, 0.0], 23.0),
        back: 30.0,
    },
    bomb: Bomb {
        near: light([500.0, 100.0, 50.0], 40.0),
        green_rise: 100.0,
        far: light([20.0, 5.0, 0.5], 100.0),
        envelope: BombEnvelope::Squared { seconds: 1.5 },
    },
};

const fn light(colour: [f32; 3], range: f32) -> Light {
    Light { colour, range }
}

const fn timed(colour: [f32; 3], range: f32, seconds: f32) -> Timed {
    Timed {
        light: light(colour, range),
        seconds,
    }
}
