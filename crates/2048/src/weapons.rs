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
//! **Held back** (`None` below): the plasma bolt's head and the bomb's blast set,
//! which build and then draw the wrong picture because their rim-glow programs are
//! recognised on PS3 code only. **Absent** in 2048's own events: the Missile's ball
//! heads, the LeachBeam's ball and the Missile explosion's model, which the executable
//! builds only below mode `0x17`.
//! See `docs/gameplay/weapon-lineage.md`.

use oag_title::weapons::{
    BlastStreak, CannonBody, CannonLook, FatLineSpec, HdPlasmaBlast, HeadOrbit, LeachLaunch,
    LeachStrip, MissileTrail, OpacityRampSource, RocketTrail, WeaponModels,
};

/// 2048's weapon bodies and Cannon look.
pub const WEAPON_MODELS: &oag_title::weapons::WeaponModels = &oag_title::weapons::WeaponModels {
    rocket: Some(r"Data\Weapons2048\hd_Rocket.vex"),
    mine: Some(r"Data\Weapons2048\HD_Mine.vex"),
    bomb: Some(r"Data\Weapons2048\HD_Bomb.vex"),
    // A flash at the craft's `cannon_flash` locator, not a body on the round:
    // [`CANNON_LOOK`] says which.
    cannon: Some(r"Data\Weapons2048\hd_muzzleflash.vex"),
    plasma_blast_hd: Some(HdPlasmaBlast {
        ring: r"Data\Weapons2048\HD_plasma_ring.vex",
        sphere: r"Data\Weapons2048\HD_plasma_sphere.vex",
        halo: r"Data\Weapons2048\HD_plasma_halo.vex",
    }),
    // `Missile`'s explosion constructor (`0x811f6e82`) loads `HD_missile_explosion` only below
    // mode `0x17`; 2048's own events keep the streaks and the light and draw no model
    // (`weapon-ribbons.md`, "The mode gates").
    missile_blast_hd: None,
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

/// How a Cannon round draws on 2048: HD's law, **inherited**, over the two
/// textures 2048's `CannonBullet` constructor names. See
/// `oag_hd::race::CANNON_LOOK` for what each number is. Duplicated rather than
/// borrowed: a title package depends on no other.
pub const CANNON_LOOK: CannonLook = CannonLook {
    bolt_texture: r"Data\Weapons2048\Textures\Cannon_bolt.gxt",
    flash_texture: r"Data\Weapons2048\Textures\Cannon_muzzle_flash.gxt",
    bolt_half_width: 0.25,
    bolt_near_fraction: 0.0,
    flash_size_range: (0.25, 1.0),
    body: CannonBody::Muzzle {
        stretch_range: (0.7, 1.3),
    },
};
