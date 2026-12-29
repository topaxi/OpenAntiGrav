//! The plain Wipeout HD PSN download (`NPEA00057`, v3.00), as a variant of [`TITLE`].
//!
//! **Same title, same name, fewer archives.** The PSN package is the base game
//! without Fury: four archives (`data01` to `data04`), no `DATA00`, `DATA05` or
//! `DATA06`. Everything this crate names that lives only in those three is
//! absent, and each row below is one such name replaced by what the PSN copy
//! does ship. The census is `docs/formats/hd-psn.md`.
//!
//! [`TITLE`]'s `name` is carried over unchanged, so nothing that asks "is this
//! Wipeout HD" changes its answer; only data that points at a file does.
//!
//! **What is measured and what is chosen.** `strings` over the plain ELF of
//! the PSN `EBOOT.BIN` is what the rows below cite: the exhaust ribbon and the menu frame
//! are the executable's own literals. The default circuit, the Zone shape and
//! the mount order are choices, labelled as such.
//!
//! An install patched in place carries `data05` to `data08` as well. It is this
//! variant with the two selection screens back ([`PSN_UPDATED`]) when it has
//! their files. Its executable is 02.51, not the one measured here, and what it
//! offers beyond those rows is unread: `docs/formats/hd-psn.md`, "A patched install".

use oag_assets::Archives;
use oag_title::{
    FrontEnd, MenuBlocks, MenuSkin, RaceDefaults, Title, ZoneCircuit, exhaust::Exhaust,
};

use crate::{TITLE, frontend, names, race};

/// The circuit a bare `--race` opens: the first of the eight the PSN package
/// ships. Chosen, not measured. Talon's Junction, the disc's default, is in
/// `DATA00`, which a PSN install does not have.
pub const DEFAULT_TRACK: &str = "/data/environments/01_vineta_k/track.vex";

/// The race defaults with the PSN circuit and a Zone shape whose files exist.
///
/// `zone_1` to `zone_4` are `DATA00`'s, so [`ZoneCircuit::Separate`] would name
/// four missing circuits; `SameCircuit` runs Zone on the circuit the player
/// picked, the shape this project already uses where no dedicated Zone circuit
/// ships. Chosen, not measured. The package does carry `zonemode.effectsettings`
/// and the `zone` craft, and the executable names `ZoneMode` textures.
const RACE: &RaceDefaults = &RaceDefaults {
    track: DEFAULT_TRACK,
    zone: ZoneCircuit::SameCircuit,
    ..*race::DEFAULTS
};

/// The menu block frame this executable names: `file.gtf`, where the Fury disc
/// names `file2.gtf` (`DATA06`). Measured: the literal is in the decrypted
/// `EBOOT`, and the disc's own literal sits at the same job.
const MENU_BLOCKS: MenuBlocks = MenuBlocks {
    frame_texture: frontend::names::MENU_BLOCK_FRAME_PSN,
    ..frontend::MENU_BLOCKS
};

const MENU_SKIN: &MenuSkin = &MenuSkin {
    blocks: Some(MENU_BLOCKS),
    ..*frontend::MENU_SKIN
};

/// The front end without the two Fury selection files.
///
/// `Team_Selection_Definition.xml` and `Track_Selection_Definition.xml` are
/// `DATA06`'s alone. With neither named, the race box keeps its plain RACE page
/// rows instead of a picker the copy cannot draw. The older
/// `Selection_Definition.xml` the package does carry is a different dialect and
/// is not read; the executable names neither dialect's file as a literal.
const FRONT_END: &FrontEnd = &FrontEnd {
    menu: Some(MENU_SKIN),
    team_select: None,
    track_select: None,
    news: None,
    ..*frontend::FRONT_END
};

/// The campaign with no `DATA06` to read the screen file from.
///
/// RACE CAMPAIGN opens straight on the base campaign's `Grid Selection`: the
/// package's only `CellMode_Definition.xml` is `data02`'s, which is the disc's
/// `DATA02` copy byte for byte and authors no `Campaign Selection` or `Grid
/// Selection Fury` screen, so there is no HD or Fury choice to put in front.
/// `screen_archive: None` reads the copy the source's precedence serves, and
/// `selection_strings` is off because the ids it overlays are `DATA06`'s alone.
///
/// **Measured, confidence 90**: the PSN build booted under RPCS3 (2026-10-07)
/// goes MAIN MENU, CAMPAIGN, straight to `EVENT 01/08` (the base campaign's first
/// grid), then `CHOOSE RACE` on a confirm; no HD/Fury list appears. Not measured:
/// that this is the only path (a second entry point was not looked for).
const CAMPAIGN: &oag_title::Campaign = &oag_title::Campaign {
    selection_strings: false,
    screen_archive: None,
    grid_archive: None,
    origin: oag_title::Origin::Measured,
    ..*TITLE.campaign
};

/// Wipeout HD as the PSN download ships it.
pub const PSN: &Title = &Title {
    race: RACE,
    campaign: CAMPAIGN,
    front_end: Some(FRONT_END),
    // **Measured.** The decrypted PSN `EBOOT` names
    // `Data/RibbonEffects/enginetrail_triangle.vex`, where the Fury disc's names
    // the `bluered` one (`DATA06`); the `.rcsmodel` is the same template the way
    // the disc's constant derives it.
    exhaust: &Exhaust::Authored {
        model: "/data/ribboneffects/enginetrail_triangle.rcsmodel",
        law: oag_title::exhaust::RibbonLaw::HD,
    },
    ..*TITLE
};

/// The front end of an updated install: [`FRONT_END`] with the disc's own
/// `Team Selection` and `Track Creation` back.
///
/// The 02.01 update's `data06` carries both files, byte for byte the Fury disc's
/// `DATA06` copies. That 02.51 draws them is an inference from the files
/// (confidence 75): neither plain HD executable was run
/// (`docs/formats/hd-psn.md`, "A patched install").
const FRONT_END_UPDATED: &FrontEnd = &FrontEnd {
    team_select: frontend::FRONT_END.team_select,
    track_select: frontend::FRONT_END.track_select,
    ..*FRONT_END
};

/// The updated install's campaign: every hull and livery `data06`'s definition lists is
/// open. Chosen: what the original holds back on plain HD was never observed.
const CAMPAIGN_UPDATED: &oag_title::Campaign = &oag_title::Campaign {
    models_all_open: true,
    ..*CAMPAIGN
};

/// Whether `archives` is a PSN install carrying its updates: both screen files, and
/// the definition they are written for on `data06`.
pub(crate) fn is_updated(archives: &Archives) -> bool {
    [
        frontend::names::TEAM_SELECTION_DEFINITION,
        frontend::names::TRACK_SELECTION_DEFINITION,
    ]
    .iter()
    .all(|name| archives.locate(name).is_some())
        && archives
            .locations(names::FRONT_END_PLUGIN_DEFINITION)
            .iter()
            .any(|label| label.to_ascii_lowercase().ends_with("data06.psarc"))
}

/// Serves an updated install's circuit and team definition from `data06`, the copy
/// the two screens are written for: it alone gives each `PI_TeamModel` its hull
/// directory and ratings, which the honeycomb and the bars draw.
///
/// The bulk archive's copy, which the mount order picks on a PSN install, authors
/// neither. 02.51 loads `data06` after it and later loads win
/// (`docs/ghidra/functions/ps3-hdfury-eu/update-0251.md`, "Archive load order",
/// read off the Fury executable: **inherited**, confidence 75). Every other entry
/// keeps the mount order.
pub(crate) fn settle(mut archives: Archives) -> Archives {
    if archives
        .layout
        .data
        .to_ascii_uppercase()
        .ends_with("DATA03.PSARC")
        && is_updated(&archives)
    {
        archives.serve_from(names::FRONT_END_PLUGIN_DEFINITION, "data06.psarc");
    }
    archives
}

/// Wipeout HD as the PSN download ships it once it carries its updates.
/// [`crate::title_of`] picks it by the two screen files being there.
pub const PSN_UPDATED: &Title = &Title {
    campaign: CAMPAIGN_UPDATED,
    front_end: Some(FRONT_END_UPDATED),
    ..*PSN
};
