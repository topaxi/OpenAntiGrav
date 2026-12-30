//! What a race load shows on a console: the desktop's loading screen as it stands once it has
//! faded in, as the tip card of a title that authors one or the frame art of one with a layout
//! file. A port paints it once and then loads, so it has no wave and no bar.

use std::path::Path;

use oag_assets::Archives;
use oag_hud::sprite::Sheet;
use oag_race::Mode;
use oag_title::Title;
use oag_title::loading::{Picture, PictureSource};
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui_screens::loading::layout::{Art, Frame, Image, still};
use oag_ui_screens::loading::pictures::{self, argb};
use oag_ui_screens::loading::tip_card::{self, GameKind, ShownTip, TipRace};

/// One picture: its draws, the sheet its sprites are in, and the grid both are laid out on.
pub struct Still {
    pub list: Vec<Draw>,
    pub sheet: Sheet,
    pub grid: (f32, f32),
}

// Pure's layout file, read by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/pure_loading.rs"));

/// Where a title names the file [`PURE`] was read from.
const PURE_ENTRY: &str = r"Data\XML\LoadingScreen_Pure.toml";

/// The colours Pulse's card carries down a screen taller than itself, which a converter works
/// out from every tip's picture: in the folder, beside `disc/`.
pub const GROUND_FILE: &str = "loading/ground.rgba";

/// Where a converter puts a picture that stands in the disc's program, which a folder is not
/// meant to hold.
#[must_use]
pub fn picture_file(asset: &str) -> String {
    format!("loading/{asset}.mip")
}

const CONVERT_AGAIN: &str = "the folder holds no loading screen, convert it again";

/// Where a load's pictures are.
pub enum From<'a> {
    /// A disc image.
    Disc(&'a str),
    /// A converted folder, whose [`GROUND_FILE`] and [`picture_file`]s stand beside `disc/`.
    Folder(&'a Path),
}

/// What a load shows depends on, besides the source.
pub struct Ask<'a> {
    pub strings: &'a StringTable,
    /// The chosen language's English name.
    pub language: &'a str,
    pub mode: Mode,
    pub game: GameKind,
    /// The speed class's name.
    pub class: &'a str,
    /// The load's own seed; never the race's.
    pub seed: u64,
    /// The `Default` face, which wraps a tip's body.
    pub body: Option<&'a Atlas>,
    /// The `Title` face, which wraps a tip's help line.
    pub title_face: Option<&'a Atlas>,
    /// The front end's colours.
    pub globals: &'a [(String, String)],
    /// The screen's size.
    pub viewport: (f32, f32),
}

/// The screen of a race load, as `title` draws it.
///
/// # Errors
///
/// The title authors none, a file of it does not read, or a folder was converted without it.
pub fn screen(
    archives: &mut Archives,
    title: &Title,
    from: &From<'_>,
    ask: &Ask<'_>,
) -> Result<Still, String> {
    if title
        .loading
        .is_some_and(|loading| loading.layout.is_some())
    {
        let mut notes = Vec::new();
        let blobs = art_blobs(archives, title, from, ask.language, &mut notes)?;
        art(title, &blobs, ask.globals)
    } else {
        tip(archives, title, from, ask)
    }
}

/// The card of the tip this load shows, reading its picture alone.
fn tip(
    archives: &mut Archives,
    title: &Title,
    from: &From<'_>,
    ask: &Ask<'_>,
) -> Result<Still, String> {
    let wave = title.loading.and_then(|loading| loading.wave);
    let (path, card) = wave
        .and_then(|wave| Some((wave.tips, wave.card?)))
        .ok_or("the title authors no tip card")?;
    // A disc's screen is the card's own shape, so only a folder's takes a ground.
    let ground = match from {
        From::Disc(_) => Vec::new(),
        From::Folder(folder) => std::fs::read(folder.join(GROUND_FILE))
            .map_err(|_| CONVERT_AGAIN)?
            .chunks_exact(4)
            .map(|texel| [texel[0], texel[1], texel[2], texel[3]])
            .collect(),
    };
    let xml = tip_card::read_xml(archives, path)?;
    let set = tip_card::set(&xml, card, archives.layout.platform, ask.strings);
    let race = TipRace::of(ask.mode, ask.game, ask.class);
    let at = set.pick(&race, ask.seed).ok_or("no tip fits the race")?;
    let mut blobs = vec![None; set.tips.len()];
    let shown = &set.tips[at];
    if let Some(entry) = &shown.image {
        blobs[at] = tip_card::read_picture(archives, &shown.name, entry);
    }
    set.pictures.give(blobs, ground);
    let (Some(body), Some(title_face)) = (ask.body, ask.title_face) else {
        return Err("the menu holds no body or title face".into());
    };
    let (shown, sheet) =
        ShownTip::of(&set, at, &race, body, title_face).ok_or("the tip does not lay out")?;
    let mut list = shown.draw_list(1.0);
    shown.fit(&mut list, (0.0, 0.0, ask.viewport.0, ask.viewport.1));
    let grid = shown.space().size;
    Ok(Still {
        list,
        sheet: sheet.unwrap_or_default(),
        grid,
    })
}

/// `title`'s loading pictures that stand in an archive, or those that stand in the program.
fn wanted(title: &Title, in_program: bool) -> Vec<Picture> {
    title
        .loading
        .map_or(&[][..], |loading| loading.pictures)
        .iter()
        .filter(|picture| matches!(picture.source, PictureSource::Executable { .. }) == in_program)
        .copied()
        .collect()
}

fn art_blobs(
    archives: &mut Archives,
    title: &Title,
    from: &From<'_>,
    language: &str,
    notes: &mut Vec<String>,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let language = Some(language);
    match from {
        From::Disc(source) => {
            let every = title.loading.map_or(&[][..], |loading| loading.pictures);
            Ok(pictures::read(archives, source, every, language, notes))
        }
        From::Folder(folder) => {
            let mut blobs = pictures::read(archives, "", &wanted(title, false), language, notes);
            for picture in wanted(title, true) {
                let blob = std::fs::read(folder.join(picture_file(picture.asset)))
                    .map_err(|_| CONVERT_AGAIN)?;
                blobs.push((picture.asset.to_string(), blob));
            }
            Ok(blobs)
        }
    }
}

/// Reads what a load of any race may show in `language`, for a converter that records the
/// disc's reads. Where the title's card carries colours down a taller screen, returns them for
/// [`GROUND_FILE`].
///
/// # Errors
///
/// A file of the screen does not read.
pub fn read_every(
    archives: &mut Archives,
    title: &Title,
    strings: &StringTable,
    language: &str,
    notes: &mut Vec<String>,
) -> Result<Option<Vec<u8>>, String> {
    let wave = title.loading.and_then(|loading| loading.wave);
    if let Some((path, card)) = wave.and_then(|wave| Some((wave.tips, wave.card?))) {
        let xml = tip_card::read_xml(archives, path)?;
        let set = tip_card::set(&xml, card, archives.layout.platform, strings);
        let blobs: Vec<_> = set
            .tips
            .iter()
            .filter_map(|tip| tip_card::read_picture(archives, &tip.name, tip.image.as_ref()?))
            .collect();
        let ground = tip_card::ground_of(blobs.iter().map(Vec::as_slice));
        return Ok(Some(ground.concat()));
    }
    pictures::read(archives, "", &wanted(title, false), Some(language), notes);
    Ok(None)
}

/// The pictures of `title` that stand in the program of `source`, as the files a converter
/// writes. A converter reads them outside its recording, so the program is not copied.
#[must_use]
pub fn program_files(
    archives: &mut Archives,
    source: &str,
    title: &Title,
    notes: &mut Vec<String>,
) -> Vec<(String, Vec<u8>)> {
    pictures::read(archives, source, &wanted(title, true), None, notes)
        .into_iter()
        .map(|(asset, blob)| (picture_file(&asset), blob))
        .collect()
}

/// The frame art of a title with Pure's layout file: `blobs` holds its pictures under the
/// layout's names, `globals` the front end's colours.
fn art(
    title: &Title,
    blobs: &[(String, Vec<u8>)],
    globals: &[(String, String)],
) -> Result<Still, String> {
    let entry = title
        .loading
        .and_then(|loading| loading.layout)
        .ok_or("the title authors no loading layout")?;
    if entry != PURE_ENTRY {
        return Err(format!("{entry}: not a layout a console draws"));
    }
    let mut notes = Vec::new();
    let sheet = Sheet::build_replaced(blobs, Vec::new(), &mut notes);
    let list = still(
        &PURE,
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
    let grid = (PURE.grid[0], PURE.grid[1]);
    Ok(Still { list, sheet, grid })
}
