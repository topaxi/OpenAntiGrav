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
        grid_drop: oag_hd::race::DEFAULTS.grid_drop,
        craft_laws: oag_hd::race::DEFAULTS.craft_laws,
        autopilot_engine: oag_hd::race::DEFAULTS.autopilot_engine,
        opponent_autopilot: oag_hd::race::DEFAULTS.opponent_autopilot,
        original_driver: oag_hd::race::DEFAULTS.original_driver,
        speed_classes: oag_hd::race::DEFAULTS.speed_classes,
        free_lap_turbo: oag_hd::race::DEFAULTS.free_lap_turbo,
        pad_donor: None,
        zone_battle: Some(ZONE_BATTLE),
        // What HD hovers on in the Zone modes, a Zone Battle among them.
        zone_hover_rig: oag_hd::race::DEFAULTS.zone_hover_rig,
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
    reset_clocks: oag_hd::TITLE.reset_clocks,
    destroyed: oag_hd::TITLE.destroyed,
    contact_cues: oag_hd::TITLE.contact_cues,
    score_pace: oag_hd::TITLE.score_pace,
    // The two looks that move the simulation: where a Mine or Bomb is laid and how long a Mine
    // lives.
    looks: &oag_title::Looks {
        laid_from_rear: oag_hd::TITLE.looks.laid_from_rear,
        laid_mines_outlive_the_last: oag_hd::TITLE.looks.laid_mines_outlive_the_last,
        ..*crate::NATIVE.looks
    },
    // HD's Tournament, which 2048's own network races have none of.
    network_tournament: oag_hd::TITLE.network_tournament,
    ..*crate::NATIVE
};

/// HD's Zone Battle on the pack's files: the same `DuelStats.xml`, the pack's handling and
/// barrier models, HD's boost stage wrap and HD's target steps, which 2048 has no Racebox for.
const ZONE_BATTLE: &oag_title::zone_battle::ZoneBattle = &oag_title::zone_battle::ZoneBattle {
    stage_wrap_to: oag_hd::zone_battle::ZONE_BATTLE.stage_wrap_to,
    default_target: oag_hd::zone_battle::ZONE_BATTLE.default_target,
    target_range: Some(oag_hd::cross_play::ZONE_TARGET),
    ..*crate::race::ZONE_BATTLE
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A mixed room races HD's rules, the free Turbo at the line and the Tournament among
    /// them, on every circuit it shares.
    #[test]
    fn a_mixed_room_takes_hds_free_turbo_and_tournament() {
        for (_, at) in CROSS_PLAY.circuits {
            let track = format!(r"{at}\track.vex");
            assert_eq!(
                RULES.free_lap_turbo(&track, None),
                oag_hd::TITLE.free_lap_turbo(oag_hd::race::DEFAULTS.track, None),
                "{track}"
            );
        }
        assert_eq!(RULES.network_tournament, oag_hd::TITLE.network_tournament);
        assert!(CROSS_PLAY.races("tournament"));
    }
    /// HD raises no Shield with an Autopilot or a LeachBeam and takes none down.
    #[test]
    fn a_mixed_room_leaves_the_shield_as_hd_does() {
        for (_, at) in CROSS_PLAY.circuits {
            assert_eq!(
                RULES.weapon_shields(&format!(r"{at}\track.vex"), None),
                oag_title::weapons::WeaponShields::NONE,
                "{at}"
            );
        }
    }

    /// HD decides where a Mine lies in a mixed room; the rest of the look stays 2048's.
    #[test]
    fn a_mixed_room_lays_mines_where_hd_does() {
        assert_eq!(
            RULES.looks.laid_from_rear,
            oag_hd::TITLE.looks.laid_from_rear
        );
        assert_eq!(
            RULES.looks.glass_sky_only_above_water,
            crate::NATIVE.looks.glass_sky_only_above_water
        );
    }
}
