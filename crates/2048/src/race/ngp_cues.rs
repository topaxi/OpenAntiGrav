//! The weapon cues 2048 plays out of `Weapons_NGP.bnk`, by the names that bank spells.
//!
//! Each row's name is a cue of the bank (`SBlk` version 5, found by hash) and a string of the
//! executable's own pool; which call site posts it is read on Omega's executable
//! (`docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`) and **inherited from there** for the
//! 2048 rows: this build's call sites are unread (`docs/formats/2048-audio.md`, "Weapon cues").

use oag_title::HashedCue::{Plays, Unplayed};
use oag_title::{HashedCue, HashedCues};

const OMEGA_NEVER_POSTS: HashedCue = Unplayed {
    why: "Omega's executable never posts it and this build's call sites are unread",
};

/// Where each of this port's weapon cues is in `Weapons_NGP.bnk`, or why it is silent.
pub const WEAPON_CUES: &HashedCues = &HashedCues {
    bank: r"Data\audio\sound\Weapons_NGP.bnk",
    cues: &[
        ("NGP_DenyWeapon", Plays("NGP_DenyWeapon")),
        ("ABSORB", Plays("NGP_Absorb")),
        ("TURBO", Plays("NGP_Turbo")),
        ("~SHIELD", Plays("~SHIELD")),
        ("MINELAUNCH", Plays("MINELAUNCH")),
        ("PLASMA", Plays("NGP_Plasma")),
        ("~PLASMATVL", Plays("~NGP_Plasmatvl")),
        (
            "PLASMAHITWALL",
            Unplayed {
                why: "the executable's literal is `NGP_PlasmaHitWall ` with a trailing space, which hashes to no cue of the bank; the call site is unread",
            },
        ),
        ("PLASMAHITSHIP", Plays("NGP_PlasmaHitShip")),
        ("ROCKET", Plays("ROCKET")),
        ("~ROCKETTVL", Plays("~ROCKETTVL")),
        ("ROCKEXPLWALL", Plays("ROCKEXPLWALL")),
        ("ROCKEXPLSHIP", Plays("ROCKEXPLSHIP")),
        ("~ROCKLOCK", Plays("~NGP_MissileLock")),
        ("MISSILE", Plays("NGP_MissileFire")),
        ("~MISSILETVL", Plays("~NGP_MissileTravel")),
        (
            "MISSILEEXPWALL",
            Unplayed {
                why: "the executable names it but the bank holds no such cue",
            },
        ),
        (
            "MISSILEEXPSHIP",
            Unplayed {
                why: "neither the executable nor the bank holds it",
            },
        ),
        ("SHURIKENEXPL", OMEGA_NEVER_POSTS),
        ("CANNON", Plays("NGP_Cannonfire")),
        ("NGP_CannonHeavy", Plays("NGP_CannonHeavy")),
        ("CANNONEXPLWALL", Plays("CANNONEXPLWALL")),
        ("CANNONEXPLSHIP", Plays("CANNONEXPLSHIP")),
        ("QUAKELAUNCH", Plays("QUAKELAUNCH")),
        ("QUAKEHIT", Plays("QUAKEHIT")),
        ("~QUAKETRAVEL", Plays("~QUAKETRAVEL")),
        ("LEACH", Plays("NGP_LEACH")),
        ("LEACHFAIL", Plays("NGP_LEACHFAIL")),
        ("~LEACHATTACH", Plays("~NGP_LEACHATTACH")),
        ("LEACHENERGY", Plays("NGP_LEACHENERGY")),
        ("SHURIKEN", Plays("SHURIKEN")),
        ("SHURIKENHIT", OMEGA_NEVER_POSTS),
        ("~SHURIKENTRAVEL", Plays("~SHURIKENTRAVEL")),
        ("REPULSOR", Plays("REPULSOR")),
        ("REPULSORHIT", OMEGA_NEVER_POSTS),
    ],
};
