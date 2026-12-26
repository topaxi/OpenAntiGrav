//! Pulse's `Grid Selection` and `Cell Selection` off the disc ([`crate::campaign`] draws them),
//! and the footer every title's campaign screens share. The grids themselves are
//! `oag_raceplay::campaign::read_grids`'s.

use anyhow::{Context, Result};
use oag_hud::sprite::Sheet;
use oag_ui::language::StringTable;

use crate::campaign::Layout;
use crate::picker::FaceScales;

/// Both screens, their footer and the sheet they draw from.
#[derive(Debug)]
pub struct PulseScreens {
    pub grid_layout: Layout,
    pub cell_layout: Layout,
    /// `Cell Help`, over `Cell Selection`; `None` where the file authors none.
    pub cell_help: Option<Layout>,
    pub nav_legend: Option<crate::campaign::footer::NavigationLegend>,
    pub ticker: Option<crate::campaign::footer::TickerLayout>,
    /// `base` with the hex grid's textures added.
    pub sprites: Sheet,
    /// The sheet's lines for the caller's loader log.
    pub report: Vec<String>,
}

/// `Data\Plugins\PI001\GUI\CellMode_Definition.xml` - the file Pulse's own
/// `Grid Selection` and `Cell Selection` are authored in. See
/// [`oag_hd::campaign::SCREEN_ENTRY`] for Wipeout HD/Fury's own copy, at a
/// different path and a different authored resolution - [`read_pulse`] picks
/// between the two by `title`, the same way the rest of this crate picks a
/// title's tables. A source that carries neither is [`read_pulse`]'s `Err` case.
pub const SCREEN_ENTRY: &str = r"Data\Plugins\PI001\GUI\CellMode_Definition.xml";

/// The two hex textures both of Pulse's screens draw from, neither of which
/// is part of `Skin.xml`'s own front-end sheet - see [`read_pulse`]'s own
/// extension step. [`oag_hd::campaign::HEX_TEXTURES`]/`OTHER_TEXTURES` are
/// HD's own, five and three respectively rather than two, since HD layers a
/// fourth hex texture (`Bg_x_y`) under Pulse's three.
const HEX_TEXTURES: [&str; 2] = [
    r"Data\FE\Images\hex_filled.mip",
    r"Data\FE\Images\hex_outline.mip",
];

/// A campaign's footer legend and tip ticker: both live on the front-end
/// root (`front_end_root` - `Data\Plugins\PI001\GUI\Skin.xml`,
/// [`oag_pulse::names::FRONTEND_ROOT`], on Pulse; `Data\Plugins\Frontend\Gui\Skin.xml`,
/// [`oag_hd::frontend::names::FRONTEND_ROOT`]/[`oag_omega::frontend::names::FRONTEND_ROOT`],
/// on Wipeout HD/Fury and Omega), not on `CellMode_Definition.xml` - a
/// second, small archive read and parse alongside the screen's own, since
/// neither [`oag_ui::screen::Screens::collect_widgets`] nor this crate's
/// existing `Screens` value for that file (`Shell::screens`, already merged
/// with every `LoadXML` include) keeps the raw node tree
/// [`crate::campaign::footer`] needs. `oag_tables::fexml::text` reads
/// either encoding this file comes in - Pulse's own dictionary-shortened
/// copy or Wipeout HD/Fury and Omega's plain UTF-8 one - so this needs no
/// dispatch of its own, unlike HD's screen-XML read. Errors are logged and treated as "not authored" rather
/// than failing the whole campaign screen over a footer.
pub fn read_footer(
    archives: &mut oag_assets::Archives,
    front_end_root: &str,
    strings: &StringTable,
    fallback_globals: &[(&str, &str)],
) -> (
    Option<crate::campaign::footer::NavigationLegend>,
    Option<crate::campaign::footer::TickerLayout>,
) {
    let blob = match archives.read_name(front_end_root) {
        Ok(blob) => blob,
        Err(error) => {
            log::warn!(
                "{front_end_root}: {error:#} - the footer's Confirm/Back legend and tip ticker draw nothing"
            );
            return (None, None);
        }
    };
    let xml = match oag_tables::fexml::text(&blob) {
        Ok(xml) => xml,
        Err(error) => {
            log::warn!(
                "expanding {front_end_root}: {error:#} - the footer's Confirm/Back legend and tip ticker draw nothing"
            );
            return (None, None);
        }
    };
    let globals =
        oag_ui::screen::Screens::from_xml_with_fallback_globals(&xml, fallback_globals).globals;
    let root = oag_ui::screen::parse(&xml);
    let nav_legend = crate::campaign::footer::NavigationLegend::read(&root, &globals, strings);
    let ticker = crate::campaign::footer::TickerLayout::read(&root, &globals);
    (nav_legend, ticker)
}

/// The ticker's messages: `name`'s `PI_News` rows ([`oag_title::FrontEnd::news`]), empty with a
/// report line when the title names none or the file will not read.
#[must_use]
pub fn read_news(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
) -> crate::news::Feed {
    let feed = |items| crate::news::Feed {
        title: title.name.to_string(),
        items,
    };
    let Some(name) = title.front_end.and_then(|front_end| front_end.news) else {
        return feed(Vec::new());
    };
    let xml = archives
        .read_name(name)
        .map_err(|error| format!("{error:#}"))
        .and_then(|blob| oag_tables::fexml::text(&blob).map_err(|error| format!("{error:#}")));
    match xml {
        Ok(xml) => {
            let items = crate::news::parse(&xml);
            log::debug!("footer ticker: {} messages from {name}", items.len());
            feed(items)
        }
        Err(error) => {
            log::warn!("{name}: {error} - the footer ticker has no messages");
            feed(Vec::new())
        }
    }
}

/// Reads [`SCREEN_ENTRY`] and what it draws with. `fallback_globals` are the front-end root's,
/// which the file's own `FEGlobals->` references need: without them `Outline_x_y`'s
/// `i="FEGlobals->CM_HEX_Outline"` never resolves and the hex outline draws opaque white instead
/// of its authored translucent teal.
///
/// # Errors
///
/// A missing or unreadable entry, or a file without one of the two screens.
pub fn read_pulse(
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    base: &Sheet,
    fallback_globals: &[(&str, &str)],
    title: &'static oag_title::Title,
) -> Result<PulseScreens> {
    let blob = archives
        .read_name(SCREEN_ENTRY)
        .with_context(|| format!("reading {SCREEN_ENTRY}"))?;
    let xml = oag_tables::fexml::text(&blob).context("expanding CellMode_Definition.xml")?;
    let screens = oag_ui::screen::Screens::from_xml_with_fallback_globals(&xml, fallback_globals);
    let grid_layout = Layout::read(&screens, "Grid Selection", strings, faces, grid)
        .context("Grid Selection is not on this screen")?;
    let cell_layout = Layout::read(&screens, "Cell Selection", strings, faces, grid)
        .context("Cell Selection is not on this screen")?;
    // `None` rather than an error: `Cell Help`'s own overlay is a bonus
    // screen, not one either caller has ever required to exist the way the
    // two selection screens above are.
    let cell_help = Layout::read(&screens, "Cell Help", strings, faces, grid);

    let (nav_legend, mut ticker) = read_footer(
        archives,
        oag_pulse::names::FRONTEND_ROOT,
        strings,
        fallback_globals,
    );
    if let Some(ticker) = ticker.as_mut() {
        ticker.news = read_news(archives, title);
    }

    let mut blobs = Vec::new();
    for src in HEX_TEXTURES {
        // `oag_pulse::read_image`, not `archives.read_name` - this source's
        // compiled texture container is not always the declared `.mip`
        // (`Texture_FindOrLoad` rewrites to `.pct` on the PS2 build; see that
        // function's own doc). `hex_bg.mip`/`hex_bg.pct` already needed this
        // for the selection screens' own hex tile
        // (`docs/ui/selection-screens.md`'s "The hex grid is a 32x16 tile");
        // these two names went through the archive directly instead and so
        // never got the same rewrite, which is why the PS2 campaign grid
        // drew its lock icons with no hex cell under them at all where the
        // PSP draws both.
        match oag_pulse::read_image(archives, src) {
            Ok(blob) => blobs.push((src.to_string(), blob)),
            Err(error) => log::warn!("{src}: {error:#} - the hex grid draws without it"),
        }
    }
    let mut report = Vec::new();
    let sprites = base.extended(&blobs, &mut report);

    Ok(PulseScreens {
        grid_layout,
        cell_layout,
        cell_help,
        nav_legend,
        ticker,
        sprites,
        report,
    })
}
