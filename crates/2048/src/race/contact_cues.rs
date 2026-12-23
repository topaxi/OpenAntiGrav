//! 2048's contact cues: the impulse law `FUN_811c5c3a` reads and the cues it starts out of
//! `shipHD.bnk` (`docs/ghidra/functions/ps3-hdfury-eu/collision-cues.md`, "Lineage").

use oag_title::contact_cue::ImpulseLaw;
use oag_title::{HashedCue::Plays, HashedCues};

/// The floors, steps, re-arms and volumes `FUN_811c5c3a` (`/2048/eboot-vita-2048-eu-v104.elf`)
/// reads: HD's `Ship_UpdateCollisionCues` term for term, read in the Vita executable (the nose-on
/// angle `0.7` rad at `0x8151fde0`, the countdowns `6` and `1` at `0x8151fdd8` and
/// `0x8151fddc`). Decompile only, confidence 80.
pub const IMPULSE_LAW: ImpulseLaw = ImpulseLaw {
    // `acosf(|dot|) < 0.7` is `|dot| > cos(0.7)`.
    nose_on_dot: 0.764_842_2,
    hit_floor: 3.0,
    hit_floor_side: 18.0,
    hit_medium: 25.0,
    hit_large: 50.0,
    hit_wait: 6,
    hit_volume_per_impulse: 0.035_714_287,
    hit_volume_base: 0.2,
    grind_floor: 0.5,
    grind_medium: 4.0,
    grind_large: 8.0,
    grind_wait: 1,
    grind_volume_per_impulse: 0.125,
    grind_volume_base: 0.25,
    // Held back: 2048's wall contacts, counted against the original's, do not match, so the grind
    // would start far too often (`docs/ghidra/functions/vita-2048-eu-v104/wall-contacts.md`).
    grind_played: false,
};

/// The contact cues in `shipHD.bnk`, found by hash and walked per block of cue variables.
///
/// The executable posts `.COLLISIONS` for a named mode and `.COLLISIONS_1` otherwise
/// (`FUN_81000930`, `GameMode_IsHdLineage`: mode id below `0x17`), as it posts the legacy or the
/// `NGP_` weapon names (`docs/ghidra/functions/vita-2048-eu-v104/weapon-cue-sites.md`). Every race
/// 2048's own front end starts is an event, and this port's race box takes the event path, so the
/// collision cue is `.COLLISIONS_1` (children `c_CShipShip_1`, `c_CShipWall_1`).
pub const SHIP_CONTACT_CUES: &HashedCues = &HashedCues {
    bank: r"Data\audio\sound\shipHD.bnk",
    // 240 Hz, `Scream_RunMasterTicks`.
    list_tick: oag_title::SequenceTick::Vita,
    emitters: None,
    cues: &[
        (".COLLISIONS", Plays(".COLLISIONS_1")),
        (".COLLSHIELD", Plays(".COLLSHIELD")),
        (".GRIND", Plays(".GRIND")),
        (".GRINDSHIELD", Plays(".GRINDSHIELD")),
    ],
};
