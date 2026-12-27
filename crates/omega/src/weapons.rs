//! Where Wipeout: Omega Collection keeps each weapon's own body model, and what
//! its ribbon effects draw with.
//!
//! **Inherited from Wipeout HD, played from Omega's own archives.** `data00`
//! ships HD's `Data/weapons/HD_*.vex` set - each name with its PS4 `.rcsmodel`
//! beside it - and the executable's own ribbon-model table
//! (`rockettrail_triangle`, `waketrail_triangle`, `leachbeam_triangle`,
//! `RocketTrail_Shadow_triangle`, `0x018332bc`..`0x018332f7`) is HD's, in HD's
//! order. What is *not* Omega's own measurement is every law that draws them:
//! the placement, the cull rule and the cannon's look are HD's, read off HD's
//! executable, and no PS4 capture has confirmed any of them.
//!
//! **Which root a race reads is decided by its mode, not its circuit.**
//! `Rocket_Construct` (`0x01368610`) formats `Data/Weapons/%s` when
//! `DAT_01f999e4 < 0x17` and `Data/Weapons2048/%s` otherwise
//! (`docs/ghidra/functions/ps4-omega-eu/weapons.md`). Every mode this project
//! launches on Omega is an HD-lineage one, below `0x17`
//! (`crate::race::ORIGINAL_DRIVER`), so the `Data\Weapons` root is right for
//! every race there is, a 2048-era circuit included. `Data/Weapons2048` ships
//! the same names with re-cooked bytes (`hd_bomb_residue.rcsmodel` is 55,957
//! bytes in `Data/weapons` and 97,625 in `Data/weapons2048`) and would be the
//! root of a 2048-lineage mode, which nothing here launches; a title that
//! launched one would need a per-mode root, not a second table.
//!
//! **The bodies only an HD-lineage mode builds**: the Plasma bolt's head
//! (`0x0138fca0`), the Bomb's blast set and laid halo (`0x01388130`), the
//! Missile's two ball heads (`0x0137bb70`) and the LeachBeam's ball
//! (`0x0136d190`) all test `DAT_0201280c < 0x17` first, the side
//! every race here is on. Each draws by its own GCN program
//! (`oag_mesh::mesh::rcs::psp2`'s `weapon_glow`), and the blast runs HD's
//! timeline, which Omega's update (`0x01385830`) repeats term for term.
//! See `docs/ghidra/functions/ps4-omega-eu/weapons.md`.

use oag_title::weapon_lights::{Bomb, BombEnvelope, Light, Quake, Timed, WeaponLights};
use oag_title::weapons::{
    BlastStreak, CannonBody, CannonLook, FatLineSpec, HdBombBlast, HdPlasmaBlast, LeachStrip,
    MagstripWake, MissileTrail, OpacityRampSource, RocketTrail, WeaponModels,
};

/// Omega's weapon bodies and ribbon textures.
pub const WEAPON_MODELS: &oag_title::weapons::WeaponModels = &oag_title::weapons::WeaponModels {
    rocket: Some(r"Data\Weapons\hd_Rocket.vex"),
    mine: Some(r"Data\Weapons\HD_Mine.vex"),
    bomb: Some(r"Data\Weapons\HD_Bomb.vex"),
    // A flash at the craft's `cannon_flash` locator, not a body on the round:
    // [`CANNON_LOOK`] says which.
    cannon: Some(r"Data\Weapons\hd_muzzleflash.vex"),
    plasma_ball: Some(r"Data\Weapons\HD_plasma_ball.vex"),
    plasma_blast_hd: Some(HdPlasmaBlast {
        ring: r"Data\Weapons\HD_plasma_ring.vex",
        sphere: r"Data\Weapons\HD_plasma_sphere.vex",
        halo: r"Data\Weapons\HD_plasma_halo.vex",
    }),
    bomb_blast_hd: Some(HdBombBlast {
        sphere: r"Data\Weapons\HD_bomb_sphere.vex",
        sphere_white: r"Data\Weapons\HD_bomb_sphere_white.vex",
        bloom_ring: r"Data\Weapons\hd_bomb_sphere_bloomring.vex",
        shockwaves: r"Data\Weapons\hd_bomb_shockwaves.vex",
        halo: r"Data\Weapons\HD_bomb_halo.vex",
    }),
    // The one body whose constructor names `Data/Weapons2048/%s` alone: `Data/Weapons` holds its rays
    // and rings without the sphere and the bloom disc (`docs/ghidra/functions/ps4-omega-eu/
    // weapons.md`, "The Missile explosion's folder").
    missile_blast_hd: Some(r"Data\Weapons2048\HD_missile_explosion.vex"),
    // Ships; not wired (`docs/ghidra/functions/ps3-hdfury-eu/mine-halo.md`, "2048 and Omega").
    mine_halo: None,
    missile_head: Some(r"Data\Weapons\HD_missile_ball_bloomring.vex"),
    // **The executable's own literals** (`0x01837096`, `0x018370b7`): `data/Tex/
    // HD_electric_arc_8x8.gnf` and `data/Tex/HD_ElectricArc_Contact.gnf`, the
    // pair HD's `MagstripWake_Construct` names as `.gtf`. Built only under an
    // HD-lineage mode (`ships-effects.md`, "One effect or two").
    magstrip_wake: Some(MagstripWake {
        atlas: r"Data\Tex\HD_electric_arc_8x8.gnf",
        contact: r"Data\Tex\HD_ElectricArc_Contact.gnf",
    }),
    // Omega's executable builds HD's ribbon family with its own configs and ramp
    // (`docs/ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md`, "Omega").
    // Frame 2 of the Rocket's smoke is HD's choice, inherited.
    rocket_trail: Some(RocketTrail {
        texture: "Data/RibbonEffects/textures/smoke_trails_frame2_ALPHA.gnf",
        opacity_ramp: OpacityRampSource::Cubed,
    }),
    missile_trail: Some(MISSILE_TRAIL),
    // Omega's `leachbeam_triangle.rcsmodel` names `hd_leechbeam.gnf` (128x32) and
    // `hd_waketrail_clouds.gnf`, not HD's `hd_leechbeam_glow`, and `HD_Leachbeam`'s GCN
    // multiplies alpha by `8.0` in every pixel program
    // (`weapon-ribbons.md`, "Omega").
    leach_strip: Some(LeachStrip {
        glow: "Data/RibbonEffects/textures/hd_leechbeam.gnf",
        noise: "Data/RibbonEffects/textures/hd_waketrail_clouds.gnf",
        alpha_gain: Some(8.0),
    }),
    leachbeam_ball: Some(r"Data\Weapons\hd_leachbeam_ball_bloomring.vex"),
    cannon_look: Some(CANNON_LOOK),
    // Ships it as `.gnf`; the eboot does not name it, so Pulse's law.
    ghost_static: Some(oag_title::weapons::GhostStatic {
        entry: r"Data\Tex\staticglow.mip",
        origin: oag_title::Origin::InheritedFrom("Wipeout Pulse"),
    }),
    // The 2048 circuits' sphere, `ShieldColour` alpha `0`
    // (`docs/ghidra/functions/ps4-omega-eu/shield.md`, `ShipShield_Construct`).
    cockpit_shield: Some(r"Data\Weapons2048\vr_shield_cockpit.vex"),
    // `cockpit_hit` stays `None`: HD, whose front end Omega carries forward, draws
    // none, and Omega's own executable cannot be read to say otherwise.
    ..WeaponModels::EMPTY
};

/// The flying Missile's ribbons in an HD-lineage mode: the red stub and helix per head
/// and the explosion's streaks. The blocks are `0x01744120`'s; the streak count is the
/// explosion's spawn at `0x0138081a`.
pub const MISSILE_TRAIL: MissileTrail = MissileTrail {
    texture: "Data/Tex/ThickLine_Red.gnf",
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
        chains: 3,
        capacity: 350,
        phase_step: 0.06,
        radius: 0.6,
        ramp: true,
    },
    // The red blocks' vectors at `0x01744120`; the eboot writes twice HD's, so they run above 1.
    colours: [[2.0, 0.4, 0.0], [2.0, 0.4, 0.2]],
    blast_streak: Some(BlastStreak {
        // The pool's own colour (`weapon-ribbons.md`, "The pool colour").
        colour: [1.0, 0.25, 0.1],
        texture: "Data/Tex/ThickLine_bighalo.gnf",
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
    head_orbit: None,
    leach_launch: None,
};

/// How a Cannon round draws on Omega: **HD's, inherited**, with Omega's `.gnf`
/// spellings of the two textures.
///
/// `CannonBullet.cpp` is in Omega's executable (`CannonManager_Construct`,
/// `weapons.md`) and its update and draw are unread, so the numbers are
/// `oag_hd::race::CANNON_LOOK`'s - half-width `0.25`, the whole segment, a
/// flash rolled from `(0.25, 1.0)` and `hd_muzzleflash` re-placed at the craft's
/// `cannon_flash` locator for the round's first `0.1` s, stretched along Z from
/// `(0.7, 1.3)`. The textures exist at `Data/weapons/Textures/Cannon_bolt.gnf`
/// and `cannon_muzzle_flash.gnf`. Duplicated rather than borrowed: a title
/// package depends on no other.
pub const CANNON_LOOK: CannonLook = CannonLook {
    bolt_texture: r"Data\Weapons\Textures\Cannon_bolt.gnf",
    flash_texture: r"Data\Weapons\Textures\Cannon_muzzle_flash.gnf",
    bolt_half_width: 0.25,
    bolt_near_fraction: 0.0,
    flash_size_range: (0.25, 1.0),
    // Omega's `0x013565c3`, the same two ranges as 2048's (`cannon-casings.md`).
    gift_flash_size_range: Some((1.0, 2.0)),
    // Its `psys_simplegeom` halves too, but which draw binds it is unread
    // (`particle-render.md`, "Which program each particle draw binds").
    quad_rgb_scale: 1.0,
    quad_depth_write: true,
    bolt_u_from_rear: false,
    body: CannonBody::Muzzle {
        stretch_range: (0.7, 1.3),
    },
};

/// The vertex lights Omega's weapons raise. The same ranges and colours as 2048's, read off
/// Omega's own producers, on Omega's own linear receiver; every race launched here is an
/// HD-lineage mode, so the Bomb runs HD's phases and the Plasma detonation takes the HD-events
/// colour (`docs/ghidra/functions/vita-2048-eu-v104/weapon-lights.md`, "Checked against Omega").
pub const WEAPON_LIGHTS: &WeaponLights = &WeaponLights {
    rocket_flight: light([7.0, 5.0, 1.0], 28.0),
    rocket_wall: timed([50.0, 20.0, 5.0], 60.0, 0.4),
    rocket_walls: 3,
    rocket_craft: light([7.0, 5.0, 1.0], 100.0),
    missile_head: light([4.0, 0.8, 0.1], 30.0),
    missile_blast: timed([50.0, 20.0, 5.0], 80.0, 0.5),
    plasma_launch: light([2.2, 1.6, 2.2], 24.0),
    plasma_ball: light([0.6, 0.3, 0.6], 15.0),
    plasma_blast: timed([14.0, 10.0, 14.0], 100.0, 1.3),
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
        envelope: BombEnvelope::HdPhases,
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

#[cfg(test)]
mod tests {
    use super::MISSILE_TRAIL;

    /// The red pair and the streaks take the pool configs' vectors; the pair's run above 1
    /// (`docs/ghidra/functions/vita-2048-eu-v104/weapon-ribbons.md`, "The pool colour").
    #[test]
    fn the_missile_pools_carry_the_configs_colours() {
        assert_eq!(MISSILE_TRAIL.colours, [[2.0, 0.4, 0.0], [2.0, 0.4, 0.2]]);
        let streak = MISSILE_TRAIL.blast_streak.expect("the explosion's streaks");
        assert_eq!(streak.colour, [1.0, 0.25, 0.1]);
    }
}
