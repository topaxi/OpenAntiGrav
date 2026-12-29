//! What a race of the HD or Fury campaign plays, out of the banks 2048 loads for it
//! (`docs/ghidra/functions/vita-2048-eu-v104/hd-lineage-sounds.md`).

use oag_title::HashedCue::{Plays, Unplayed};
use oag_title::lap_hud::RaceClass::{Combat, Elimination, Race, Series, Trial, Zone};
use oag_title::lineage::LineageSounds;

/// The legacy spellings the weapon sites post for a HD-lineage mode, by this port's cue names
/// (the page above, "Weapons" and "Ship").
const WEAPON_CUES: &oag_title::HashedCues = &oag_title::HashedCues {
    bank: r"Data\audio\sound\weapons.bnk",
    list_tick: oag_title::SequenceTick::Vita,
    emitters: Some(super::emitter_ranges::EMITTER_RANGES),
    cues: &[
        ("TURBO", Plays("TURBO")),
        ("ABSORB", Plays("ABSORB")),
        ("~SHIELD", Plays("~SHIELD")),
        ("~ROCKLOCK", Plays("~ROCKLOCK")),
        ("~AUTOPILOT", Plays("~AUTOPILOT")),
        ("MESSAGE", Plays("MESSAGE")),
        ("WRONGWAY", Plays("WRONGWAY")),
        ("MINELAUNCH", Plays("MINELAUNCH")),
        ("PLASMA", Plays("PLASMA")),
        ("~PLASMATVL", Plays("~PLASMATVL")),
        ("PLASMAHITWALL", Plays("PLASMAHITWALL")),
        ("PLASMAHITSHIP", Plays("PLASMAHITSHIP")),
        ("ROCKET", Plays("ROCKET")),
        ("~ROCKETTVL", Plays("~ROCKETTVL")),
        ("ROCKEXPLWALL", Plays("ROCKEXPLWALL")),
        ("ROCKEXPLSHIP", Plays("ROCKEXPLSHIP")),
        ("MISSILE", Plays("MISSILE")),
        ("~MISSILETVL", Plays("~MISSILETVL")),
        ("MISSILEEXPWALL", Plays("MISSILEEXPWALL")),
        ("MISSILEEXPSHIP", Plays("ROCKEXPLSHIP")),
        ("SHURIKENEXPL", Plays("ROCKEXPLWALL")),
        ("CANNON", Plays("CANNON")),
        ("NGP_CannonHeavy", Plays("CANNON")),
        ("CANNONEXPLWALL", Plays("CANNONEXPLWALL")),
        ("CANNONEXPLSHIP", Plays("CANNONEXPLSHIP")),
        ("QUAKELAUNCH", Plays("QUAKELAUNCH")),
        ("QUAKEHIT", Plays("QUAKEHIT")),
        ("~QUAKETRAVEL", Plays("~QUAKETRAVEL")),
        ("LEACH", Plays("LEACH")),
        ("LEACHFAIL", Plays("LEACHFAIL")),
        ("~LEACHATTACH", Plays("~LEACHATTACH")),
        ("LEACHENERGY", Plays("LEACHENERGY")),
        ("EXPLBIG", Plays("EXPLBIG")),
        ("EXPLBIG_PC", Plays("EXPLBIG_PC")),
        ("~SHIP_DESTROYED", Plays("~SHIP_DESTROYED")),
        ("~SHIP_ONFIRE", Plays("~SHIP_ONFIRE")),
        ("SHURIKEN", Plays("SHURIKEN")),
        ("~SHURIKENTRAVEL", Plays("~SHURIKENTRAVEL")),
        ("REPULSOR", Plays("REPULSOR")),
        ("MINEEXPL", Plays("MINEEXPL")),
        ("BOMBEXPL", Plays("BOMBEXPL")),
        ("WEAPONPICKUP", Plays("WEAPONPICKUP")),
        ("SPEEDUPPAD", Plays("SPEEDUPPAD")),
        ("WEAPONPAD_ACTIVATE", Plays("WEAPONPICKUP")),
        (
            "WEAPONPAD_OFFENSIVE",
            Unplayed {
                why: "a HD-lineage pad posts WEAPONPICKUP alone",
            },
        ),
        (
            "WEAPONPAD_DEFENSIVE",
            Unplayed {
                why: "a HD-lineage pad posts WEAPONPICKUP alone",
            },
        ),
        (
            "SPEEDUPPAD_TEAM",
            Unplayed {
                why: "the team layer is a 2048 event's",
            },
        ),
        (
            "SPEEDUPPAD_PROTO",
            Unplayed {
                why: "the team layer is a 2048 event's",
            },
        ),
        (
            "NGP_DenyWeapon",
            Unplayed {
                why: "posted into weapons.bnk, which does not hold it",
            },
        ),
        (
            "SHURIKENHIT",
            Unplayed {
                why: "no site posts it",
            },
        ),
        (
            "REPULSORHIT",
            Unplayed {
                why: "no site posts it",
            },
        ),
    ],
};

/// [`super::SOUND_BANKS`] with the banks the lineage arm of the loader opens (`0x8121bce2`).
/// The pickup, verdict, place and event-start sounds of a 2048 event have no row here.
const BANKS: &oag_title::SoundBanks = &oag_title::SoundBanks {
    hud: r"Data\audio\sound\weapons.bnk",
    weapons: r"Data\audio\sound\weapons.bnk",
    ship_zone: r"Data\audio\sound\Ship_NGP_Zone.bnk",
    crossfade: Some(oag_title::Crossfade {
        ship: r"Data\audio\sound\shipHD.bnk",
        hd_ship: None,
        ship_zone: r"Data\audio\sound\Ship_NGP_Zone.bnk",
        zone_infix: Some("ZONE_"),
        speed_pad: None,
        zone_turbo: &[],
        zone_event_go: None,
        zone_gear_up: super::ZONE_GEAR_UP,
    }),
    hashed_cues: Some(WEAPON_CUES),
    streamed_speech: None,
    air_brake: false,
    autopilot_list_tick: None,
    pause_holds_loops: false,
    pad_refused: None,
    ..*super::SOUND_BANKS
};

const COUNTDOWN: &oag_title::CountdownVoice = &oag_title::CountdownVoice {
    eliminator_bank: r"Data\audio\DLC1\speech_elim.bnk",
    zone_bank: r"Data\audio\DLC1\speech_zone.bnk",
    zone_streams: None,
    origin: oag_title::Origin::Measured,
    tick: oag_title::SequenceTick::Vita,
    hashed: true,
    event: None,
    event_every_mode: false,
    beat: Some("HBEAT"),
};

/// `zone_5` sits at record zone 6 of the table at `0x8151f980`, through `zone_100` at 101.
const LADDER: &oag_title::ZoneAnnouncer = &oag_title::ZoneAnnouncer {
    bank: r"Data\audio\DLC1\speech_zone.bnk",
    milestones: &[5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 60, 70, 80, 90, 100],
    tick: oag_title::SequenceTick::Vita,
    post_offset: 1,
    streams: None,
};

/// The `MR_*` column of the table at `0x8151f980`, by the zone each is posted at.
const CLASS_LINES: &[(u16, &str)] = &[
    (1, "MR_SVE"),
    (2, "MR_VEN"),
    (3, "MR_SFL"),
    (5, "MR_FLA"),
    (7, "MR_SRA"),
    (12, "MR_RAP"),
    (16, "MR_SPH"),
    (20, "MR_PHA"),
    (27, "MR_SUP"),
    (35, "MR_ZEN"),
    (42, "MR_SUZ"),
    (50, "MR_Z_SUB"),
    (60, "MR_Z_M1"),
    (75, "MR_Z_SUP"),
];

/// 2048's class step with no line: the lineage posts its lines by zone ([`CLASS_LINES`]).
const CLASS_TONE: &oag_title::ZoneClassAnnouncer = &oag_title::ZoneClassAnnouncer {
    classes: &[],
    ..*super::ZONE_CLASS_ANNOUNCER
};

/// The HD and Fury add-ons' sounds.
pub const SOUNDS: LineageSounds = LineageSounds {
    banks: BANKS,
    detonator_weapons: r"Data\audio\DLC1\weapons_det.bnk",
    zone_battle_weapons: r"Data\audio\DLC1\weapons_nitro.bnk",
    countdown: COUNTDOWN,
    detonator_speech: r"Data\audio\DLC1\speech_det.bnk",
    zone_battle_speech: r"Data\audio\DLC1\speech_zbattle.bnk",
    ladder: LADDER,
    results_bank: r"Data\audio\sound\speech_results.bnk",
    perfect_lap: "PERFECT_LAP",
    new_lap_record: "NEW_LAP_REC",
    final_lap: "FINAL_LAP",
    complete: "RACE_COMPLETE",
    session_complete: "SESS_COMPLETE",
    // 1.5 s and 5.0 s (`0x814c5ee4`), the manager every post of 2048's goes through.
    queue_ticks: [90, 300],
    tournament_complete: "TOURN_COMPLETE",
    medals: ["gold_med", "silver_med", "bronze_med"],
    class_lines: CLASS_LINES,
    class_tone: CLASS_TONE,
    voices: oag_title::lap_hud::RaceVoices {
        perfect_lap: &[Race, Series, Trial, Elimination, Zone, Combat],
        new_lap_record: &[Race, Series, Trial, Elimination, Zone, Combat],
        final_lap: &[Race, Series, Trial, Elimination, Combat],
        complete: &[Race, Series, Trial, Elimination, Zone, Combat],
        place: &[],
    },
};
