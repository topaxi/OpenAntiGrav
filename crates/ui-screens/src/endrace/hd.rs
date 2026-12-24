//! Wipeout HD/Fury's own `EndRace Results`/`EndRace Menu`/`EndRace Rewards` -
//! the same screen *names* Pulse authors, read off a completely different file
//! (`Data\Plugins\Frontend\Gui\EndRace_Definition.xml`,
//! [`oag_hd::endrace::SCREEN_ENTRY`]) at a completely different resolution
//! (1920x1080, not the PSP's 480x272) and a different widget vocabulary. See
//! `docs/formats/hd-endrace-screens.md` for the widget-by-widget read this
//! module draws off, and [`crate::campaign::hd`] for the sibling this mirrors
//! (Race Campaign's own HD extension, landed 2026-09-14).
//!
//! # What draws
//!
//! - **No front-end frame**: these screens sit on the race, as the original's do
//!   (`docs/ui/endrace-screens.md`, "HD's text, glyph and frame against the original").
//! - **`EndRace Results`**: the title, a headline, and the whole field's
//!   finishing order - `Grid{col}.{row}`, four columns by ten rows, of which
//!   only two are captioned at all (`GridHead1`/`GridHead2`, `IG_HUD_POS`/
//!   `IG_HUD_TIME`; the other two are the literal idstring `X`, width `0` -
//!   inert on the disc itself, not a gap this build introduces). The
//!   player's own row gets `GridHighlight` repositioned onto it, the same
//!   "authored default, overridden at the right row" idiom
//!   [`super::results_draw_list`]'s own `tablehighlight` handling already
//!   uses for Pulse.
//! - **`EndRace Menu`**: the applicable `<Block>` options, at their own
//!   authored positions - which is also how the disc keeps different modes'
//!   option sets from overlapping: `race_again`/`return_to_grid`/
//!   `return_to_menu`/`view_again` sit at three stacked `y`s
//!   (`235`/`285`/`335`) and [`super::menu_options`] never asks for more than
//!   one per `y`, so drawing each option at its own Block's position
//!   reproduces the stacking with no synthetic pitch of this crate's own.
//!   Each option draws as the Block it is - box, focus colour, blinking
//!   arrow - per [`hd_menu_draw_list`], and steps in screen order
//!   ([`hd_screen_order`]). This build's WATCH REPLAY is one more block under
//!   `view_again`, in that block's own look (`docs/ui/replays.md`, "The
//!   end-of-race row").
//!
//! # What does not, and why
//!
//! - **The forty `Grid{col}.{row}` cells author no real position at all** -
//!   every one reads `x="0" y="0"` in the file, a template the original
//!   fills in at layout time. **On a race the layout is the executable's**
//!   ([`RaceGrid`]: rows at `96 + 45 r`, columns at `40`/`200`/`545`, the
//!   frame stretched to a `487` bottom bar and the footer block hidden -
//!   `docs/ghidra/functions/ps3-hdfury-eu/endrace-results-grid.md`). On Time
//!   Trial / Speed Lap, whose fillers are unread, the rows keep this
//!   module's older geometry: the file's frame divided by
//!   [`oag_gameplay::MAX_SHIPS`] rows, **chosen, not measured**, with
//!   column `x` read off `GridHead1`/`GridHead2`.
//! - **The ship-badge column (`Gridi.{row}`, `.tga`) never draws.** Every
//!   copy of the file names the same one or two teams' badges for every
//!   race regardless of who is actually on the grid (`Data\Ships\Feisar\fe\miniBW.tga`
//!   repeated for both padding rows in `DATA02`) - a placeholder the
//!   original fills at runtime, the same shape as `Line1`'s own "race
//!   complete!" literal below. Wiring it needs a per-race texture read this
//!   pass does not attempt; left undrawn rather than showing every racer as
//!   the same ship. See `docs/formats/hd-endrace-screens.md`'s own Open
//!   section.
//! - **`Gridp.{row}` (`ER_PERFECT`), `GridStrikeThrough`, `MedalBlock` (a 3-D
//!   `<ImageModel>` trophy, not a 2-D image `oag_ui::screen` collects),
//!   `Target Title`/`RecordNotifyBlock` - none of these draw this pass. Every one is a real widget with no
//!   settled law behind its trigger, the same "not this pass" this project
//!   already leaves Pulse's own trophy model in - see
//!   [`super::Rewards`]'s module doc for the precedent.
//! - **`EndRace Podium` draws ([`hd_podium_draw_list`]) but is never entered by
//!   the live flow**: its entry is untraced. See [`podium`]'s module doc.
//! - **`EndRace Rewards` draws ([`hd_rewards_draw_list`]) but is never
//!   entered by the live flow**: the original never enters it either - no
//!   redirect on any copy of any screen file names it, and the executable
//!   registers no screen class for it. See that function's own doc.
//! - **`Line1`'s own placeholder ("race complete!", a literal `string=`, no
//!   `idstring=` at all) is not drawn verbatim.** [`hd_headline_text`]
//!   substitutes an idstring instead, reusing
//!   [`super::draw::headline_text`]'s table for `TimeTrial`/`SpeedLap`/
//!   `NoPosition` - **measured**, not chosen: `ER_TT_COM`/`ER_SL_COM`/
//!   `ER_SHIP_DES` are confirmed present, verbatim, in `DATA02`'s own
//!   `Data\Plugins\Languages\English\entries.xml` (the same table
//!   `EndRace Menu`'s own Blocks already corroborate for their five shared
//!   idstrings). `Headline::Position` is the one variant that table is
//!   wrong for: HD's own ordinal idstrings are `ER_1PLACE`..`ER_8PLACE`, not
//!   Pulse's `ER_1STP`..`ER_8STP` - see [`hd_headline_text`]'s own doc.
//!   Still **chosen, not measured, that HD fills this exact placeholder with
//!   an idstring lookup at all** - no capture confirms the mechanism, only
//!   the vocabulary a mechanism would draw from.
//! - **Online-only widgets never draw**: `DelayPostMsg` (`ONL_MSG_DELAYPOST`),
//!   the leaderboard cycle button (`RecordsCycleButton`/`RecordsCycle`,
//!   `ER_GLOB_REC`) and plain HD's `RetrievingRecords` (`FE_RETREC`, on the
//!   grid's first row) would resolve to real text with nothing behind them in
//!   this build.

mod lap_table;

use lap_table::LapGrid;
use oag_ui::frontend::{Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Layers, Picture, Skin};
use oag_ui::screen::{BlockWidget, Screen, Text, argb_to_rgba};

use super::draw::{fill_draw, format_ticks, headline_text, image_draw, medal_award_text};
use super::pointer::Target;
use super::{EndRaceMenu, FieldResults, HdRewards, Headline, Layout, MenuOption};

mod detonator;
mod podium;
use detonator::DetonatorGrid;
pub use podium::{HdPodium, PodiumSlot, hd_podium_draw_list};

#[cfg(test)]
mod tests;

/// The grid's own frame, all three numbers read off `GridSideBarL` inside
/// the `<Item OffsetX="375" OffsetY="368">` that positions the whole block -
/// see the module doc.
const GRID_ROW_AREA_TOP: f32 = 368.0 + 44.0;
const GRID_ROW_AREA_HEIGHT: f32 = 347.0;

/// One HD end-screen text: [`super::draw::text_draw`], except that `font="Title"` draws in the
/// screen title's own face and `font="buttons"` in the disc's button glyphs. HD's `default` is
/// the renderer's primary face, so everything else stays a plain text.
fn hd_text_draw(text: &Text, content: &str, layout: &Layout) -> Draw {
    let draw = super::draw::text_draw(text, content, layout);
    let role = match text.font.to_ascii_lowercase().as_str() {
        "title" => oag_ui::language::roles::TITLE,
        "buttons" => oag_ui::language::roles::BUTTONS,
        _ => return draw,
    };
    match draw {
        Draw::Text {
            x,
            y,
            scale,
            color,
            border,
            align,
            text,
            wrap_width,
        } => Draw::FacedText {
            role,
            x,
            y,
            scale,
            color,
            border,
            align,
            text,
            wrap_width,
        },
        other => other,
    }
}

/// A named [`Text`] on `screen` - what both the header captions and the
/// menu's own `<Block>` rows are read back as, since [`oag_ui::screen`]'s
/// `"block"` arm folds a `<Block>` into [`Screen::texts`] rather than a
/// vocabulary of its own. `None` when the name is not on this screen at all,
/// which every caller here treats as "draw nothing" rather than a panic -
/// the same tolerance a texture that will not resolve already gets.
fn find_text<'a>(screen: &'a Screen, name: &str) -> Option<&'a Text> {
    screen
        .texts
        .iter()
        .find(|text| text.name.as_deref() == Some(name))
}

/// The `Grid{col}.{row}` widget name a cell carries, e.g. `"Grid1.3"` ->
/// `(1, 3)`. Requires both halves to parse as plain digits, which is what
/// keeps this from matching `GridHead1`/`Gridp.0`/`Grid0.h` - none of those
/// have a numeric first segment.
fn grid_slot(name: &str) -> Option<(usize, usize)> {
    let rest = name.strip_prefix("Grid")?;
    let mut parts = rest.split('.');
    let col: usize = parts.next()?.parse().ok()?;
    let row: usize = parts.next()?.parse().ok()?;
    Some((col, row))
}

/// `Line1`'s own resolved text on HD - [`headline_text`] for every variant
/// but [`Headline::Position`], which HD's own English table names
/// differently from Pulse's: `ER_1PLACE`..`ER_8PLACE` (`"1ST PLACE"`), not
/// Pulse's `ER_1STP`..`ER_8STP` (`"1ST PLACE!"`, with the exclamation mark).
/// **Measured**, not assumed: read directly off `DATA02`'s own
/// `Data\Plugins\Languages\English\entries.xml` (confidence 95 - a direct
/// grep of the shipped table), which is also what confirms
/// [`Headline::TimeTrial`]/`SpeedLap`/`NoPosition`'s own idstrings
/// (`ER_TT_COM`/`ER_SL_COM`/`ER_SHIP_DES`) really are shared verbatim
/// between the two titles, not merely similar English - see the module doc.
fn hd_headline_text(headline: Headline, strings: &StringTable) -> Option<String> {
    if let Headline::Position(place) = headline {
        if !(1..=8).contains(&place) {
            return None;
        }
        return Some(strings.get_or_id(&format!("ER_{place}PLACE")).to_string());
    }
    headline_text(headline, strings)
}

/// A `Grid{col}.{row}` cell's own content - column `0` is place, column `1`
/// is the finish time, columns `2`/`3` are the disc's own inert `X`
/// placeholders (see the module doc) and never draw.
fn grid_cell_text(col: usize, row: usize, model: &FieldResults) -> Option<String> {
    let entry = model.rows.get(row)?;
    match col {
        0 => Some(entry.place.to_string()),
        1 => Some(
            entry
                .time_ticks
                .map_or_else(|| "-".to_string(), format_ticks),
        ),
        _ => None,
    }
}

/// A `Grid{col}.{row}` cell's own `x` - column 0 and 1's real, measured
/// position (`GridHead1`'s/`GridHead2`'s own `x`, read off the screen at
/// draw time rather than hand-transcribed), `None` for columns 2/3, which
/// never draw at all (see the module doc).
fn column_x(screen: &Screen, col: usize) -> Option<f32> {
    let name = match col {
        0 => "GridHead1",
        1 => "GridHead2",
        _ => return None,
    };
    find_text(screen, name).map(|text| text.x)
}

/// `EndRace Results`' draw list: the title, the headline, and the field's
/// own standings grid. See the module doc for what does and does not draw.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the same eight facts crate::endrace::results_draw_list takes"
)]
pub fn hd_results_draw_list(
    model: &FieldResults,
    layout: &Layout,
    skin: &Skin,
    frame: &Frame,
    strings: &StringTable,
    backdrop: Option<Picture>,
    race_behind: bool,
    sprites: &dyn Fn(&str) -> Option<Placed>,
) -> Layers {
    let mut layers = Layers::behind(skin, &frame.without_marks(), backdrop, race_behind);
    let screen = &layout.screen;
    let mut out = Vec::new();
    // Every person's row: one in a one-person race, one per seat in a split.
    let player_rows: Vec<usize> = model
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.player)
        .map(|(index, _)| index)
        .collect();
    let race = RaceGrid::of(model, screen);
    let lap_grid = model
        .lap_table
        .as_ref()
        .and_then(|table| LapGrid::of(table, screen));
    let detonator = model
        .detonator
        .as_ref()
        .and_then(|results| DetonatorGrid::of(results, screen));
    for fill in &screen.fills {
        // `0x00223f50`, the grid reset every mode's layout runs first,
        // hides `GridStrikeThrough` and nothing this build drives shows it
        // again - a struck-out row this build does not model.
        // `GridHighlight2` (Omega's copy alone) is the second bar of a shape this build
        // draws as one `GridHighlight` per player.
        if matches!(
            fill.name.as_deref(),
            Some("GridStrikeThrough" | "GridHighlight2")
        ) {
            continue;
        }
        if let Some(grid) = &detonator {
            out.extend(grid.fill(fill));
            continue;
        }
        if let Some(grid) = &lap_grid
            && grid.hides(fill.name.as_deref())
        {
            continue;
        }
        if fill.name.as_deref() == Some("GridHighlight")
            && let Some(grid) = &lap_grid
        {
            if let Some(y) = grid.highlight_y() {
                let mut moved = fill.clone();
                moved.y = y;
                out.push(fill_draw(&moved));
            }
            continue;
        }
        if let Some(race) = &race {
            if let Some(draw) = race.fill(fill, &player_rows) {
                out.extend(draw);
                continue;
            }
        } else if fill.name.as_deref() == Some("GridHighlight") {
            // Repositioned onto the player's own row - see the module doc,
            // and `super::results_draw_list`'s `tablehighlight` handling for
            // the identical idiom on Pulse. Drawn nowhere when this race
            // never placed the player at all (a field of one race that
            // never finished, say), which is honest rather than a guess.
            for &row in &player_rows {
                out.push(Draw::Fill {
                    rect: [
                        fill.x,
                        row_y(row),
                        fill.width.unwrap_or(0.0),
                        fill.height.unwrap_or(0.0),
                    ],
                    color: argb_to_rgba(fill.color),
                });
            }
            continue;
        }
        out.push(fill_draw(fill));
    }
    for image in &screen.images {
        // A record notice's logo goes over its box, which is drawn with the texts; only the
        // Detonator's has one drawn at all.
        if image
            .name
            .as_deref()
            .is_some_and(|n| n.starts_with("RecLogo"))
        {
            continue;
        }
        // Every image whose texture this pass chose not to load (the
        // ship-badge column, the target/medal art, the record-notify mode
        // icons) is skipped here for free: `sprites` simply has nothing to
        // give back for it. See the module doc for which those are and why.
        let Some(placed) = sprites(&image.src) else {
            continue;
        };
        out.push(image_draw(image, placed));
    }
    for text in &screen.texts {
        let name = text.name.as_deref().unwrap_or("");
        if let Some(grid) = &detonator
            && DetonatorGrid::owns(name)
        {
            if grid.shows_box(name)
                && let Some(block) = find_block(screen, name)
            {
                block_draw(block, None, None, 0.0, frame, layout, &mut out);
                out.extend(
                    screen
                        .images
                        .iter()
                        .filter(|image| image.name.as_deref() == Some("RecLogoD"))
                        .filter_map(|image| Some(image_draw(image, sprites(&image.src)?))),
                );
            } else if name == "RecValue" {
                out.push(hd_text_draw(text, &grid.record_text(strings), layout));
            } else if let Some((content, x, y)) = grid.cell(name, strings) {
                let mut positioned = text.clone();
                (positioned.x, positioned.y) = (x, y);
                out.push(hd_text_draw(&positioned, &content, layout));
            }
            continue;
        }
        if let Some(grid) = &lap_grid
            && let Some((col, row)) = grid_slot(name)
        {
            if let Some((content, x, y)) = grid.cell(col, row) {
                let mut positioned = text.clone();
                (positioned.x, positioned.y) = (x, y);
                if grid.best_row() == Some(row) {
                    positioned.color = 0xffff_ffff;
                }
                out.push(hd_text_draw(&positioned, &content, layout));
            }
            continue;
        }
        if let Some(grid) = &lap_grid
            && let Some((content, x, y)) = grid.total_cell(name, strings)
        {
            let mut positioned = text.clone();
            (positioned.x, positioned.y) = (x, y);
            out.push(hd_text_draw(&positioned, &content, layout));
            continue;
        }
        if let Some(grid) = &lap_grid
            && name.starts_with("GridHead")
        {
            if let Some(&(_, x, width, caption)) =
                lap_table::HEADS.iter().find(|(head, ..)| *head == name)
                && let Some(block) = find_block(screen, name)
            {
                let mut moved = block.clone();
                moved.x = grid.origin.0 + x;
                moved.width = width;
                let content = LapGrid::head_text(strings, caption);
                block_draw(
                    &moved,
                    Some((text, content.as_str())),
                    None,
                    0.0,
                    frame,
                    layout,
                    &mut out,
                );
            }
            continue;
        }
        if let Some((col, row)) = grid_slot(name)
            && let Some(race) = &race
        {
            let Some(content) = race_cell_text(col, row, model, strings) else {
                continue;
            };
            let mut positioned = text.clone();
            positioned.x = race.origin.0 + race.column_x(col);
            positioned.y = race.origin.1 + RACE_ROW_TOP + row as f32 * RACE_ROW_PITCH;
            if player_rows.contains(&row) {
                positioned.color = 0xffff_ffff;
            }
            out.push(hd_text_draw(&positioned, &content, layout));
            continue;
        }
        if let Some((col, row)) = grid_slot(name) {
            // Every `Grid{col}.{row}` cell is authored at `x="0" y="0"` (see
            // the module doc) - the position drawn here is computed, not the
            // widget's own parsed one, the same override
            // [`hd_results_draw_list`]'s own `GridHighlight` handling makes
            // for the same reason.
            let Some(content) = grid_cell_text(col, row, model) else {
                continue;
            };
            let Some(column_x) = column_x(screen, col) else {
                continue;
            };
            let mut positioned = text.clone();
            positioned.x = column_x;
            positioned.y = row_y(row);
            out.push(hd_text_draw(&positioned, &content, layout));
            continue;
        }
        // The column headers are `<Block>`s: drawn as their box with their
        // label inside it, which is what makes the white `POS`/`TIME`
        // readable at all. `GridHead3`/`GridHead4` are `width="0"` with the
        // placeholder label `X`, and `0x0022c068` hides both on a race.
        if let Some(race) = &race
            && let Some(&(_, x, width, caption)) =
                race.heads().iter().find(|(head, ..)| *head == name)
        {
            if let Some(block) = find_block(screen, name) {
                let mut moved = block.clone();
                moved.x = race.origin.0 + x;
                moved.width = width;
                let content = caption.map_or_else(
                    || text.string.clone().unwrap_or_default(),
                    |id| strings.get_or_id(id).to_string(),
                );
                block_draw(
                    &moved,
                    Some((text, content.as_str())),
                    None,
                    0.0,
                    frame,
                    layout,
                    &mut out,
                );
            }
            continue;
        }
        if matches!(name, "GridHead1" | "GridHead2") {
            if let Some(block) = find_block(screen, name)
                && let Some(content) = text.string.as_deref()
            {
                block_draw(
                    block,
                    Some((text, content)),
                    None,
                    0.0,
                    frame,
                    layout,
                    &mut out,
                );
            }
            continue;
        }
        if matches!(name, "GridHead3" | "GridHead4") {
            continue;
        }
        // The loyalty group's two `<Block>`s (`ER_LOY`, `IG_HUD_TOTAL`) author no
        // `name`, so they cannot be looked up the way the grid headers are: the
        // block sharing this text's position is its box, in `HD_Blue` behind the
        // white label. Drawn as the text alone they were white on the light panel.
        if name.is_empty()
            && let Some(block) = unnamed_block_at(screen, text)
        {
            if let Some(content) = text.string.as_deref() {
                block_draw(
                    block,
                    Some((text, content)),
                    None,
                    0.0,
                    frame,
                    layout,
                    &mut out,
                );
            }
            continue;
        }
        let content = match name {
            "ResultsTitle" if model.headline == Headline::Standings => strings
                .get("ER_TOUR_STAN")
                .map(str::to_owned)
                .or_else(|| text.string.clone()),
            "Line1" if model.headline == Headline::Standings => None,
            // A Zone Battle's board is headed `FINAL STANDINGS` in the original's frame.
            "ResultsTitle" if model.zone_battle() => strings
                .get("ER_FIN_STAN")
                .map(str::to_owned)
                .or_else(|| text.string.clone()),
            "Line1" if model.scored() && model.headline != Headline::Several => {
                scored_headline(model, strings)
            }
            "Line1" => hd_headline_text(model.headline, strings),
            // Online-only - see the module doc.
            "DelayPostMsg" | "RecordsCycleButton" | "RecordsCycle" | "RetrievingRecords" => None,
            // The Target/medal block and the loyalty block - real
            // literal/idstring text this build chose not to draw this
            // pass (see the module doc), which would otherwise leak
            // through the generic fallback arm below exactly the way
            // `ER_PERFECT` would if `Gridp.{row}` were not excluded too.
            "Target Title" | "Target0" | "Target1" | "Target2" | "Single Target" => None,
            // The loyalty block's final state. `loyalty1.2` is the ticker's
            // reason text and ends on `""`, so it draws nothing; with no
            // `loyalty` on the model the disc's placeholders stay hidden.
            "loyalty1.1" => model
                .loyalty
                .map(|loyalty| format!("{} {}", loyalty.award, strings.get_or_id("ER_POINTS"))),
            "loyalty2" => model.loyalty.map(|loyalty| loyalty.total.to_string()),
            "loyalty1.2" => None,
            // `Gridp.{row}` (`ER_PERFECT`) - not modelled, see the module
            // doc. Everything else (`ResultsTitle`, `GridHead1`/`2`,
            // `ControlTextConfirm`) already carries its own resolved text.
            _ if name.starts_with("Gridp.") => None,
            _ => text.string.clone(),
        };
        let Some(content) = content else { continue };
        out.push(hd_text_draw(text, &content, layout));
    }
    // The captions. The Target and medal blocks' stay off with their blocks, `RECORD
    // NOTIFICATION` belongs to the notice only the Detonator draws, and `LOYALTY STATUS` to the
    // loyalty block.
    let hidden = |label: &&crate::picker::hd::MiniText| {
        let is = |id: &str| label.text == strings.get_or_id(id);
        is("ER_NMA")
            || is("ER_MEDAL_AWARD")
            || (is("ER_RECORD_NOT") && model.detonator.is_none())
            || (is("ER_LOYSTAT") && model.loyalty.is_none())
    };
    let labels: Vec<_> = layout
        .labels
        .iter()
        .filter(|label| !hidden(label))
        .cloned()
        .collect();
    crate::picker::hd::draw_labels(&labels, &mut out);
    layers.body = out;
    layers
}

/// A grid row's own `y`, top-anchored - see [`GRID_ROW_AREA_TOP`]'s own doc
/// for the geometry this divides. **Chosen, not measured**: the disc's own
/// row slots (ten) outnumber a race's own maximum field
/// ([`oag_gameplay::MAX_SHIPS`], eight), and nothing pins which of the two
/// the original actually steps by.
fn row_y(row: usize) -> f32 {
    let row_height = GRID_ROW_AREA_HEIGHT / oag_gameplay::MAX_SHIPS as f32;
    GRID_ROW_AREA_TOP + row as f32 * row_height
}

/// The executable's race-family grid (`0x0022c068`'s mode-3 branch, the
/// frame, and `0x0022b688`, the rows), all relative to the grid's own
/// `<Item OffsetX="375" OffsetY="368">`. The file's own frame numbers
/// (`GridSideBarL`'s `height="347"`, `GridBottomBar`'s `y="391"`, a visible
/// `GridBottomBlock`) are the Time Trial/Speed Lap layout - `0x0022c068`'s
/// mode-5/10 branch writes exactly those back - and a race rewrites them:
///
/// - side bars at `y = 44` (`0x008b08c0`), `443` tall (`0x008b0874`);
/// - bottom bar at `y = 487` (`0x008b087c`), which is `44 + 443`;
/// - `GridTopBar`, `GridBottomBlock` and `RecordNotifyBlock` hidden (and
///   `GridStrikeThrough`, which `0x00223f50`'s reset hides on every mode);
/// - row `r`'s text at `y = 96 + 45 r` (`0x008b07b4`, `0x008b07b0`),
///   `GridHighlight` at `y = 94 + 45 r` (the `0x5e` start and `0x2d` step
///   `0x0022b688` passes `0x002278c0`), the player's row inked white.
///
/// Eight rows end at `96 + 7 * 45 = 411`, inside the `487` bar; the file's
/// own `357` footer block is what the old chosen pitch ran row eight into.
struct RaceGrid {
    origin: (f32, f32),
    /// An Eliminator's points table: the columns and headers of `0x00229bf0`.
    scored: bool,
    /// A Zone Battle's table: `ZONE` and `PERFECT` columns.
    zones: bool,
}

/// `0x0022b688`'s three row columns: `Grid0.r` at `x = 40` (`0x42200000`),
/// `Grid1.r` at `200` (`0x43480000`), `Grid2.r` at `545` (`0x008b07d4`).
/// Header labels sit at a Block's `X + 40` ([`LABEL_INSET`]), so `GridHead1`
/// (`x = 0`) and `GridHead2` (`x = 505`) caption columns 0 and 2 exactly -
/// the cross-check that these are the columns the captions mean.
const RACE_COLUMN_X: [f32; 4] = [40.0, 200.0, 545.0, 0.0];
/// The Eliminator filler's three row columns (`0x00229bf0`): `Grid0.r` at `x = 40`
/// (`0x42200000`), the team `Grid1.r` at `250` (`0x437a0000`), the points `Grid2.r` at `556`
/// (`0x440b0000`).
const SCORED_COLUMN_X: [f32; 4] = [40.0, 250.0, 556.0, 0.0];
/// The same function's header blocks, inside the grid's `Item`: `GridHead1` keeps its `x` and is
/// `152` wide (`0x43180000`); `GridHead2` is `ER_TEAM` at `160` (`0x43200000`), `348` wide
/// (`0x43ae0000`); `GridHead3` is `ER_POINTS` at `516` (`0x44010000`), `275` wide (`0x43898000`).
/// `GridHead1`'s caption is the one the screen was laid out with (`IG_HUD_POS`).
const SCORED_HEADS: [(&str, f32, f32, Option<&str>); 3] = [
    ("GridHead1", 0.0, 152.0, None),
    ("GridHead2", 160.0, 348.0, Some("ER_TEAM")),
    ("GridHead3", 516.0, 275.0, Some("ER_POINTS")),
];
/// A Zone Battle's four columns and headers, **measured off the original's frame** rather than
/// read from a filler (`data/reference/hd-zone-battle/19-final-standings.png`,
/// `docs/formats/hd-hud.md`, "Zone Battle"): `POS`, `PLAYER`, `ZONE`, `PERFECT`. The header
/// ids are chosen: the strings the original draws there are those of these ids.
const ZONE_COLUMN_X: [f32; 4] = [40.0, 210.0, 445.0, 608.0];
const ZONE_HEADS: [(&str, f32, f32, Option<&str>); 4] = [
    ("GridHead1", 0.0, 143.0, None),
    ("GridHead2", 153.0, 235.0, Some("ONL_CRJ_PLAYER")),
    ("GridHead3", 400.0, 156.0, Some("IG_HUD_ZONE")),
    ("GridHead4", 568.0, 188.0, Some("ER_PERFECT")),
];
const RACE_ROW_TOP: f32 = 96.0;
const RACE_ROW_PITCH: f32 = 45.0;
const RACE_HIGHLIGHT_TOP: f32 = 94.0;
const RACE_FRAME_TOP: f32 = 44.0;
const RACE_FRAME_HEIGHT: f32 = 443.0;
const RACE_BOTTOM_BAR_Y: f32 = 487.0;

impl RaceGrid {
    /// The race layout, for a race-family headline on a screen that has the
    /// grid; `None` for Time Trial/Speed Lap ([`lap_table`]) and for a screen
    /// with no `GridHead1`. The grid's origin is `GridHead1`'s own
    /// position less its `y = 24` - `0x0022c068` moves it to `x = 0` and
    /// leaves the file's `y`, so the block itself is the anchor.
    fn of(model: &FieldResults, screen: &Screen) -> Option<Self> {
        if !matches!(
            model.headline,
            Headline::Position(_) | Headline::NoPosition | Headline::Several | Headline::Standings
        ) {
            return None;
        }
        let head = find_block(screen, "GridHead1")?;
        Some(Self {
            origin: (head.x, head.y - GRID_HEAD_Y),
            scored: model.scored(),
            zones: model.zone_battle(),
        })
    }

    /// The header blocks this layout moves and relabels.
    fn heads(&self) -> &'static [(&'static str, f32, f32, Option<&'static str>)] {
        if self.zones {
            &ZONE_HEADS
        } else if self.scored {
            &SCORED_HEADS
        } else {
            &[]
        }
    }

    /// Column `col`'s `x` inside the grid.
    fn column_x(&self, col: usize) -> f32 {
        if self.zones {
            ZONE_COLUMN_X[col]
        } else if self.scored {
            SCORED_COLUMN_X[col]
        } else {
            RACE_COLUMN_X[col]
        }
    }

    /// A frame fill as the race layout draws it: `Some(vec![])` for one it
    /// hides, `Some` of the moved fill for one it moves, `None` for a fill
    /// it leaves as authored.
    fn fill(&self, fill: &oag_ui::screen::Fill, player_rows: &[usize]) -> Option<Vec<Draw>> {
        let moved = |y: f32, height: Option<f32>| {
            let mut moved = fill.clone();
            moved.y = self.origin.1 + y;
            if let Some(height) = height {
                moved.height = Some(height);
            }
            vec![fill_draw(&moved)]
        };
        match fill.name.as_deref()? {
            "GridTopBar" | "GridBottomBlock" => Some(Vec::new()),
            "GridSideBarL" | "GridSideBarR" => Some(moved(RACE_FRAME_TOP, Some(RACE_FRAME_HEIGHT))),
            "GridBottomBar" => Some(moved(RACE_BOTTOM_BAR_Y, None)),
            "GridHighlight" => Some(
                player_rows
                    .iter()
                    .flat_map(|&row| moved(RACE_HIGHLIGHT_TOP + row as f32 * RACE_ROW_PITCH, None))
                    .collect(),
            ),
            _ => None,
        }
    }
}

/// `GridHead1`'s own `y` inside the grid's `Item`, as the file authors it.
const GRID_HEAD_Y: f32 = 24.0;

/// A row's name column: the person's name, else their team, else their seat.
fn person_or_team(entry: &super::FieldRow, strings: &StringTable) -> Option<String> {
    entry
        .name
        .clone()
        .or_else(|| {
            entry
                .team
                .as_deref()
                .map(|team| strings.get_or_id(team).to_string())
        })
        .or_else(|| {
            entry
                .seat
                .map(|seat| format!("{} {seat}", strings.get_or_id("OAG_JOIN_PLAYER")))
        })
}

/// A race-layout cell's content: column 0 the place (`0x0022b688` formats
/// the entry's `+0x168` position), column 2 the finish time. **Column 1 is
/// drawn only for a person of a race several people flew**: `0x0022b688` fills
/// it from the idstring at the entry's own `+0x50`, localised, and the same string
/// hashed picks the row's `Gridi` badge off the loaded ship badges, so it names a
/// team, which is the grid's own team here. A person's seat, `PLAYER 1`, is ours,
/// **chosen, not measured**. Column 2 reads `ER_RACING` for a craft still racing
/// (`+0x160` of `0`) and `ER_DNF` for `-1`, which nothing here produces. Column 3 is
/// never written on a race.
fn race_cell_text(
    col: usize,
    row: usize,
    model: &FieldResults,
    strings: &StringTable,
) -> Option<String> {
    let entry = model.rows.get(row)?;
    if let Some(zone) = entry.zone {
        return match col {
            0 => Some(entry.place.to_string()),
            1 => person_or_team(entry, strings),
            2 => Some(format!("{}.{}", zone.tenths / 10, zone.tenths % 10)),
            3 => Some(zone.perfect.to_string()),
            _ => None,
        };
    }
    if let Some(score) = entry.score {
        return match col {
            0 => Some(shown_rank(model, row).to_string()),
            1 => person_or_team(entry, strings),
            2 => Some(score.points.to_string()),
            _ => None,
        };
    }
    match col {
        0 => Some(entry.place.to_string()),
        1 => entry
            .name
            .clone()
            .or_else(|| {
                entry
                    .seat
                    .map(|seat| format!("{} {seat}", strings.get_or_id("OAG_JOIN_PLAYER")))
            })
            .or_else(|| {
                entry
                    .team
                    .as_deref()
                    .map(|team| strings.get_or_id(team).to_string())
            }),
        2 => Some(
            entry
                .time_ticks
                .map_or_else(|| strings.get_or_id("ER_RACING").to_string(), format_ticks),
        ),
        _ => None,
    }
}

/// The number `Grid0.r` shows on a points table (`0x00229bf0`): rows on the same points share a
/// number and the next distinct one is its row's own position, so 202, 177, 177, 129 read
/// 1, 2, 2, 4.
fn shown_rank(model: &FieldResults, row: usize) -> usize {
    let points = |index: usize| {
        model
            .rows
            .get(index)
            .and_then(|r| r.score)
            .map(|s| s.points)
    };
    let mut rank = 1;
    for index in 0..row {
        if points(index) != points(index + 1) {
            rank = (rank + 1).max(index + 2);
        }
    }
    rank
}

/// A points table's `Line1`: `"%s - %s: %d %s: %d "` (`0x008b0810`) of the person's place
/// (`ER_%dPLACE`), `IG_HUD_KILLS`, their kills, `ER_DEATHS` and their deaths, written when the
/// loop reaches the person's row (`0x00229bf0`). A network race has several people's rows: the
/// person is the one at the headline's place, this machine's. The place is that row's position, not its shown
/// number. `ER_DEATHS` ends in a colon of its own on the disc and the format adds one, where the
/// original's frame shows one: the string's is dropped, **chosen, not measured** (how the
/// original avoids the second is not read). `None` with no person on the board.
fn scored_headline(model: &FieldResults, strings: &StringTable) -> Option<String> {
    let own = |row: &crate::endrace::FieldRow| model.headline == Headline::Position(row.place);
    let row = model
        .rows
        .iter()
        .position(|row| row.player && own(row))
        .or_else(|| model.rows.iter().position(|row| row.player))?;
    let score = model.rows[row].score?;
    let place = u8::try_from(row + 1)
        .ok()
        .filter(|place| (1..=8).contains(place))?;
    Some(format!(
        "{} - {}: {} {}: {} ",
        strings.get_or_id(&format!("ER_{place}PLACE")),
        strings.get_or_id("IG_HUD_KILLS"),
        score.kills,
        strings.get_or_id("ER_DEATHS").trim_end_matches(':'),
        score.deaths
    ))
}

/// `EndRace Rewards`' draw list, off `DATA02`-`05`'s own copy of the screen
/// (`DATA06` authors none). **The original never enters this screen** -
/// `docs/formats/hd-endrace-screens.md`'s "`EndRace Rewards`: authored,
/// never entered" section has the evidence - so everything below that is
/// not a plain authored label is a rule this build chose, not one it
/// measured:
///
/// - The backdrop, the three divider fills and the `ER_REWARD` title draw
///   as authored, and now so does the confirm prompt's own word
///   (`ControlTextConfirm`, `"CONFIRM"`): the disc nests it in a
///   `<NavigationController>`, which [`oag_ui::screen`]'s
///   `collect_widgets` walks straight through as of the change that added
///   this sentence - the same on `Results` and `Menu`. Its own icon glyph
///   (`ControlTextConfirmButton`, `font="buttons"`) draws from the disc's button face.
/// - `BigPos` draws the player's own finishing place, and nothing without
///   one. **Chosen, not measured**: the widget's name and its placeholder
///   `"1"` are the only evidence it is a place at all - its authored centre
///   (`610, 370`) sits inside `MedalImg`'s 32x32 square, so it may as well
///   be a figure drawn on a medal icon.
/// - `MedalImg` and `LoyaltyImg` never draw. Both author a colour and a
///   32x32 size but no `src`, the shape [`oag_ui::screen`]'s own
///   fallback-image doc names as a texture the original assigns at run
///   time; drawing the authored colour as a flat square would be a stand-in
///   for an icon nobody has identified.
/// - `RewardLine1` draws the `ER_GMA`/`ER_SMA`/`ER_BMA`/`ER_NMA` tier on a
///   campaign race, and nothing on any other race. **Chosen, not
///   measured**: the widget authors the bare label `ER_MEDAL_AWARD`
///   (`"MEDAL AWARDED:"`) and nothing names a tier beside it; the four tier
///   idstrings are in HD's own English table verbatim, the same vocabulary
///   Pulse's own `RewardLine1` resolves through.
/// - **The loyalty row draws nothing at all** - `LoyaltyImg`, `RewardLine2`,
///   `RewardLoyaltyPoints`, `RewardLoyaltyActive` (placeholders `"test"`/
///   `"points!"`/`"line 2"`). HD never enters this screen, and it shows its
///   loyalty on `Results` instead (see [`hd_results_draw_list`]). `loyaltybar`
///   is a `<Slider>`, which [`oag_ui::screen`] does not collect.
/// - `EndRaceCountDown` (authored empty) and every other named widget draw
///   nothing: the text loop below matches names explicitly and defaults to
///   drawing nothing, so a placeholder this function does not know about
///   cannot leak the way `Results`' Target/loyalty text once did.
///
/// No pointer targets: the screen has nothing to select, and a click
/// anywhere is its confirm - see [`super::pointer`]'s module doc.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the same eight facts hd_results_draw_list takes"
)]
pub fn hd_rewards_draw_list(
    model: &HdRewards,
    layout: &Layout,
    skin: &Skin,
    frame: &Frame,
    strings: &StringTable,
    backdrop: Option<Picture>,
    race_behind: bool,
    sprites: &dyn Fn(&str) -> Option<Placed>,
) -> Layers {
    let mut layers = Layers::behind(skin, &frame.without_marks(), backdrop, race_behind);
    let screen = &layout.screen;
    let mut out = Vec::new();
    for fill in &screen.fills {
        // Unnamed fills only: the backdrop and the dividers. See the doc
        // above for `MedalImg`/`LoyaltyImg`.
        if fill.name.is_none() {
            out.push(fill_draw(fill));
        }
    }
    for image in &screen.images {
        let Some(placed) = sprites(&image.src) else {
            continue;
        };
        out.push(image_draw(image, placed));
    }
    for text in &screen.texts {
        let content = match text.name.as_deref() {
            None | Some("ControlTextConfirm" | "ControlTextConfirmButton") => text.string.clone(),
            Some("BigPos") => model.place.map(|place| place.to_string()),
            Some("RewardLine1") => model
                .campaign
                .then(|| medal_award_text(model.medal, model.tier.as_ref(), strings)),
            Some(_) => None,
        };
        let Some(content) = content else { continue };
        out.push(hd_text_draw(text, &content, layout));
    }
    layers.body = out;
    layers
}

/// Every `<Block>` name `EndRace Menu` authors an [`MenuOption`] for -
/// skipped in [`hd_menu_draw_list`]'s own generic text loop so that a block
/// this build has no [`MenuOption`] for (`quit_tournament`/`return_to_lobby`/
/// `view_MP_again` - Tournament and multiplayer, neither implemented here)
/// does not fall through to the default arm and draw unconditionally. The
/// five this build does implement are drawn explicitly, at their own
/// authored position, after this loop.
const ALL_BLOCK_NAMES: [&str; 8] = [
    "next_race",
    "race_again",
    "return_to_grid",
    "return_to_menu",
    "quit_tournament",
    "return_to_lobby",
    "view_again",
    "view_MP_again",
];

/// `EndRace Menu`'s draw list: the title and the applicable `<Block>`
/// options, each drawn as the box `Block_Render` draws with its label and,
/// on the focused one, its marker arrow - see [`block_draw`]. Positions are
/// each Block's own authored ones, so no synthetic row pitch is needed here
/// the way Pulse's own list-based menu wants one (see the module doc).
///
/// **The cursor is the block's fill**, `Block_Update`'s own focus rule: the
/// focused option switches from its authored `Color` (`0xff646464`) to its
/// `ActiveColor` - which this screen never authors, so it is
/// `Block_Construct`'s compiled-in `0xff8ac0ca` - and eases 60 units wider,
/// while a 32x32 arrow blinks at its left edge. The label stays its
/// authored `TextColor` throughout; nothing brightens it.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "the same eight facts crate::endrace::endrace_menu_draw_list takes"
)]
pub fn hd_menu_draw_list(
    model: &EndRaceMenu,
    layout: &Layout,
    skin: &Skin,
    frame: &Frame,
    strings: &StringTable,
    backdrop: Option<Picture>,
    race_behind: bool,
    sprites: &dyn Fn(&str) -> Option<Placed>,
) -> Layers {
    let mut layers = Layers::behind(skin, &frame.without_marks(), backdrop, race_behind);
    let screen = &layout.screen;
    let mut out = screen.plain_draws(sprites);
    for text in &screen.texts {
        let name = text.name.as_deref().unwrap_or("");
        if ALL_BLOCK_NAMES.contains(&name) {
            continue;
        }
        let Some(content) = text.string.clone() else {
            continue;
        };
        out.push(hd_text_draw(text, &content, layout));
    }
    for (index, option) in model.options().iter().enumerate() {
        let Some((block, text)) = option_block(screen, *option) else {
            continue;
        };
        let content = strings.get_or_id(option.idstring()).to_string();
        let focus = (index == model.index()).then(|| model.focus(index));
        let label = text.as_ref().map(|text| (text, content.as_str()));
        block_draw(
            &block,
            label,
            focus,
            model.focus(index).fraction(),
            frame,
            layout,
            &mut out,
        );
    }
    layers.body = out;
    layers
}

/// `model` with its options in the order their `<Block>`s stand on
/// `layout`'s screen, top to bottom, and the same option still focused.
///
/// The shared option list ([`super::MenuOption`], built by the binary's
/// `menu_options`) is Pulse's `<Menu>` order - `RETURN TO GRID` first - and
/// HD draws each option at its own Block's `y` instead
/// (`race_again` 235, `return_to_grid` 285, `view_again` 335). Stepping the
/// list's order on HD made Up move the cursor down the screen. A Block the
/// screen does not author sorts last, where it draws nothing anyway.
#[must_use]
pub fn hd_screen_order(model: &EndRaceMenu, layout: &Layout) -> EndRaceMenu {
    let focused = model.selected();
    let mut options = model.options().to_vec();
    options.sort_by(|a, b| {
        let y = |option: &super::MenuOption| {
            option_block(&layout.screen, *option).map_or(f32::INFINITY, |(b, _)| b.y)
        };
        y(a).total_cmp(&y(b))
    });
    let mut out = EndRaceMenu::new(options, model.new_best_lap_ticks);
    if let Some(focused) = focused
        && let Some(index) = out.options().iter().position(|option| *option == focused)
    {
        out.select(index);
    }
    out
}

/// One option's box and its label widget.
///
/// Every option but WATCH REPLAY is a `<Block>` the screen authors. No copy of the file authors
/// that one, so it is `view_again`'s own box and label, one step further down: the screen's step
/// from `return_to_menu` to `view_again`. `None` draws nothing and takes no pointer.
fn option_block(screen: &Screen, option: MenuOption) -> Option<(BlockWidget, Option<Text>)> {
    if !option.is_replay() {
        let name = option.hd_block_name();
        let block = find_block(screen, name)?.clone();
        return Some((block, find_text(screen, name).cloned()));
    }
    let (mut block, text) = option_block(screen, MenuOption::ViewResultsAgain)?;
    let above = find_block(screen, MenuOption::ReturnToMenu.hd_block_name())?;
    let step = block.y - above.y;
    block.y += step;
    (step > 0.0).then_some((block, text))
}

/// A named [`BlockWidget`] on `screen` - the box half of a `<Block>`, see
/// [`oag_ui::screen::BlockWidget`].
fn find_block<'a>(screen: &'a Screen, name: &str) -> Option<&'a BlockWidget> {
    screen
        .blocks
        .iter()
        .find(|block| block.name.as_deref() == Some(name))
}

/// The `<Block>` with no `name` that sits where `text` does - the half of an
/// unnamed block [`oag_ui::screen`] folded into [`Screen::texts`].
fn unnamed_block_at<'a>(screen: &'a Screen, text: &Text) -> Option<&'a BlockWidget> {
    screen.blocks.iter().find(|block| {
        block.name.is_none() && (block.x - text.x).abs() < 0.5 && (block.y - text.y).abs() < 0.5
    })
}

/// Where a Block's label sits inside it, `(40, 3)`: `0x00189c38` puts the
/// label child at `X + 40` (TOC `0x008ac55c`) and, on an output of 720
/// lines or more, `Y + 3`. The 720-line test is the PS3's own video mode,
/// not this build's window.
const LABEL_INSET: (f32, f32) = (40.0, 3.0);
/// Where a selectable Block's marker arrow sits, `(8, 4)`, and its size,
/// `32`: `0x0018c0e8` places a 32x32 `HD_options_arrow.gtf` image at
/// `X + 8` (`0x008ac554`), `Y + 4` (`0x008ac588`).
const ARROW_OFFSET: (f32, f32) = (8.0, 4.0);
const ARROW_SIZE: f32 = 32.0;
/// Where an unselectable Block's marker sits, `(17, 13)` (`0x008ac594`, `0x008ac5e0`), and its
/// size, `16` square (`0x0018bdf0`).
const MARKER_OFFSET: (f32, f32) = (17.0, 13.0);
const MARKER_SIZE: f32 = 16.0;

/// One `<Block>` as `Block_Render` draws it: the box, then the arrow on a
/// focused selectable block while its blink is lit, then the label.
///
/// `focus` is `Some` only on the focused block; `fraction` is the block's
/// own eased focus, which keeps widening/narrowing after focus moves.
/// `frame.blocks` is the decoded nine-patch; with none, the box draws
/// nothing and the label still does, the same rule every other HD menu
/// applies to a nine-patch that did not decode.
fn block_draw(
    block: &BlockWidget,
    label: Option<(&Text, &str)>,
    focus: Option<oag_ui::menu::block::Focus>,
    fraction: f32,
    frame: &Frame,
    layout: &Layout,
    out: &mut Vec<Draw>,
) {
    let grows = if block.selectable { fraction } else { 0.0 };
    let width = block.width + grows * oag_ui::menu::block::FOCUS_GROWTH;
    if let Some(art) = frame.blocks {
        let color = if focus.is_some() && block.selectable {
            block.active_color
        } else {
            block.color
        };
        oag_ui::menu::block::draw(
            &oag_ui::menu::block::Block {
                x: block.x,
                y: block.y,
                width,
                height: block.height,
                color: argb_to_rgba(color),
                landing: block.landing,
            },
            &art,
            (1.0, 1.0),
            out,
        );
        if block.selectable
            && let (Some(focus), Some(arrow), Some(tint)) = (focus, art.arrow, block.arrow_color)
            && focus.arrow_lit()
        {
            out.push(Draw::Sprite {
                rect: [
                    block.x + ARROW_OFFSET.0,
                    block.y + ARROW_OFFSET.1,
                    ARROW_SIZE,
                    ARROW_SIZE,
                ],
                uv: arrow.sheet_rect([0.0, 0.0, arrow.width as f32, arrow.height as f32]),
                color: argb_to_rgba(tint),
            });
        }
    }
    if !block.selectable
        && let Some(art) = frame.blocks
        && let (Some(tint), Some(marker)) = (block.arrow_color, art.marker)
    {
        out.push(Draw::Sprite {
            rect: [
                block.x + MARKER_OFFSET.0,
                block.y + MARKER_OFFSET.1,
                MARKER_SIZE,
                MARKER_SIZE,
            ],
            uv: marker.sheet_rect([0.0, 0.0, marker.width as f32, marker.height as f32]),
            color: argb_to_rgba(tint),
        });
    }
    if let Some((text, content)) = label {
        let mut positioned = text.clone();
        positioned.x = block.x + LABEL_INSET.0;
        positioned.y = block.y + LABEL_INSET.1;
        positioned.scale = block.text_scale;
        out.push(hd_text_draw(&positioned, content, layout));
    }
}

/// `EndRace Menu`'s own row targets, one per applicable option: each
/// option's own `<Block>` box as [`hd_menu_draw_list`] draws it, at its
/// resting width - the pointer-support counterpart to that draw, per this
/// project's own rule that a new screen ships with pointer support
/// alongside the pad. Width and height are the Block's own (`width="520"`
/// authored, `40` `Block_Construct`'s default), not constants of this
/// crate's.
#[must_use]
pub fn hd_menu_targets(model: &EndRaceMenu, layout: &Layout) -> Vec<Target> {
    model
        .options()
        .iter()
        .enumerate()
        .filter_map(|(index, option)| {
            let (block, _) = option_block(&layout.screen, *option)?;
            Some(Target {
                index,
                rect: [block.x, block.y, block.width, block.height],
            })
        })
        .collect()
}
