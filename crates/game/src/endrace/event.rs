//! The results screen as a 2048 campaign event shows it, on a title whose screen serves both
//! kinds of race (Omega; `oag_title::EventGroups`).

use anyhow::{Context, Result};
use oag_ui::language::StringTable;
use oag_ui_screens::endrace::Layout;
use oag_ui_screens::picker::FaceScales;

use super::EndRaceScreens;

/// The pictures of the event's own blocks, by widget name; the screen's other images stay as
/// the race reading left them.
const EVENT_IMAGES: [&str; 2] = ["PostRaceMedal", "RankItem"];

/// Re-reads `screens`' `EndRace Results` as a 2048 event shows it: the race reading's results
/// layout becomes the XP-counting face and [`EndRaceScreens::event_total`] the total face.
///
/// # Errors
///
/// A missing or unreadable screen file, or one without `EndRace Results`.
pub fn apply(
    screens: &mut EndRaceScreens,
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
    groups: oag_title::EventGroups,
) -> Result<()> {
    let entry = oag_hd::endrace::SCREEN_ENTRY;
    let blob = archives
        .read_name(entry)
        .with_context(|| format!("reading {entry}"))?;
    let xml = String::from_utf8(blob).context("EndRace_Definition.xml is not UTF-8")?;
    let face = |hidden: &str| -> Result<Layout> {
        let mut names = groups.omitted.to_vec();
        names.push(hidden);
        let cut = oag_ui::screen::without_named_elements(&xml, &names);
        let parsed =
            oag_ui::screen::Screens::from_xml_with_fallback_globals(&cut, fallback_globals);
        let mut layout = Layout::read_authored(
            &parsed,
            "EndRace Results",
            strings,
            faces,
            grid,
            oag_hd::endrace::AUTHORED_GRID,
        )
        .context("EndRace Results is not on this screen")?;
        layout.read_mini_texts(&cut, &parsed, strings);
        Ok(layout)
    };
    let race = face(groups.total_face)?;
    let total = face(groups.race_face)?;

    let mut wanted: Vec<&str> = vec![oag_ui_screens::campaign::hd::cell_brackets::SRC];
    for image in race.screen.images.iter().chain(&total.screen.images) {
        let named = image
            .name
            .as_deref()
            .is_some_and(|name| EVENT_IMAGES.contains(&name));
        if named && !wanted.contains(&image.src.as_str()) {
            wanted.push(&image.src);
        }
    }
    let mut blobs = Vec::new();
    for src in wanted {
        if screens.sprites.get(src).is_some() {
            continue;
        }
        match crate::campaign::read_omega_texture(archives, src) {
            Ok(blob) => blobs.push((src.to_string(), blob)),
            Err(error) => log::warn!("{src}: {error} - the widget it is for draws nothing"),
        }
    }
    let mut report = Vec::new();
    screens.sprites = screens.sprites.extended(&blobs, &mut report);
    oag_raceplay::loader_log::lines(report.iter().map(|line| format!("endrace sprites {line}")));
    screens.results = race;
    screens.event_total = Some(total);
    Ok(())
}
