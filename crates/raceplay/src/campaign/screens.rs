//! What the two campaign selection screens are filled with off a profile: a grid's points,
//! whether it is open, a cell's medals and saved record, the cursor and the opening rung. The
//! desktop and a console port fill them the same way.

use oag_records::Store;
use oag_tables::race_campaign;
use oag_ui_screens::campaign::{CellSelection, GridSummary};

use super::race_mode_for_cell;
use super::unlock::{campaign_medal_of, campaign_tier, to_campaign_difficulty};

#[cfg(test)]
mod tests;

/// One tile of `Grid Selection`, with the medals `records` holds under `title`.
#[must_use]
pub fn grid_summary(
    grid: &race_campaign::Grid,
    title: &str,
    records: &Store,
    tiers: &race_campaign::MedalTiers,
) -> GridSummary {
    GridSummary::from_grid_with_medals(grid, tiers, &|cell_name| {
        campaign_tier(records.campaign_medal(title, cell_name)?, tiers)
    })
}

/// Whether the grid on `Grid Selection`'s tile `slot` is unlocked, `slot` counted from the start
/// of `shown`.
///
/// **The recovered law, not `GridSelection::tier_shows_lock`'s own display shortcut.** That
/// glyph rule always compares against the immediately preceding tile; this reimplements
/// `Unlock_GridPointsMet` (`oag_tables::race_campaign::grid_points_met`) against the grid's own
/// authored `<Unlock Grid="...">` name, which only happens to be the previous tile on all sixteen
/// shipped grids - see `docs/ghidra/functions/psp-pulse-usa/race-campaign.md`'s "Grid0..Grid14:
/// what the gate actually evaluates" and "the tier unlock rule" sections for why the two
/// predicates cannot disagree on shipped data. Points the grid has earned itself count alongside
/// `!grid.locked`, as `GridSelection_PopulateTiles` clears the glyph once a grid has scored any.
/// A grid authored `Locked="false"` (`grid0`, and HD's `grid8`) or with no `<Unlock Grid="...">`
/// row at all is always unlocked.
#[must_use]
pub fn grid_slot_is_unlocked(
    grids: &[race_campaign::Grid],
    shown: &std::ops::Range<usize>,
    slot: usize,
    records: &Store,
    title: &str,
    tiers: &race_campaign::MedalTiers,
) -> bool {
    let Some(grid) = grids.get(shown.clone()).unwrap_or(&[]).get(slot) else {
        return false;
    };
    let medal_of = campaign_medal_of(records, title, tiers);
    if !grid.locked || grid.points_earned(tiers, &medal_of) > 0 {
        return true;
    }
    match grid.unlock_grid.as_deref() {
        Some(target) => race_campaign::grid_points_met(grids, tiers, target, &medal_of),
        None => true,
    }
}

/// `Cell Selection` over `cells`: the medals and rungs kept under `campaign_title`, and the best
/// run kept under `title` as `Campaign record`.
#[must_use]
pub fn cell_selection(
    cells: Vec<race_campaign::Cell>,
    records: &Store,
    title: &str,
    campaign_title: &str,
    tiers: &race_campaign::MedalTiers,
) -> CellSelection {
    let medal_of = campaign_medal_of(records, campaign_title, tiers);
    let by_name = cells.clone();
    CellSelection::with_medals_and_records(cells, &medal_of, &|name| {
        saved_record_centiseconds(&by_name, records, title, name)
    })
    .with_difficulty(&|name| {
        records
            .campaign_medal(campaign_title, name)?
            .best_difficulty
            .map(to_campaign_difficulty)
    })
    .with_tiers(tiers.clone())
}

/// The rung a `Cell Selection` opens on: the rung the player last browsed to
/// on this title's campaign if there is one, else the title's fresh-profile
/// default. HD/Fury's default is `Easy`, not Pulse's `Medium` - see
/// `CellSelection::difficulty`'s own doc for the
/// RPCS3 measurement.
#[must_use]
pub fn with_opening_difficulty(
    model: CellSelection,
    records: &oag_records::Store,
    campaign_title: &str,
    is_hd: bool,
) -> CellSelection {
    if let Some(saved) = records.campaign_difficulty(campaign_title) {
        model.with_default_difficulty(to_campaign_difficulty(saved))
    } else if is_hd {
        model.with_default_difficulty(race_campaign::Difficulty::Easy)
    } else {
        model
    }
}

/// `Line5`'s own value - `Cell_SavedRecord`, in centiseconds, or zones for a Zone cell. Read off
/// the general per-track/mode/class [`oag_records::Store`] rather
/// than a per-cell store this build does not keep (see
/// [`CellSelection::records`]'s own doc): a campaign
/// race already folds into that same table, keyed by the cell's own
/// track/mode/class, so it is the closest available reading of "this
/// cell's own saved best" without inventing a new store. **Time Trial**
/// reads `best_total_ticks` (a finished race's own total time, the
/// quantity `docs/ui/campaign-screens.md`'s own live playthrough found
/// under `Campaign record` after a first attempt); **Speed Lap** reads
/// `best_lap_ticks` (its only meaningful quantity - it never finishes).
/// **Zone** reads the best zone of the circuit across classes. Every other mode answers
/// `None`: `Race`'s own record is a position, not a time, and `Elimination` has no kill
/// count in [`oag_records::Record`] to read.
fn saved_record_centiseconds(
    cells: &[race_campaign::Cell],
    records: &oag_records::Store,
    title: &str,
    cell_name: &str,
) -> Option<i64> {
    let cell = cells.iter().find(|cell| cell.name == cell_name)?;
    let mode = race_mode_for_cell(cell.mode.clone())?;
    if mode == oag_race::Mode::Zone {
        // A count, not a time: the cell screen words it `<n> ZONES`.
        let zones = records.zone_best(title, cell.track.as_deref()).zones;
        return (zones > 0).then_some(i64::from(zones));
    }
    let key = oag_records::Key::new(title, cell.track.as_deref(), mode.name(), &cell.class);
    let record = records.get(&key)?;
    let ticks = match mode {
        oag_race::Mode::TimeTrial => record.best_total_ticks,
        oag_race::Mode::SpeedLap => record.best_lap_ticks.map(u64::from),
        _ => None,
    }?;
    Some(i64::try_from(ticks * 100 / 60).unwrap_or(i64::MAX))
}

/// `Cell Selection`'s cursor: **one `(x, y)` slot shared by every grid**, not a
/// memory per grid.
///
/// **Measured** (PPSSPP, `pulse-psp-usa.chd`, two boots,
/// `docs/ui/campaign-screens.md`'s "Where the cursor lives"): the original
/// keeps the cursor as the `Selector` widget's own `(x, y)` and re-resolves it
/// by the *current* grid's name on entry. Left on `grid0_3_2`, entering `grid1`
/// lands on `grid1_3_2`, not on `grid1`'s first-unlocked default; left on
/// `grid1_3_1`, entering `grid0` lands on `grid0_3_1`, not on the `grid0_3_2`
/// it was last left on. The slot is kept only when the new grid has a cell
/// there that **shows no lock glyph** - the rule the screen draws with
/// (`Locked` set, no medal of its own, no medalled hex neighbour), which is
/// the original's own tile-flag test on the lock layer: a play-unlocked cell
/// (`Locked` still 1, glyph hidden by a medalled neighbour) keeps the cursor,
/// a glyph-visible one falls to the first-unlocked default (`grid0_2_2` into
/// `grid1`, and `grid0_2_1` back into `grid0` itself, both measured). It also survives
/// leaving the campaign altogether, which is why the session holds it rather
/// than one screen.
///
/// **Chosen, not measured**: that HD/Fury's own `Cell Selection` (which shares
/// the desktop's screens) behaves the same way - only Pulse PSP was observed.
///
/// **Kept across launches, ours, not the original's**: the slot and the grid
/// `Grid Selection` was last on live in the records store per campaign
/// ([`oag_records::CampaignCursor`]), so the same holds after a
/// relaunch. The original's slot lives in the screen object, which a reboot
/// resets; whether its `Grid Selection` index survives leaving the campaign
/// is not measured, and ours keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellCursor(oag_records::CampaignCursor);

impl CellCursor {
    /// The position a campaign's screens last closed on.
    pub fn kept(kept: oag_records::CampaignCursor) -> Self {
        Self(kept)
    }

    /// Notes `grid` as the one `Grid Selection` last stood on.
    pub fn set_grid(&mut self, grid: &str) {
        if self.0.grid.as_deref() != Some(grid) {
            self.0.grid = Some(grid.to_string());
        }
    }

    /// The kept grid's absolute index in `grids`, when it is there and in
    /// `range`; a grid a mod campaign dropped answers `None` (the default).
    pub fn grid_in<'a>(
        &self,
        mut names: impl Iterator<Item = &'a str>,
        range: &std::ops::Range<usize>,
    ) -> Option<usize> {
        let kept = self.0.grid.as_deref()?;
        names
            .position(|name| name == kept)
            .filter(|at| range.contains(at))
    }

    /// What to write back to the store.
    pub fn into_kept(self) -> oag_records::CampaignCursor {
        self.0
    }

    /// Records `model`'s selected cell's slot as the cursor. A cell whose
    /// name carries no `(x, y)` leaves the slot as it was.
    pub fn remember(&mut self, model: &CellSelection) {
        if let Some(slot) = model.selected().and_then(|cell| cell.grid_coords()) {
            self.0.slot = Some(slot);
        }
    }

    /// Moves `model`'s cursor to the cell at the remembered slot, when this
    /// grid has one and it shows no lock glyph; otherwise a no-op, which
    /// keeps `CellSelection::new`'s first-unlocked default.
    pub fn restore(&self, model: &mut CellSelection) {
        let Some(slot) = self.0.slot else {
            return;
        };
        let Some(target) = model
            .cells()
            .iter()
            .find(|cell| cell.grid_coords() == Some(slot))
            .map(|cell| cell.name.clone())
        else {
            return;
        };
        let before = model.selected().map(|cell| cell.name.clone());
        model.select_by_name(&target);
        if model.selected_is_locked()
            && let Some(before) = before
        {
            model.select_by_name(&before);
        }
    }
}
