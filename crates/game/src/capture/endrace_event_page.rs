//! `--menu-page endrace-summary[-pass|-elite|-fail][@SECONDS][+TOTAL] --event NAME` on a title
//! whose results screen has a group for a 2048 event (Omega): the event raced, its real XP,
//! and the verdict the suffix chooses in place of the race's own.

use anyhow::{Context, Result};
use oag_ui::frontend::Draw;
use oag_ui_screens::endrace::hd::{Chrome, EventLayouts, EventPage, hd_event_results_draw_list};

use super::endrace_touch_page::{TouchPage, chosen};
use crate::endrace::touch::{finished_event, summary, xp_result};

/// What [`draw`] reads off the capture.
pub(super) struct Sources<'a> {
    pub(super) race: &'a oag_raceplay::Options,
    pub(super) event: Option<&'a str>,
    pub(super) title: &'static oag_title::Title,
    pub(super) strings: &'a oag_ui::language::StringTable,
    pub(super) grid: [f32; 2],
    pub(super) globals: &'a [(&'a str, &'a str)],
    pub(super) skin: &'a oag_ui::menu::Skin,
    pub(super) frame: &'a oag_ui::menu::Frame,
}

/// The page, over a sheet grown from `base` with the screen's own textures.
pub(super) fn draw(
    kind: TouchPage,
    groups: oag_title::EventGroups,
    archives: &mut oag_assets::Archives,
    base: &mut oag_hud::sprite::Sheet,
    from: &Sources<'_>,
) -> Result<Vec<Draw>> {
    let faces = oag_ui_screens::picker::FaceScales::default();
    let mut screens = crate::endrace::load(
        archives,
        from.strings,
        faces,
        from.grid,
        base,
        from.globals,
        from.title,
    )?;
    crate::endrace::event::apply(
        &mut screens,
        archives,
        from.strings,
        faces,
        from.grid,
        from.globals,
        groups,
    )?;
    let name = from
        .event
        .context("an event's results page needs --event NAME")?;
    let finished = finished_event(from.race, name, 30_000, kind.prior_xp(), None)?;
    let xp = finished
        .xp
        .and_then(|(banked, ranks)| xp_result(banked, &ranks, from.strings));
    let facts = kind.tier().map_or(finished.facts, chosen);
    let mut model = summary(&facts, from.strings, xp);
    // A chosen fail banks no pass bonus, which the real race may have.
    if kind.tier() == Some(None)
        && let Some(xp) = &mut model.xp
    {
        xp.event_total -= xp.bonus_xp;
        xp.total_after -= xp.bonus_xp;
        xp.bonus_xp = 0;
    }
    let ticks = if kind.ticks() > 0 {
        kind.ticks()
    } else {
        model.xp.as_ref().map_or(0, |xp| xp.counted_ticks()) + 1
    };
    let results = oag_ui_screens::endrace::FieldResults {
        detonator: None,
        zone_run: None,
        lap_table: None,
        loyalty: None,
        headline: oag_ui_screens::endrace::Headline::Position(1),
        rows: Vec::new(),
    };
    *base = screens.sprites;
    let sprites = &*base;
    Ok(hd_event_results_draw_list(
        &results,
        EventPage {
            summary: &model,
            ticks,
        },
        EventLayouts {
            race: &screens.results,
            total: screens
                .event_total
                .as_ref()
                .context("the event's total face did not read")?,
        },
        Chrome {
            skin: from.skin,
            frame: from.frame,
            strings: from.strings,
            backdrop: None,
            race_behind: false,
        },
        &|src| sprites.get(src),
    )
    .flatten())
}
