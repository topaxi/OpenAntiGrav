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
//! **Held back** (`None` below): the plasma bolt's head, the LeachBeam's ball,
//! the Missile's head and the bomb's blast set, which build and then draw the
//! wrong picture because their rim-glow programs are recognised on PS3 code
//! only, and the leach strip. See `docs/gameplay/weapon-lineage.md`.

use oag_title::weapons::{CannonBody, CannonLook, HdPlasmaBlast, WeaponModels};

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
    missile_blast_hd: Some(r"Data\Weapons2048\HD_missile_explosion.vex"),
    cannon_look: Some(CANNON_LOOK),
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
