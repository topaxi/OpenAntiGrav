//! HD and Fury's half of cross-play with Wipeout 2048 (`docs/gameplay/cross-play.md`).

use oag_title::cross_play::CrossPlay;

/// The family HD/Fury and a 2048 with both packs belong to.
pub const FAMILY: &str = "hd-fury";

/// The modes a mixed room runs.
pub const MODES: &[&str] = &["single_race"];

/// The rules are HD's own, and so is all the content.
pub const CROSS_PLAY: CrossPlay = CrossPlay {
    family: FAMILY,
    needs: &[],
    rules: None,
    circuits: &[
        ("vineta_k", r"Data\Environments\01_Vineta_K"),
        ("anulpha_pass", r"Data\Environments\15_Anulpha_Pass"),
        ("moa_therma", r"Data\Environments\03_Track"),
        ("chenghou_project", r"Data\Environments\04_Chenghou_Project"),
        ("metropia", r"Data\Environments\02_Track"),
        ("sebenco_climb", r"Data\Environments\10_Sebenco_Climb"),
        ("ubermall", r"Data\Environments\05_Ubermall"),
        ("sol_2", r"Data\Environments\12_Sol_2"),
        ("talons_junction", r"Data\Environments\Talons_Junction"),
        ("amphiseum", r"Data\Environments\Amphiseum"),
        ("modesto_heights", r"Data\Environments\Modesto_Heights"),
        ("tech_de_ra", r"Data\Environments\Tech_De_Ra"),
    ],
    modes: MODES,
};
