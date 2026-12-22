//! 2048's half of cross-play with HD/Fury: its HD and Fury packs raced by HD's rules
//! (`docs/gameplay/cross-play.md`).

use oag_title::cross_play::CrossPlay;
use oag_title::eliminator::{EliminatorRule, PopupStyle, ScoreRule};
use oag_title::{RaceDefaults, Title};

use crate::race::{GUEST_TEAM_VARIANTS, HD_SHIP_DIR};

/// A shared circuit's directory inside the packs.
macro_rules! pack {
    ($name:literal) => {
        concat!(r"Data\art\published\DLC1\environments\", $name)
    };
}

/// Both packs together carry what HD/Fury's disc does.
pub const CROSS_PLAY: CrossPlay = CrossPlay {
    family: oag_hd::cross_play::FAMILY,
    needs: &["dlc1.psarc", "dlc2.psarc"],
    rules: Some(RULES),
    circuits: &[
        ("vineta_k", pack!("Vineta_K")),
        ("anulpha_pass", pack!("Anulpha_Pass")),
        ("moa_therma", pack!("Moa_Therma")),
        ("chenghou_project", pack!("Chenghou_Project")),
        ("metropia", pack!("Metropia")),
        ("sebenco_climb", pack!("Sebenco_Climb")),
        ("ubermall", pack!("Ubermall")),
        ("sol_2", pack!("Sol_2")),
        ("talons_junction", pack!("Talons_Junction")),
        ("amphiseum", pack!("Amphiseum")),
        ("modesto_heights", pack!("Modesto_Heights")),
        ("tech_de_ra", pack!("Tech_De_Ra")),
    ],
    modes: oag_hd::cross_play::MODES,
};

/// 2048 racing HD's race: HD's laws and tables (which 2048 ships unsuffixed, equal to HD's),
/// the pack's craft as the roster, and 2048's own files, sounds and looks.
pub const RULES: &Title = &Title {
    race: &RaceDefaults {
        track: concat!(pack!("Vineta_K"), r"\track.vex"),
        team: oag_hd::race::DEFAULTS.team,
        ship_dir: HD_SHIP_DIR,
        handling_dir: HD_SHIP_DIR,
        team_variants: Some(&GUEST_TEAM_VARIANTS),
        guest_roster: None,
        launch_hover: oag_hd::race::DEFAULTS.launch_hover,
        hover_rig: oag_hd::race::DEFAULTS.hover_rig,
        later_collider_wins_tie: oag_hd::race::DEFAULTS.later_collider_wins_tie,
        exact_record_scale: oag_hd::race::DEFAULTS.exact_record_scale,
        craft_laws: oag_hd::race::DEFAULTS.craft_laws,
        autopilot_engine: oag_hd::race::DEFAULTS.autopilot_engine,
        opponent_autopilot: oag_hd::race::DEFAULTS.opponent_autopilot,
        original_driver: oag_hd::race::DEFAULTS.original_driver,
        speed_classes: oag_hd::race::DEFAULTS.speed_classes,
        ..*crate::race::DEFAULTS
    },
    weapons: oag_hd::TITLE.weapons,
    pickup_roster: oag_hd::TITLE.pickup_roster,
    weapon_pad_sets: oag_hd::TITLE.weapon_pad_sets,
    // HD's awards and the room's target. The `+N` popups stay 2048's own look.
    eliminator: oag_title::pre_race::Sourced::inherited(
        EliminatorRule::Score(ScoreRule {
            popups: Some(PopupStyle::LINEAGE_2048),
            ..ScoreRule::fury(oag_hd::cross_play::ELIMINATOR_TARGET)
        }),
        "Wipeout HD",
    ),
    eliminator_flip: oag_hd::TITLE.eliminator_flip,
    reset_enables: oag_hd::TITLE.reset_enables,
    destroyed: oag_hd::TITLE.destroyed,
    contact_cues: oag_hd::TITLE.contact_cues,
    score_pace: oag_hd::TITLE.score_pace,
    ..*crate::NATIVE
};
