//! What a race load shows on a console: the desktop's loading screen as it stands once it has
//! faded in, as the tip card of a title that authors one or the frame art of one with a layout
//! file. A port paints it once and then loads, so it has no wave and no bar.

use oag_assets::Archives;
use oag_hud::loading_layout::LoadingLayouts;
use oag_hud::sprite::Sheet;
use oag_title::Title;
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui_screens::loading::layout::{Art, still};
use oag_ui_screens::loading::pictures::argb;
use oag_ui_screens::loading::tip_card::{self, ShownTip, TipRace};

/// One picture: its draws, the sheet its sprites are in, and the grid both are laid out on.
pub struct Still {
    pub list: Vec<Draw>,
    pub sheet: Sheet,
    pub grid: (f32, f32),
}

/// The source's archives with this build's own layout files in them.
///
/// # Errors
///
/// The source does not open.
pub fn archives(source: &str, title: &'static Title) -> Result<Archives, String> {
    Ok(Archives::open(source, title)
        .map_err(|e| format!("the disc: {e}"))?
        .with_fallback(oag_source::layers::fallback_layer()))
}

/// What a tip card is built from besides the source.
pub struct Tip<'a> {
    pub strings: &'a StringTable,
    pub race: &'a TipRace,
    /// The load's own seed; never the race's.
    pub seed: u64,
    /// The `Default` face, which wraps the body.
    pub body: &'a Atlas,
    /// The `Title` face, which wraps the help line.
    pub title_face: &'a Atlas,
    /// [`tip_card::ground_of`] over every picture, for a screen taller than the card; empty
    /// for one of its shape.
    pub ground: Vec<[u8; 4]>,
    /// The screen's size.
    pub viewport: (f32, f32),
}

/// The card of the tip this load shows, reading its picture alone.
///
/// # Errors
///
/// The title authors no tip card, or the tip file does not read.
pub fn tip(archives: &mut Archives, title: &Title, ask: Tip<'_>) -> Result<Still, String> {
    let wave = title.loading.and_then(|loading| loading.wave);
    let (path, card) = wave
        .and_then(|wave| Some((wave.tips, wave.card?)))
        .ok_or("the title authors no tip card")?;
    let xml = tip_card::read_xml(archives, path)?;
    let set = tip_card::set(&xml, card, archives.layout.platform, ask.strings);
    let at = set.pick(ask.race, ask.seed).ok_or("no tip fits the race")?;
    let mut blobs = vec![None; set.tips.len()];
    let shown = &set.tips[at];
    if let Some(entry) = &shown.image {
        blobs[at] = tip_card::read_picture(archives, &shown.name, entry);
    }
    set.pictures.give(blobs, ask.ground);
    let (shown, sheet) = ShownTip::of(&set, at, ask.race, ask.body, ask.title_face)
        .ok_or("the tip does not lay out")?;
    let mut list = shown.draw_list(1.0);
    shown.fit(&mut list, (0.0, 0.0, ask.viewport.0, ask.viewport.1));
    let grid = shown.space().size;
    Ok(Still {
        list,
        sheet: sheet.unwrap_or_default(),
        grid,
    })
}

/// The frame art of a title with a layout file: `blobs` holds its pictures under the layout's
/// names, `globals` the front end's colours.
///
/// # Errors
///
/// The title names no layout, the file does not read, or it has no race load.
pub fn art(
    archives: &mut Archives,
    title: &Title,
    mode: &str,
    blobs: &[(String, Vec<u8>)],
    globals: &[(String, String)],
) -> Result<Still, String> {
    let entry = title
        .loading
        .and_then(|loading| loading.layout)
        .ok_or("the title authors no loading layout")?;
    let text = archives
        .read_name(entry)
        .map_err(|e| format!("{entry}: {e}"))?;
    let layouts = LoadingLayouts::parse(&String::from_utf8_lossy(&text))
        .map_err(|e| format!("{entry}: {e}"))?;
    let [width, height] = [480.0, 272.0];
    let layout = layouts
        .for_race(mode, width / height, true)
        .ok_or_else(|| format!("{entry}: no layout for this race"))?;
    let mut notes = Vec::new();
    let sheet = Sheet::build_replaced(blobs, Vec::new(), &mut notes);
    let list = still(
        layout,
        |role| {
            let placed = sheet.get(role)?;
            let (width, height) = (placed.width as f32, placed.height as f32);
            Some(Art {
                uv: placed.sheet_rect([0.0, 0.0, width, height]),
                size: Some([width, height]),
            })
        },
        |role| {
            role.and_then(|role| role.strip_prefix('@'))
                .and_then(|name| globals.iter().find(|(key, _)| key == name))
                .and_then(|(_, value)| argb(value))
                .unwrap_or([0.0; 4])
        },
    );
    let grid = (layout.grid[0], layout.grid[1]);
    Ok(Still { list, sheet, grid })
}
