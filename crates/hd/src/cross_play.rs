//! HD and Fury's half of cross-play with Wipeout 2048 (`docs/gameplay/cross-play.md`).

use oag_title::cross_play::CrossPlay;
use oag_title::eliminator::ScoreTarget;

/// The family HD/Fury and a 2048 with both packs belong to.
pub const FAMILY: &str = "hd-fury";

/// The modes a mixed room runs.
pub const MODES: &[&str] = &["single_race", "eliminator", "tournament", "zone_battle"];

/// The score an Eliminator in a mixed room is raced to: the steps of HD's own Racebox slider
/// (`minSlide` 200, `maxSlide` 600, `incSlide` 20 in `racebox_definition.xml`), which the other
/// title has no copy of and which 2048's cross-play form also offers as 200 to 600
/// (`docs/gameplay/cross-play.md`, "An Eliminator").
pub const ELIMINATOR_TARGET: ScoreTarget = ScoreTarget::Range {
    min: 200,
    max: 600,
    step: 20,
};

/// The zone targets a Zone Battle in a mixed room is raced to: the steps of HD's own Racebox
/// `NitroTarget` slider (15 to 55 by 5), which the other title has no copy of
/// (`docs/gameplay/cross-play.md`, "A Zone Battle").
pub const ZONE_TARGET: ScoreTarget = ScoreTarget::Range {
    min: 15,
    max: 55,
    step: 5,
};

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
