//! What the boot hands a freshly built `Frontend` beyond its screens.

use oag_ui::frontend::{CampaignEvents, ExtraTile, Frontend, TeamRating, Tier};

/// Sets the skin, the face scales (only where they were measured - see
/// `load_shell`'s own gate), the picker's row pitch and the 2048 tables.
pub(super) fn apply(
    frontend: &mut Frontend,
    menu_skin: &'static oag_title::MenuSkin,
    (face_scales, line_height, picker_from_loaded_faces): (&[(String, f32)], f32, bool),
    (campaign_events, extra_tiles, tiers, team_ratings): (
        CampaignEvents,
        Vec<ExtraTile>,
        Vec<Tier>,
        Vec<TeamRating>,
    ),
    (serial, title, platform): (Option<&str>, &'static oag_title::Title, oag_title::Platform),
) {
    frontend.set_menu_skin(menu_skin);
    if let Some(notice) = title.front_end.and_then(|front| front.boot.storage_warning) {
        frontend.set_save_notice(notice, platform == oag_title::Platform::Ps2);
    }
    if !face_scales.is_empty() {
        frontend.set_face_scales(face_scales.to_vec(), line_height);
    }
    if picker_from_loaded_faces {
        frontend.set_picker_line_height(line_height);
    }
    if !campaign_events.is_empty() {
        frontend.set_campaign(campaign_events.shown);
        frontend.set_campaign_unshown(campaign_events.unshown);
    }
    if !extra_tiles.is_empty() {
        frontend.set_extra_tiles(extra_tiles);
    }
    let hub = title
        .pause_menu
        .and_then(|pause| pause.layout)
        .and_then(|layout| layout.touch)
        .and_then(|touch| touch.hub);
    if hub.is_some() {
        frontend.set_options_page(oag_ui_screens::options_hub::BASE);
    }
    frontend.set_tiers(tiers);
    frontend.set_team_ratings(team_ratings);
    let hidden = title
        .front_end
        .map_or(&[][..], |front| front.manual_hidden_serials);
    frontend.set_release_serial(serial, hidden);
    frontend.set_hd_roster(title.race.guest_roster);
}
