//! The weapon cues 2048 plays out of `Weapons_NGP.bnk`, by the names that bank spells.
//!
//! Each row's name is a cue of the bank (`SBlk` version 5, found by hash) and a string of the
//! executable's own pool. The call sites are read on 2048's executable
//! (`docs/ghidra/functions/vita-2048-eu-v104/weapon-cue-sites.md`): a campaign or multiplayer
//! event posts these `NGP_` names raw-hashed; the legacy names a named mode posts are not
//! modelled, as no race 2048's own front end starts is a named mode.

use oag_title::HashedCue::{Plays, Unplayed};
use oag_title::{HashedCue, HashedCues};

const OMEGA_NEVER_POSTS: HashedCue = Unplayed {
    why: "no call site of 2048's executable posts it",
};

/// Where each of this port's weapon cues is in `Weapons_NGP.bnk`, or why it is silent.
pub const WEAPON_CUES: &HashedCues = &HashedCues {
    bank: r"Data\audio\sound\Weapons_NGP.bnk",
    // 240 Hz, `Scream_RunMasterTicks` (`countdown-voice.md`).
    list_tick: oag_title::SequenceTick::Vita,
    emitters: Some(super::emitter_ranges::EMITTER_RANGES),
    cues: &[
        ("NGP_DenyWeapon", Plays("NGP_DenyWeapon")),
        ("WRONGWAY", Plays("WrongWay_NGP")),
        ("ABSORB", Plays("NGP_Absorb")),
        ("TURBO", Plays("NGP_Turbo")),
        ("~SHIELD", Plays("~SHIELD")),
        ("MINELAUNCH", Plays("MINELAUNCH")),
        ("PLASMA", Plays("NGP_Plasma")),
        ("~PLASMATVL", Plays("~NGP_Plasmatvl")),
        (
            "PLASMAHITWALL",
            Unplayed {
                why: "the executable's literal is `NGP_PlasmaHitWall ` with a trailing space, which is hashed raw and so reaches no cue of the bank: the original plays nothing",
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
                why: "the executable posts it (`Missile_Update`) but `Weapons_NGP.bnk` holds no such cue",
            },
        ),
        // The Missile pool's own endings (`0x811f981a`) post the Rocket's two names, on both paths:
        // a craft hit (flag `0x20`) `ROCKEXPLSHIP`, the fuse and the wall past the last glance
        // (flag `0x10`) `ROCKEXPLWALL` (`vita-2048-eu-v104/missile-endings.md`).
        ("MISSILEEXPSHIP", Plays("ROCKEXPLSHIP")),
        ("SHURIKENEXPL", Plays("ROCKEXPLWALL")),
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
        ("EXPLBIG_PC", Plays("EXPLBIG_PC")),
        ("EXPLBIG", Plays("EXPLBIG")),
        (
            "~SHIP_DESTROYED",
            Unplayed {
                why: "an event race posts `~NGP_ShipDeath` here (`0x811bc2bc`), which no bank holds; `~SHIP_DESTROYED` is the named modes' spelling",
            },
        ),
        ("~SHIP_ONFIRE", Plays("~SHIP_ONFIRE")),
        ("SHURIKEN", Plays("SHURIKEN")),
        ("SHURIKENHIT", OMEGA_NEVER_POSTS),
        ("~SHURIKENTRAVEL", Plays("~SHURIKENTRAVEL")),
        ("REPULSOR", Plays("REPULSOR")),
        ("REPULSORHIT", OMEGA_NEVER_POSTS),
        // The pads (`vita-2048-eu-v104/pad-sounds.md`): the speed pad's first post, and a weapon
        // pad's two. The speed pad's team layer is `Crossfade::speed_pad`.
        ("SPEEDUPPAD", Plays("Pad_General")),
        ("WEAPONPAD_ACTIVATE", Plays("ActivateWPad")),
        ("WEAPONPAD_OFFENSIVE", Plays("WPickup_1")),
        ("WEAPONPAD_DEFENSIVE", Plays("WPickup_2")),
    ],
};
