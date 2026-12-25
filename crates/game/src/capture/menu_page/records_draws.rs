//! The detail lines under a page's rows in a `--menu-page` still.

/// What the lines are drawn with: the skin, and the ink of the screen's own frame.
pub(super) struct Look<'a> {
    pub(super) skin: &'a oag_ui::menu::Skin,
    pub(super) frame_ink: Option<[f32; 4]>,
}

/// The RECORDS page's own live per-class table, as draws - empty off any
/// page but RECORDS, or while `model`'s own MODE/TRACK rows have not
/// resolved a track this capture's `tracks` list carries.
///
/// `crate::scoreboard::records_table` is the one function the live session
/// draws this same table through - see its own doc for why the track lookup
/// here (this capture's own boot-survey `tracks`, with no distinct Zone
/// list) can differ from `Shell::tracks_for(mode)` without the two pages
/// ever disagreeing about anything they both can answer. `oag_ui_screens::prompt::
/// record_row_draw` is the same drawing half `crate::menu_stage::MenuStage::
/// render` calls for the live session, so a row's position here matches a
/// live one for the same `model` state (`Menu::visible_rows`, `Menu::scroll`).
pub(super) fn records_draws(
    model: &oag_ui::menu::Menu,
    look: Look<'_>,
    title: &'static oag_title::Title,
    tracks: &[oag_raceplay::catalogue::Track],
    records: &oag_records::Store,
    mods: &[crate::mods::Listing],
    strings: &oag_ui::language::StringTable,
) -> Vec<oag_ui::frontend::Draw> {
    let Look { skin, frame_ink } = look;
    let entry = |_mode, track_id: &str| {
        tracks
            .iter()
            .find(|track| track.id == track_id)
            .map(oag_raceplay::catalogue::Track::entry_name)
    };
    let Some(rows) = crate::scoreboard::records_table(model, title, records, strings, entry)
        .or_else(|| crate::mods::table_for(model, mods, strings))
    else {
        return Vec::new();
    };
    rows.iter()
        .enumerate()
        .flat_map(|(index, (label, value))| {
            let banded = crate::scoreboard::lines_are_banded(&model.page().id);
            let back = banded.then(|| oag_ui_screens::prompt::record_row_back(model, skin, index));
            back.into_iter()
                .chain(oag_ui_screens::prompt::record_row_draw(
                    model,
                    skin,
                    index,
                    label,
                    value,
                    skin.detail_color(frame_ink, banded),
                ))
        })
        .collect()
}
