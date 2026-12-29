//! What a campaign cell is, for every build that flies one: the rules it races under and the
//! circuits, class, laps and targets it asks for. Cells and medals are
//! `oag_tables::race_campaign`'s, what a race earns them by is [`value`]'s, drawing and the screens are
//! the host's.

pub mod cell;
pub mod filing;
pub mod launch;
#[cfg(any(feature = "front", feature = "hud", feature = "endrace-pages"))]
pub mod lock_line;
pub mod loyalty;
#[cfg(feature = "ship-select")]
pub mod pure_art;
#[cfg(feature = "ship-select")]
pub mod pure_chain;
#[cfg(any(feature = "front", feature = "hud", feature = "endrace-pages"))]
pub mod pure_list;
#[cfg(any(feature = "front", feature = "hud", feature = "endrace-pages"))]
pub mod pure_unlocks;
#[cfg(feature = "endrace-pages")]
pub mod screens;
#[cfg(any(feature = "front", feature = "hud", feature = "endrace-pages"))]
pub mod unlock;
pub mod value;

use anyhow::{Context, Result};
use oag_tables::race_campaign::{self, Grid};

/// The class a race of `mode` runs when the player picked `picked`: the mode's own where it
/// fixes one ([`oag_race::Mode::fixed_class`]), else the pick. Every place that turns the
/// stored `race.class` (or a page's class setting) into a race's goes through this, and none
/// writes it back. A campaign cell with no readable class does too
/// ([`launch::plan_cell_for`]).
#[must_use]
pub fn raced_class(mode: oag_race::Mode, picked: &str) -> String {
    mode.fixed_class().map_or_else(
        || picked.to_string(),
        |class| class.as_str().to_ascii_lowercase(),
    )
}

/// Which [`oag_race::Mode`] a campaign cell's own [`race_campaign::Mode`]
/// launches as - `None` for the ones this engine cannot run at all.
///
/// **Not a spelling mismatch to resolve, a scope one.** `oag_race::Mode` has
/// seven variants because that is what `crates/race` implements; a campaign
/// cell's own mode is one of nine, read straight off the disc
/// (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`). `Custom
/// Grid`/`AI Race` are not authored by any shipped `grid_NN.xml` cell at
/// all - nothing to map onto. A cell whose mode maps to `None` must not
/// launch - the caller logs why and stays on `Cell Selection` rather than
/// substituting an implemented mode for an unimplemented one.
///
/// **`Tournament` now maps too**, since `docs/ghidra/functions/psp-pulse-usa/tournament.md`
/// read the per-leg scoring and standings law in full -
/// the desktop's `launch_campaign_cell` is what actually carries the leg list and
/// the running totals across a relaunch; this function only says which
/// per-leg rules a Tournament leg races under (`oag_race::Mode::Tournament`
/// mirrors [`oag_race::Mode::SingleRace`] exactly - see that variant's own
/// doc comment).
///
/// **`Head2Head` maps too**, since `docs/ghidra/functions/psp-pulse-usa/head2head.md`
/// read its own law in full: a field of two (measured off `AICount="1"` on
/// all 23 authored cells, not this project's invention), weapons locked
/// off, and a win-or-nothing medal - see [`oag_race::Mode::Head2Head`]'s own
/// doc comment for the evidence.
#[must_use]
pub fn race_mode_for_cell(mode: race_campaign::Mode) -> Option<oag_race::Mode> {
    match mode {
        race_campaign::Mode::Race => Some(oag_race::Mode::SingleRace),
        race_campaign::Mode::TimeTrial => Some(oag_race::Mode::TimeTrial),
        race_campaign::Mode::Zone => Some(oag_race::Mode::Zone),
        race_campaign::Mode::Elimination => Some(oag_race::Mode::Eliminator),
        race_campaign::Mode::SpeedLap => Some(oag_race::Mode::SpeedLap),
        race_campaign::Mode::Tournament => Some(oag_race::Mode::Tournament),
        race_campaign::Mode::Head2Head => Some(oag_race::Mode::Head2Head),
        // HD's own spelling of mode 14 (`PI_Cell_ModeNameTable`,
        // `docs/ghidra/functions/ps3-hdfury-eu/cell-medal-award.md`): a name with no Pulse ordinal,
        // so the campaign parser keeps it as `Other`.
        race_campaign::Mode::Other(name) if name == DETONATOR_CELL_MODE => {
            Some(oag_race::Mode::Detonator)
        }
        // HD's spelling of mode 13, Zone Battle (`docs/ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md`).
        race_campaign::Mode::Other(name) if name == ZONE_BATTLE_CELL_MODE => {
            Some(oag_race::Mode::ZoneBattle)
        }
        race_campaign::Mode::CustomGrid
        | race_campaign::Mode::AiRace
        | race_campaign::Mode::Other(_) => None,
    }
}

/// The `mode=` spelling a Detonator campaign cell carries on HD/Fury, Omega and 2048's Fury pack
/// (`docs/formats/race-campaign.md`, "Two new mode spellings, kept raw"); the same text a title's
/// [`oag_title::Campaign::counting_modes`] names.
pub const DETONATOR_CELL_MODE: &str = "Detonator";

/// The `mode=` spelling a Zone Battle campaign cell carries on HD/Fury, Omega and 2048's Fury pack
/// (the originals' own name for the mode).
pub const ZONE_BATTLE_CELL_MODE: &str = "NitroBattle";

/// Every grid `definition_entry` lists: Pulse and HD author the same `PI_Grid`/`PI_Cell`
/// schema ([`oag_tables::race_campaign`]) behind a `Definition.xml` naming the same shape of
/// `Src=` list, dictionary-shortened on both.
///
/// Each grid is read off `archives`' own precedence, except one `grid_archive`
/// ([`oag_title::Campaign::grid_archive`]) carries a copy of: that copy wins.
pub fn read_grids(
    archives: &mut oag_assets::Archives,
    definition_entry: &str,
    grid_archive: Option<&str>,
) -> Result<Vec<Grid>> {
    let definition_blob = archives
        .read_name(definition_entry)
        .with_context(|| format!("reading {definition_entry}"))?;
    let definition_xml =
        oag_tables::fexml::text(&definition_blob).context("expanding grids/Definition.xml")?;
    let mut grids = Vec::new();
    for src in race_campaign::definition_entries(&definition_xml) {
        let preferred = grid_archive.and_then(|wanted| {
            archives
                .read_every_name(&src)
                .into_iter()
                .find(|(label, _)| same_archive(label, wanted))
                .map(|(_, blob)| blob)
        });
        let blob = match preferred {
            Some(blob) => Ok(blob),
            None => archives.read_name(&src).map_err(anyhow::Error::from),
        };
        match blob.and_then(|blob| race_campaign::from_blob(&blob).map_err(anyhow::Error::from)) {
            Ok(grid) => grids.push(grid),
            Err(error) => log::warn!("{src}: {error:#} - grid skipped"),
        }
    }
    if grids.is_empty() {
        anyhow::bail!("no grid in {definition_entry} parsed");
    }
    Ok(grids)
}

/// Whether `label` names the archive `wanted` does, by file name and ignoring
/// case: a disc labels its archives `PS3_GAME/USRDIR/DATA04.PSARC`, the PSN
/// install `.../USRDIR/data04.psarc`.
#[must_use]
pub fn same_archive(label: &str, wanted: &str) -> bool {
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_ascii_uppercase();
    name(label) == name(wanted)
}

#[cfg(test)]
mod tests {
    use super::{DETONATOR_CELL_MODE, race_mode_for_cell, same_archive};
    use oag_tables::race_campaign::Mode as CampaignMode;

    #[test]
    fn the_seven_implemented_modes_map_onto_their_oag_race_mode() {
        assert_eq!(
            race_mode_for_cell(CampaignMode::Race),
            Some(oag_race::Mode::SingleRace)
        );
        assert_eq!(
            race_mode_for_cell(CampaignMode::TimeTrial),
            Some(oag_race::Mode::TimeTrial)
        );
        assert_eq!(
            race_mode_for_cell(CampaignMode::Zone),
            Some(oag_race::Mode::Zone)
        );
        assert_eq!(
            race_mode_for_cell(CampaignMode::Elimination),
            Some(oag_race::Mode::Eliminator)
        );
        assert_eq!(
            race_mode_for_cell(CampaignMode::SpeedLap),
            Some(oag_race::Mode::SpeedLap)
        );
        assert_eq!(
            race_mode_for_cell(CampaignMode::Tournament),
            Some(oag_race::Mode::Tournament)
        );
        assert_eq!(
            race_mode_for_cell(CampaignMode::Head2Head),
            Some(oag_race::Mode::Head2Head)
        );
    }

    /// A Detonator cell launches Detonator, and its spelling is the one the title's flip set
    /// names, so the medal compare is `>=`; a `NitroBattle` cell launches Zone Battle.
    #[test]
    fn a_detonator_cell_maps_to_detonator_and_a_nitro_battle_cell_to_zone_battle() {
        assert_eq!(
            race_mode_for_cell(CampaignMode::Other("Detonator".to_string())),
            Some(oag_race::Mode::Detonator)
        );
        assert_eq!(
            race_mode_for_cell(CampaignMode::Other("NitroBattle".to_string())),
            Some(oag_race::Mode::ZoneBattle)
        );
        for title in [&oag_hd::TITLE, &oag_omega::TITLE, &oag_2048::TITLE] {
            assert!(
                title.campaign.counting_modes.contains(&DETONATOR_CELL_MODE),
                "{}",
                title.name
            );
        }
    }

    #[test]
    fn the_two_unimplemented_modes_refuse_to_map_at_all() {
        for mode in [CampaignMode::CustomGrid, CampaignMode::AiRace] {
            assert_eq!(
                race_mode_for_cell(mode.clone()),
                None,
                "{mode} should not launch"
            );
        }
    }

    #[test]
    fn an_archive_is_named_by_file_name_whatever_the_case_or_folder() {
        let wanted = "PS3_GAME/USRDIR/DATA04.PSARC";
        assert!(same_archive("img.iso:PS3_GAME/USRDIR/DATA04.PSARC", wanted));
        assert!(same_archive("/x/USRDIR/data04.psarc", wanted));
        assert!(!same_archive("/x/USRDIR/data02.psarc", wanted));
    }
}
